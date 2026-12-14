#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod audio;
mod screen;
use opensky::{
    ipc::{self, Pairing},
    platform::Native,
    *,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
struct Host {
    session: Option<Arc<Session>>,
    pairing: Option<Pairing>,
    active_job: Option<String>,
    shortcut: Option<String>,
    planning: agent::Planning,
    voice: Option<audio::Voice>,
    screen: Option<screen::Screen>,
}
type Shared = Mutex<Host>;
fn state(app: &AppHandle) -> &Shared {
    app.state::<Shared>().inner()
}

fn hide(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("outline") {
        let _ = win.hide();
    }
}

fn end(host: &mut Host) {
    if let Some(session) = host.session.take() {
        session.stop();
    }
    host.active_job = None;
    host.pairing = None;
    host.voice = None;
    if let Some(s) = host.screen.take() {
        s.permit.revoke();
    }
    host.planning = agent::Planning::default();
}

fn halt(app: &AppHandle, reason: &str) {
    if let Ok(mut h) = state(app).lock() {
        end(&mut h);
    }
    hide(app);
    let _ = app.emit_to("main", "halted", reason);
}

fn is_current(app: &AppHandle, id: &str) -> bool {
    state(app).lock().is_ok_and(|s| {
        (s.active_job.as_deref() == Some(id)
            && s.screen.as_ref().is_some_and(|w| w.permit.check().is_ok()))
            || s.session
                .as_ref()
                .is_some_and(|s| s.id == id && s.permit.check().is_ok())
    })
}

fn current(app: &AppHandle, job: &str) -> Result<Arc<Session>> {
    let h = state(app).lock().map_err(|_| "state")?;
    if h.active_job.as_deref() != Some(job) {
        return Err("stopped".into());
    }
    h.session.clone().ok_or("no_target".into())
}

fn show_outline(app: &AppHandle, b: Bounds, id: &str) -> Result<()> {
    if !is_current(app, id) {
        return Err("stopped".into());
    }
    let win = app
        .get_webview_window("outline")
        .ok_or("overlay_unavailable")?;
    // Accessibility and CoreGraphics use points on Retina displays.
    #[cfg(target_os = "macos")]
    let (position, size) = (
        tauri::LogicalPosition::new(b.x, b.y),
        LogicalSize::new(b.width, b.height),
    );
    #[cfg(not(target_os = "macos"))]
    let (position, size) = (
        PhysicalPosition::new(b.x, b.y),
        tauri::PhysicalSize::new(b.width, b.height),
    );
    win.set_position(position).map_err(|_| "overlay_position")?;
    win.set_size(size).map_err(|_| "overlay_size")?;
    win.set_ignore_cursor_events(true)
        .map_err(|_| "overlay_input")?;
    win.show().map_err(|_| "overlay_unavailable")?;
    if !is_current(app, id) {
        hide(app);
    }
    Ok(())
}

#[tauri::command]
async fn targets() -> Result<Vec<Target>> {
    tokio::task::spawn_blocking(|| Native.targets())
        .await
        .map_err(|_| "driver_failed")?
}

#[tauri::command]
fn stop(app: AppHandle) -> u64 {
    // The calling panel has already reset. A delayed "halted" event from
    // this job must not cancel a new recording or target selection.
    let Ok(mut h) = state(&app).lock() else {
        return 0;
    };
    end(&mut h);
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    drop(h);
    hide(&app);
    at
}

#[tauri::command]
fn resize_panel(window: WebviewWindow, height: f64) -> Result<()> {
    if !height.is_finite() || window.label() != "main" {
        return Err("invalid_height".into());
    }
    window
        .set_size(LogicalSize::new(496., height.clamp(136., 760.)))
        .map_err(|_| "resize_failed".into())
}

#[tauri::command]
fn material(window: WebviewWindow, enabled: bool, dark: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        if enabled {
            let rgba = if dark {
                (19, 25, 44, 174)
            } else {
                (235, 242, 255, 162)
            };
            window_vibrancy::apply_acrylic(&window, Some(rgba)).is_ok()
        } else {
            let _ = window_vibrancy::clear_acrylic(&window);
            false
        }
    }
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::*;
        let _ = dark;
        let _ = clear_vibrancy(&window);
        enabled
            && apply_vibrancy(
                &window,
                NSVisualEffectMaterial::HudWindow,
                Some(NSVisualEffectState::Active),
                Some(18.),
            )
            .is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (window, enabled, dark);
        false
    }
}

#[tauri::command]
fn shortcut(app: AppHandle, keys: String) -> Result<()> {
    if !["Ctrl+Shift+F8", "Ctrl+Shift+F9", "Ctrl+Shift+F10"].contains(&keys.as_str()) {
        return Err("bad_shortcut".into());
    }
    let old = state(&app).lock().map_err(|_| "state")?.shortcut.clone();
    if old.as_ref() == Some(&keys) {
        return Ok(());
    }
    app.global_shortcut()
        .on_shortcut(keys.as_str(), |a, _, event| {
            if event.state() == ShortcutState::Pressed {
                halt(a, "stopped");
            }
        })
        .map_err(|_| "shortcut_unavailable")?;
    if let Some(key) = old {
        let _ = app.global_shortcut().unregister(key.as_str());
    }
    state(&app).lock().map_err(|_| "state")?.shortcut = Some(keys);
    Ok(())
}

#[derive(Serialize)]
struct Started {
    session: String,
    pairing: Option<String>,
}

#[tauri::command]
async fn start(
    app: AppHandle,
    target: Target,
    mode: Mode,
    job: String,
    external: bool,
) -> Result<Started> {
    let s = Arc::new(Session::new(Arc::new(Native), target, mode));
    {
        let mut h = state(&app).lock().map_err(|_| "state")?;
        end(&mut h);
        h.session = Some(s.clone());
        h.active_job = Some(job.clone());
    }
    hide(&app);
    let worker = s.clone();
    let view = tokio::task::spawn_blocking(move || worker.observe())
        .await
        .map_err(|_| "driver_failed")??;
    if !is_current(&app, &s.id) {
        return Err("stopped".into());
    }
    let code = if external {
        let copy = app.clone();
        let link = ipc::listen(
            s.clone(),
            Arc::new(move |result, action| {
                if !is_current(&copy, &result.session) {
                    return;
                }
                if matches!(action, Some(Action::Highlight)) {
                    let _ = show_outline(&copy, result.view.bounds, &result.session);
                }
                let _ = copy.emit_to("main", "activity", &result.session);
            }),
        )?;
        let code = link.grant.code();
        let mut h = state(&app).lock().map_err(|_| "state")?;
        if h.active_job.as_ref() != Some(&job) {
            return Err("stopped".into());
        }
        h.pairing = Some(link);
        Some(code)
    } else {
        None
    };
    if mode == Mode::Guide {
        show_outline(&app, view.view.bounds, &s.id)?;
    }
    monitor(app, s.clone(), view.view.bounds);
    Ok(Started {
        session: s.id.clone(),
        pairing: code,
    })
}

fn monitor(app: AppHandle, s: Arc<Session>, mut rect: Bounds) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            if !is_current(&app, &s.id) {
                break;
            }
            let target = s.target.clone();
            let response = tokio::task::spawn_blocking(move || Native.inspect(&target)).await;
            match response {
                Ok(Ok(view)) if view.active => {
                    if view.bounds != rect && is_current(&app, &s.id) {
                        rect = view.bounds;
                        if app
                            .get_webview_window("outline")
                            .is_some_and(|w| w.is_visible().unwrap_or(false))
                        {
                            let _ = show_outline(&app, rect, &s.id);
                        }
                    }
                }
                _ => {
                    let changed = if let Ok(mut h) = state(&app).lock() {
                        if h.session.as_ref().is_some_and(|v| v.id == s.id) {
                            end(&mut h);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if changed {
                        hide(&app);
                        let _ = app.emit_to("main", "halted", "target_inactive");
                    }
                    break;
                }
            }
        }
    });
}

#[tauri::command]
async fn local_action(app: AppHandle, job: String, action: Action) -> Result<()> {
    let session = current(&app, &job)?;
    let id = session.id.clone();
    let highlight = matches!(action, Action::Highlight);
    let response = tokio::task::spawn_blocking(move || {
        let view = session.observe()?;
        session.run(&Request {
            session: view.session,
            observation: view.observation.clone(),
            operation: view.observation,
            element: view.view.element,
            action,
        })
    })
    .await
    .map_err(|_| "driver_failed")??;
    if highlight {
        show_outline(&app, response.view.bounds, &id)?;
    }
    Ok(())
}

fn smoke_test() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--smoke-test")
}

#[tauri::command]
fn panel_ready(window: WebviewWindow) -> bool {
    smoke_test() && window.label() == "main"
}

#[tauri::command]
fn arm_probe(window: WebviewWindow) -> Result<()> {
    if !smoke_test() || window.label() != "main" {
        return Err("disabled".into());
    }
    let mut h = state(window.app_handle()).lock().map_err(|_| "state")?;
    if h.session.is_some() {
        return Err("session_not_stopped".into());
    }
    // An inert session has a real permit but never opens a target.
    h.session = Some(Arc::new(Session::new(
        Arc::new(Native),
        Target {
            id: String::new(),
            app: String::new(),
            title: String::new(),
        },
        Mode::Guide,
    )));
    Ok(())
}

#[tauri::command]
fn smoke_result(window: WebviewWindow, p95: f64, gate: f64, samples: usize) {
    if smoke_test() && window.label() == "main" {
        println!(
            "OpenSky panel loaded and IPC ready. Stop over {samples} samples, gate p95={gate:.2}ms, roundtrip p95={p95:.2}ms"
        );
        window.app_handle().exit(
            if samples == 100 && (0.0..100.0).contains(&gate) && (0.0..100.0).contains(&p95) {
                0
            } else {
                3
            },
        );
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Shared::default())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let main = app.get_webview_window("main").expect("main panel");
            if let Some(m) = main.primary_monitor()? {
                let size = main.outer_size()?;
                main.set_position(PhysicalPosition::new(
                    m.position().x + (m.size().width as i32 - size.width as i32) / 2,
                    m.position().y + (32. * m.scale_factor()) as i32,
                ))?;
            }
            let outline =
                WebviewWindowBuilder::new(app, "outline", WebviewUrl::App("outline.html".into()))
                    .title("OpenSky Guide")
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .shadow(false)
                    .transparent(true)
                    .focusable(false)
                    .focused(false)
                    .visible(false)
                    .build()?;
            // Tao needs the GDK surface even when the overlay starts hidden.
            #[cfg(target_os = "linux")]
            {
                use gtk::prelude::WidgetExt;
                outline.gtk_window()?.realize();
            }
            outline.set_ignore_cursor_events(true)?;
            if smoke_test() {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    eprintln!("Panel load timed out");
                    std::process::exit(2);
                });
            }
            if !smoke_test() || std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
                main.show()?;
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() == "main" && matches!(e, tauri::WindowEvent::CloseRequested { .. }) {
                halt(w.app_handle(), "stopped");
                w.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            stop,
            panel_ready,
            smoke_result,
            arm_probe,
            material,
            targets,
            start,
            resize_panel,
            shortcut,
            local_action,
            agent::plan_note,
            agent::steer,
            agent::approve_note,
            agent::preview,
            audio::mic_begin,
            audio::mic_finish,
            screen::windows,
            screen::screen_start,
            screen::screen_plan,
            screen::screen_pair,
            screen::screen_steer,
            screen::screen_manual,
            screen::screen_approve
        ])
        .run(tauri::generate_context!())
        .expect("desktop runtime");
}
