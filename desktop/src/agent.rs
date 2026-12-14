use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use opensky::codex::{self, Proposal};
use tokio::sync::mpsc;

#[derive(Default)]
pub(super) struct Planning {
    frame: Option<(String, View)>,
    edits: Option<mpsc::Sender<String>>,
    pending: Option<(Proposal, View)>,
}

fn in_job<T>(app: &AppHandle, job: &str, f: impl FnOnce(&mut Planning) -> Result<T>) -> Result<T> {
    let mut host = state(app).lock().map_err(|_| "state")?;
    if host.active_job.as_deref() != Some(job) || host.pairing.is_some() {
        return Err("stopped".into());
    }
    f(&mut host.planning)
}

/// Only the user-facing panel can request or preview an image.
#[tauri::command]
pub(super) async fn preview(app: AppHandle, job: String) -> Result<String> {
    let session = current(&app, &job)?;
    let (png, view) = tokio::task::spawn_blocking(move || {
        let view = session.observe()?.view;
        let png = session.screenshot()?;
        if session.observe()?.view != view {
            return Err("stale_frame".to_owned());
        }
        Ok((png, view))
    })
    .await
    .map_err(|_| "capture_failed")??;
    if png.len() > 8_000_000 {
        return Err("window_too_large".into());
    }
    let frame = format!("data:image/png;base64,{}", STANDARD.encode(png));
    in_job(&app, &job, |p| {
        p.frame = Some((frame.clone(), view));
        Ok(())
    })?;
    Ok(frame)
}

#[tauri::command]
pub(super) async fn plan_note(
    app: AppHandle,
    job: String,
    task: String,
    share_image: bool,
) -> Result<Proposal> {
    let session = current(&app, &job)?;
    let worker = session.clone();
    let view = tokio::task::spawn_blocking(move || worker.observe())
        .await
        .map_err(|_| "driver_failed")??
        .view;
    let (tx, changes) = mpsc::channel(8);
    let image = in_job(&app, &job, |p| {
        if p.edits.is_some() {
            return Err("already_running".into());
        }
        let image = match (share_image, p.frame.take()) {
            (true, Some((image, old))) if old == view => Some(image),
            (true, _) => return Err("stale_frame".into()),
            _ => None,
        };
        p.edits = Some(tx);
        p.pending = None;
        Ok(image)
    })?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "workspace_error")?
        .join("planner");
    let draft = codex::propose(
        &dir,
        codex::Input {
            task,
            document: view.text.clone(),
            guide: session.mode == Mode::Guide,
            image,
            changes,
            permit: session.permit.clone(),
        },
    )
    .await;
    in_job(&app, &job, |p| {
        p.edits = None;
        let draft = draft?;
        if session.mode == Mode::Act && !draft.lines.is_empty() {
            p.pending = Some((draft.clone(), view));
        }
        Ok(draft)
    })
}

#[tauri::command]
pub(super) fn steer(app: AppHandle, job: String, text: String) -> Result<()> {
    in_job(&app, &job, |p| {
        p.edits
            .as_ref()
            .ok_or("no_live_turn")?
            .try_send(text)
            .map_err(|_| "no_live_turn".into())
    })
}

#[tauri::command]
pub(super) async fn approve_note(app: AppHandle, job: String) -> Result<usize> {
    let session = current(&app, &job)?;
    let (draft, old) = in_job(&app, &job, |p| {
        p.pending.take().ok_or("missing_proposal".into())
    })?;
    let worker = session.clone();
    let mut view = tokio::task::spawn_blocking(move || worker.observe())
        .await
        .map_err(|_| "driver_failed")??;
    if old != view.view || session.mode != Mode::Act {
        return Err("target_changed".into());
    }
    let count = draft.lines.len();
    let mut written = 0;
    for (i, line) in draft.lines.into_iter().enumerate() {
        let text = if i == 0 && (view.view.text.is_empty() || view.view.text.ends_with('\n')) {
            line
        } else {
            format!("\n{line}")
        };
        if text.is_empty() {
            continue;
        }
        let worker = session.clone();
        let request = Request {
            session: view.session,
            observation: view.observation.clone(),
            operation: view.observation,
            element: view.view.element,
            action: Action::TypeText { text },
        };
        view = tokio::task::spawn_blocking(move || worker.run(&request))
            .await
            .map_err(|_| "driver_failed")??;
        written += 1;
        session.permit.check()?;
        let _ = app.emit_to("main", "line_written", (&job, i + 1, count));
        if i + 1 < count {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        }
    }
    Ok(written)
}
