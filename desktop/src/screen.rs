//! User-selected window. Exactly one gesture can be approved per frame.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use opensky::{
    codex,
    computer::{Computer, Gesture, Step},
};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub(super) struct Screen {
    target: Target,
    mode: Mode,
    pub permit: Permit,
    frame: Option<String>,
    bounds: Option<Bounds>,
    pending: Option<Step>,
    paired: bool,
    changes: Option<mpsc::Sender<String>>,
    at: Instant,
}

#[tauri::command]
pub(super) async fn windows() -> Result<Vec<Target>> {
    tokio::task::spawn_blocking(|| Native.windows())
        .await
        .map_err(|_| "driver_failed")?
}

fn with_screen<T>(
    app: &AppHandle,
    job: &str,
    f: impl FnOnce(&mut Screen) -> Result<T>,
) -> Result<T> {
    let mut host = state(app).lock().map_err(|_| "state")?;
    if host.active_job.as_deref() != Some(job) {
        return Err("stopped".into());
    }
    let screen = host.screen.as_mut().ok_or("no_target")?;
    screen.permit.check()?;
    if screen.at.elapsed() > Duration::from_secs(120) {
        return Err("stale_frame".into());
    }
    f(screen)
}

#[tauri::command]
pub(super) async fn screen_start(
    app: AppHandle,
    job: String,
    target: Target,
    mode: Mode,
) -> Result<String> {
    let permit = Permit::default();
    {
        let mut h = state(&app).lock().map_err(|_| "state")?;
        end(&mut h);
        h.active_job = Some(job.clone());
        h.screen = Some(Screen {
            target: target.clone(),
            mode,
            permit: permit.clone(),
            bounds: None,
            frame: None,
            pending: None,
            paired: false,
            changes: None,
            at: Instant::now(),
        });
    }
    hide(&app);
    let t = target.clone();
    let (b, png) = tokio::task::spawn_blocking(move || {
        permit.check()?;
        let b = Native.geometry(&t)?;
        let png = Native.frame(&t)?;
        permit.check()?;
        if Native.geometry(&t)? != b {
            return Err("target_changed".to_string());
        }
        Ok((b, png))
    })
    .await
    .map_err(|_| "driver_failed")??;
    if png.len() > 8_000_000 {
        return Err("window_too_large".into());
    }
    let url = format!("data:image/png;base64,{}", STANDARD.encode(png));
    with_screen(&app, &job, |s| {
        s.frame = Some(url.clone());
        s.bounds = Some(b);
        Ok(())
    })?;
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(650)).await;
            if !is_current(&a, &job) {
                break;
            }
            let t = target.clone();
            let valid = matches!(tokio::task::spawn_blocking(move||Native.geometry(&t)).await,Ok(Ok(rect)) if rect==b);
            if !valid || with_screen(&a, &job, |_| Ok(())).is_err() {
                if let Ok(mut h) = state(&a).lock() {
                    if h.active_job.as_ref() != Some(&job) {
                        break;
                    }
                    end(&mut h);
                }
                hide(&a);
                let _ = a.emit_to("main", "halted", "target_inactive");
                break;
            }
        }
    });
    Ok(url)
}

fn stage(app: &AppHandle, job: &str, mut step: Step) -> Result<Step> {
    let b = with_screen(app, job, |s| {
        step.check()?;
        if s.mode == Mode::Guide && step.action != Gesture::Done {
            step.action = Gesture::Point;
            step.key.clear();
            step.text.clear();
            step.lines = 0;
        }
        let b = s.bounds.ok_or("no_frame")?;
        s.changes = None;
        s.pending = Some(step.clone());
        Ok(b)
    })?;
    if matches!(
        step.action,
        Gesture::Point | Gesture::Click | Gesture::DoubleClick | Gesture::Scroll
    ) {
        let (x, y) = step.point(b)?;
        show_outline(
            app,
            Bounds {
                x: x.saturating_sub(23),
                y: y.saturating_sub(23),
                width: 46,
                height: 46,
            },
            job,
        )?;
    } else {
        hide(app);
    }
    Ok(step)
}

#[tauri::command]
pub(super) async fn screen_plan(app: AppHandle, job: String, task: String) -> Result<Step> {
    let (tx, changes) = mpsc::channel(8);
    let (image, guide, permit) = with_screen(&app, &job, |s| {
        if s.changes.is_some() || s.paired {
            return Err("busy".into());
        }
        let image = s.frame.clone().ok_or("no_frame")?;
        s.pending = None;
        s.changes = Some(tx);
        Ok((image, s.mode == Mode::Guide, s.permit.clone()))
    })?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "workspace_error")?
        .join("planner");
    let step = codex::visual(
        &dir,
        codex::Input {
            task,
            guide,
            permit,
            document: String::new(),
            changes,
            image: Some(image),
        },
    )
    .await?;
    stage(&app, &job, step)
}

#[tauri::command]
pub(super) fn screen_steer(app: AppHandle, job: String, text: String) -> Result<()> {
    with_screen(&app, &job, |s| {
        s.changes
            .as_ref()
            .ok_or("no_live_turn")?
            .try_send(text)
            .map_err(|_| "no_live_turn".into())
    })
}

#[tauri::command]
pub(super) fn screen_manual(app: AppHandle, job: String, step: Step) -> Result<Step> {
    with_screen(&app, &job, |s| {
        if s.paired || s.changes.is_some() {
            Err("busy".into())
        } else {
            Ok(())
        }
    })?;
    stage(&app, &job, step)
}

#[tauri::command]
pub(super) async fn screen_approve(app: AppHandle, job: String, step: Step) -> Result<()> {
    let (target, b, permit, url) = with_screen(&app, &job, |s| {
        if s.mode != Mode::Act || matches!(step.action, Gesture::Point | Gesture::Done) {
            return Err("read_only".into());
        }
        if s.pending.take().as_ref() != Some(&step) {
            return Err("stale_step".into());
        }
        let url = s.frame.take().ok_or("no_frame")?;
        Ok((
            s.target.clone(),
            s.bounds.take().ok_or("no_frame")?,
            s.permit.clone(),
            url,
        ))
    })?;
    hide(&app);
    let panel = app.get_webview_window("main").ok_or("panel_missing")?;
    panel.set_always_on_top(false).map_err(|_| "panel_failed")?;
    let result = tokio::task::spawn_blocking(move || {
        permit.check()?;
        if Native.geometry(&target)? != b {
            return Err("target_changed".into());
        }
        let before = STANDARD
            .decode(
                url.strip_prefix("data:image/png;base64,")
                    .ok_or("bad_frame")?,
            )
            .map_err(|_| "bad_frame")?;
        let after = Native.frame(&target)?;
        opensky::computer::unchanged(&before, &after, &step)?;
        permit.check()?;
        Native.dispatch(&target, b, &step, &permit)
    })
    .await;
    let _ = panel.set_always_on_top(true);
    let _ = panel.set_focus();
    result.map_err(|_| "driver_failed")?
}

#[tauri::command]
pub(super) async fn screen_pair(app: AppHandle, job: String) -> Result<String> {
    let (permit, mode, png) = with_screen(&app, &job, |s| {
        if s.changes.is_some() || s.paired {
            return Err("busy".into());
        }
        let image = s
            .frame
            .as_ref()
            .and_then(|f| f.strip_prefix("data:image/png;base64,"))
            .ok_or("no_frame")?
            .to_owned();
        s.pending = None;
        s.paired = true;
        Ok((s.permit.clone(), s.mode, image))
    })?;
    hide(&app);
    let handle = app.clone();
    let nonce = job.clone();
    let pair = ipc::listen_window(permit, mode, png, move |step| {
        let step = stage(&handle, &nonce, step)?;
        handle
            .emit_to("main", "window_suggestion", (&nonce, step))
            .map_err(|_| "panel_failed".into())
    })?;
    let code = pair.grant.code();
    let mut h = state(&app).lock().map_err(|_| "state")?;
    if h.active_job.as_ref() != Some(&job) {
        return Err("stopped".into());
    }
    h.pairing = Some(pair);
    Ok(code)
}
