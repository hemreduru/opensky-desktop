use super::*;
use crate::computer::{Computer, Gesture, Step};
use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::Input::KeyboardAndMouse::*,
};

fn window(root: HWND) -> Option<Target> {
    if !visible(root) || pid(root) == std::process::id() {
        return None;
    }
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(root, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
    }
    let title = title(root);
    if cloaked != 0 || title.trim().is_empty() || title == "Program Manager" {
        return None;
    }
    let (app, birth) = process_name(root)?;
    if matches!(
        app.as_str(),
        "credentialuibroker.exe"
            | "consent.exe"
            | "logonui.exe"
            | "lockapp.exe"
            | "winlogon.exe"
            | "opensky-desktop.exe"
    ) {
        return None;
    }
    Some(Target {
        id: format!("{}:{}:{}", root.0 as usize, pid(root), birth),
        app,
        title,
    })
}

fn bound(t: &Target) -> Result<HWND> {
    let raw =
        t.id.split(':')
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("invalid_target")?;
    let root = HWND(raw as *mut _);
    if !window(root).is_some_and(|w| w == *t) {
        return Err("target_changed".into());
    }
    if !active(root) {
        return Err("target_inactive".into());
    }
    Ok(root)
}

fn area(root: HWND) -> Result<Bounds> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            root,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .or_else(|_| GetWindowRect(root, &mut r))
        .map_err(|_| "bounds_unavailable")?;
    }
    Ok(Bounds {
        x: r.left,
        y: r.top,
        width: (r.right - r.left).max(0) as u32,
        height: (r.bottom - r.top).max(0) as u32,
    })
}
fn keyboard(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn mouse(flags: MOUSE_EVENT_FLAGS, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data,
                ..Default::default()
            },
        },
    }
}
fn events(action: &Step) -> Result<Vec<INPUT>> {
    let mut result = Vec::new();
    match action.action {
        Gesture::Click | Gesture::DoubleClick => {
            for _ in 0..if action.action == Gesture::Click {
                1
            } else {
                2
            } {
                result.extend([mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]);
            }
        }
        Gesture::Scroll => result.push(mouse(MOUSEEVENTF_WHEEL, (-action.lines * 120) as u32)),
        Gesture::Type => {
            for unit in action.text.encode_utf16() {
                result.push(keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
                result.push(keyboard(
                    VIRTUAL_KEY(0),
                    unit,
                    KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                ));
            }
        }
        Gesture::Key => {
            let (key, ctrl) = match action.key.as_str() {
                "enter" => (VK_RETURN, false),
                "escape" => (VK_ESCAPE, false),
                "tab" => (VK_TAB, false),
                "up" => (VK_UP, false),
                "down" => (VK_DOWN, false),
                "left" => (VK_LEFT, false),
                "right" => (VK_RIGHT, false),
                "home" => (VK_HOME, false),
                "end" => (VK_END, false),
                "page_up" => (VK_PRIOR, false),
                "page_down" => (VK_NEXT, false),
                "location" => (VK_L, true),
                "find" => (VK_F, true),
                "select_all" => (VK_A, true),
                _ => return Err("invalid_action".into()),
            };
            if ctrl {
                result.push(keyboard(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0)));
            }
            result.push(keyboard(key, 0, KEYBD_EVENT_FLAGS(0)));
            result.push(keyboard(key, 0, KEYEVENTF_KEYUP));
            if ctrl {
                result.push(keyboard(VK_CONTROL, 0, KEYEVENTF_KEYUP));
            }
        }
        _ => return Err("no_input".into()),
    }
    Ok(result)
}
impl Computer for Native {
    fn windows(&self) -> Result<Vec<Target>> {
        Ok(enumerate(None).into_iter().filter_map(window).collect())
    }
    fn geometry(&self, t: &Target) -> Result<Bounds> {
        area(bound(t)?)
    }
    fn frame(&self, t: &Target) -> Result<Vec<u8>> {
        let _com = Apartment::enter()?;
        let root = bound(t)?;
        let frame = capture::png_for_window(root).ok_or("capture_unavailable")?;
        bound(t)?;
        Ok(frame)
    }
    fn dispatch(&self, t: &Target, b: Bounds, step: &Step, permit: &Permit) -> Result<()> {
        let _com = Apartment::enter()?;
        let root = bound(t)?;
        let (x, y) = step.point(b)?;
        let inputs = events(step)?;
        if area(root)? != b {
            return Err("target_changed".into());
        }
        permit.check()?;
        unsafe {
            if GetForegroundWindow() != root {
                let _ = SetForegroundWindow(root);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if GetForegroundWindow() != root || bound(t)? != root || area(root)? != b {
                return Err("target_inactive".into());
            }
            let pointer = matches!(
                step.action,
                Gesture::Click | Gesture::DoubleClick | Gesture::Scroll
            );
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| "uia_unavailable")?;
            if pointer {
                if GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) != root {
                    return Err("point_covered".into());
                }
                if let Ok(el) = uia.ElementFromPoint(POINT { x, y })
                    && el.CurrentIsPassword().is_ok_and(|v| v.as_bool())
                {
                    return Err("protected".into());
                }
                permit.check()?;
                SetCursorPos(x, y).map_err(|_| "cursor_failed")?;
            } else {
                let focused = uia.GetFocusedElement().map_err(|_| "missing_focus")?;
                if focused
                    .CurrentIsPassword()
                    .map_err(|_| "protected")?
                    .as_bool()
                {
                    return Err("protected".into());
                }
                if step.action == Gesture::Type {
                    let role = focused.CurrentControlType().map_err(|_| "missing_focus")?;
                    if ![
                        UIA_EditControlTypeId,
                        UIA_DocumentControlTypeId,
                        UIA_ComboBoxControlTypeId,
                    ]
                    .contains(&role)
                    {
                        return Err("text_field_required".into());
                    }
                }
            }
            if [
                VK_LWIN, VK_RWIN, VK_CONTROL, VK_MENU, VK_SHIFT, VK_LBUTTON, VK_RBUTTON,
            ]
            .iter()
            .any(|k| GetAsyncKeyState(k.0 as i32) < 0)
            {
                return Err("user_active".into());
            }
            if GetForegroundWindow() != root || area(root)? != b || bound(t)? != root {
                return Err("target_inactive".into());
            }
            if pointer {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt).map_err(|_| "cursor_failed")?;
                if pt.x != x || pt.y != y || GetAncestor(WindowFromPoint(pt), GA_ROOT) != root {
                    return Err("user_active".into());
                }
            }
            permit.check()?;
            if SendInput(&inputs, size_of::<INPUT>() as i32) != inputs.len() as u32 {
                return Err("input_uncertain".into());
            }
        }
        Ok(())
    }
}
