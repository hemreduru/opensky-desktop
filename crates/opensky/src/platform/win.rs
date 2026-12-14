//! Windows editor adapter. Only multiline NotePad and WordPad editor HWNDs
//! are eligible. No global keyboard injection, focus-search or clipboard.
mod capture;
mod visual;
use crate::{Action, Bounds, Driver, Permit, Result, Target, View};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HWND, LPARAM, WPARAM},
        System::{
            Com::*,
            Threading::*,
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::{
            Accessibility::*,
            Controls::{EM_LINESCROLL, EM_REPLACESEL, EM_SETSEL},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PWSTR},
};

pub struct Native;
struct Apartment;
impl Apartment {
    fn ensure() -> Result<()> {
        // Keep the worker's WinRT apartment alive across frame captures.
        // Tearing down the last MTA while capture callbacks retire is unsafe.
        thread_local! {
            static WORKER: Result<Apartment> = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
                .map(|()| Apartment).map_err(|_|"com_unavailable".into());
        }
        WORKER.with(|worker| worker.as_ref().map(|_| ()).map_err(Clone::clone))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn pid(h: HWND) -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut id));
    }
    id
}

fn process_name(h: HWND) -> Option<(String, u64)> {
    let mut file = [0u16; 1024];
    let mut len = file.len() as u32;
    let (mut birth, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid(h)).ok()?;
        let image = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(file.as_mut_ptr()),
            &mut len,
        );
        let times = GetProcessTimes(handle, &mut birth, &mut exit, &mut kernel, &mut user);
        let _ = CloseHandle(handle);
        image.ok()?;
        times.ok()?;
    }
    let path = String::from_utf16_lossy(&file[..len as usize]).to_lowercase();
    let name = match path.rsplit('\\').next()? {
        "notepad.exe" => "Notepad",
        "wordpad.exe" => "WordPad",
        other => other,
    };
    Some((
        name.into(),
        (birth.dwHighDateTime as u64) << 32 | birth.dwLowDateTime as u64,
    ))
}

fn app(h: HWND) -> Option<(String, u64)> {
    process_name(h).filter(|(name, _)| matches!(name.as_str(), "Notepad" | "WordPad"))
}

fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }
}
fn title(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}
fn editor(h: HWND) -> bool {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]).to_ascii_lowercase();
    let style = unsafe { GetWindowLongW(h, GWL_STYLE) };
    visible(h)
        && matches!(
            class.as_str(),
            "edit" | "richeditd2dpt" | "richedit50w" | "richedit20w"
        )
        && style & ES_MULTILINE != 0
        && style & ES_PASSWORD == 0
}
unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
    // EnumWindows and EnumChildWindows invoke callbacks synchronously.
    unsafe {
        (*(p.0 as *mut Vec<HWND>)).push(h);
    }
    BOOL(1)
}
fn enumerate(parent: Option<HWND>) -> Vec<HWND> {
    let mut list = Vec::new();
    let p = LPARAM(&mut list as *mut Vec<HWND> as isize);
    unsafe {
        if let Some(h) = parent {
            let _ = EnumChildWindows(Some(h), Some(collect), p);
        } else {
            let _ = EnumWindows(Some(collect), p);
        }
    }
    list
}
fn identify(root: HWND) -> Option<(Target, HWND)> {
    if !visible(root) {
        return None;
    }
    let (app, birth) = app(root)?;
    let mut candidates = enumerate(Some(root))
        .into_iter()
        .filter(|h| editor(*h) && pid(*h) == pid(root));
    let field = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    Some((
        Target {
            id: format!(
                "{}:{}:{}:{}",
                root.0 as usize,
                pid(root),
                birth,
                field.0 as usize
            ),
            app,
            title: title(root),
        },
        field,
    ))
}
fn bind(target: &Target) -> Result<(HWND, HWND)> {
    let key = target
        .id
        .split(':')
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .ok_or("invalid_target")?;
    let root = HWND(key as *mut _);
    let (bound, field) = identify(root).ok_or("target_unavailable")?;
    if bound.id != target.id || bound.app != target.app {
        return Err("target_replaced".into());
    }
    Ok((root, field))
}
fn active(root: HWND) -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    foreground == root || pid(foreground) == std::process::id()
}
fn element(h: HWND) -> Result<IUIAutomationElement> {
    unsafe {
        let service: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| "uia_unavailable")?;
        let el = service
            .ElementFromHandle(h)
            .map_err(|_| "control_unavailable")?;
        if el.CurrentIsPassword().map_err(|_| "protected")?.as_bool()
            || !el.CurrentIsEnabled().map_err(|_| "unavailable")?.as_bool()
            || el.CurrentProcessId().map_err(|_| "unknown_owner")? as u32 != pid(h)
        {
            return Err("protected".into());
        }
        Ok(el)
    }
}
fn message(h: HWND, msg: u32, w: usize, l: isize) -> Result<usize> {
    let mut value = 0;
    let ok = unsafe {
        SendMessageTimeoutW(
            h,
            msg,
            WPARAM(w),
            LPARAM(l),
            SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            900,
            Some(&mut value),
        )
    };
    if ok.0 == 0 {
        return Err("editor_timeout".into());
    }
    Ok(value)
}
fn read_text(h: HWND) -> Result<String> {
    let len = message(h, WM_GETTEXTLENGTH, 0, 0)?;
    if len > 65536 {
        return Err("document_too_large".into());
    }
    let mut buf = vec![0u16; 65538];
    let count = message(h, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize)?;
    if count >= 65537 || (len != 0 && count == 0) {
        return Err("cannot_read_editor".into());
    }
    Ok(String::from_utf16(&buf[..count])
        .map_err(|_| "invalid_text")?
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

impl Driver for Native {
    fn screenshot(&self, target: &Target) -> Result<Vec<u8>> {
        Apartment::ensure()?;
        let (root, _) = bind(target)?;
        if !active(root) {
            return Err("target_inactive".into());
        }
        capture::png_for_window(root).ok_or("capture_unavailable".into())
    }
    fn targets(&self) -> Result<Vec<Target>> {
        Ok(enumerate(None)
            .into_iter()
            .filter_map(|h| identify(h).map(|p| p.0))
            .collect())
    }

    fn inspect(&self, target: &Target) -> Result<View> {
        Apartment::ensure()?;
        let (root, field) = bind(target)?;
        if !active(root) {
            return Err("target_inactive".into());
        }
        let el = element(field)?;
        let rect = unsafe { el.CurrentBoundingRectangle() }.map_err(|_| "bounds_unavailable")?;
        let text = read_text(field)?;
        let bounds = Bounds {
            x: rect.left,
            y: rect.top,
            width: (rect.right - rect.left).max(0) as u32,
            height: (rect.bottom - rect.top).max(0) as u32,
        };
        Ok(View {
            element: format!("editor:{}", field.0 as usize),
            bounds,
            text,
            active: active(root),
            editable: unsafe { GetWindowLongW(field, GWL_STYLE) } & ES_READONLY == 0,
        })
    }

    fn apply(&self, target: &Target, view: &View, action: &Action, permit: &Permit) -> Result<()> {
        Apartment::ensure()?;
        let (root, field) = bind(target)?;
        let el = element(field)?;
        let check = || -> Result<()> {
            if !active(root)
                || bind(target)? != (root, field)
                || !view.editable
                || view.element != format!("editor:{}", field.0 as usize)
                || read_text(field)? != view.text
            {
                return Err("target_changed".into());
            }
            permit.check()
        };
        match action {
            Action::TypeText { text } => {
                let wide: Vec<_> = text
                    .replace('\n', "\r\n")
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                check()?;
                message(field, EM_SETSEL, i32::MAX as usize, i32::MAX as isize)?;
                check()?;
                message(field, EM_REPLACESEL, 1, wide.as_ptr() as isize)?;
            }
            Action::Invoke => {
                check()?;
                unsafe { el.SetFocus() }.map_err(|_| "focus_failed")?;
            }
            Action::Scroll { lines } => {
                check()?;
                if message(field, EM_LINESCROLL, 0, *lines as isize)? == 0 {
                    return Err("scroll_failed".into());
                }
            }
            _ => return Err("unsupported".into()),
        }
        Ok(())
    }
}
