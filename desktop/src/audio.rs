use super::*;
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::time::Duration;
use tokio::sync::mpsc;

pub(super) struct Voice {
    id: String,
    permit: Permit,
    release: Option<std::sync::mpsc::Sender<()>>,
    task: tauri::async_runtime::JoinHandle<()>,
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.permit.revoke();
        self.release.take();
        self.task.abort();
    }
}

fn capture<T>(
    device: &cpal::Device,
    config: StreamConfig,
    rate: u32,
    tx: mpsc::Sender<Vec<i16>>,
    permit: Permit,
) -> Result<cpal::Stream>
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    let source_rate = config.sample_rate;
    let channels = usize::from(config.channels);
    let mut converter = speech::Resample::default();
    let failure = permit.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                if permit.check().is_err() {
                    return;
                }
                let mono = data.chunks_exact(channels).map(|samples| {
                    samples.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32
                });
                let pcm = converter.convert(mono, source_rate, rate);
                if !pcm.is_empty() && tx.try_send(pcm).is_err() {
                    permit.revoke();
                }
            },
            move |_| failure.revoke(),
            None,
        )
        .map_err(|_| "mic_permission".into())
}

fn microphone(
    tx: mpsc::Sender<Vec<i16>>,
    rate: u32,
    permit: Permit,
    release: std::sync::mpsc::Receiver<()>,
) -> Result<()> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("mic_missing")?;
    let config = device
        .default_input_config()
        .map_err(|_| "mic_permission")?;
    let stream = match config.sample_format() {
        SampleFormat::I16 => capture::<i16>(&device, config.into(), rate, tx, permit.clone()),
        SampleFormat::F32 => capture::<f32>(&device, config.into(), rate, tx, permit.clone()),
        SampleFormat::I32 => capture::<i32>(&device, config.into(), rate, tx, permit.clone()),
        SampleFormat::U16 => capture::<u16>(&device, config.into(), rate, tx, permit.clone()),
        _ => Err("mic_format".into()),
    }?;
    permit.check()?;
    if release.try_recv().is_ok() {
        return Err("no_speech".into());
    }
    stream.play().map_err(|_| "mic_permission")?;
    let at = std::time::Instant::now();
    loop {
        match release.recv_timeout(Duration::from_millis(25)) {
            Ok(()) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("stopped".into()),
            _ => {}
        }
        if permit.check().is_err() {
            return Err("mic_interrupted".into());
        }
        if at.elapsed() >= Duration::from_secs(59) {
            return Err("speech_limit".into());
        }
    }
    drop(stream);
    Ok(())
}

#[tauri::command]
pub(super) fn mic_begin(app: AppHandle, id: String, cloud: bool, language: String) -> Result<()> {
    if !matches!(language.as_str(), "tr" | "en") {
        return Err("bad_language".into());
    }
    if !speech::available(cloud) {
        return Err(if cloud {
            "missing_api_key"
        } else {
            "whisper_config"
        }
        .into());
    }
    let mut host = state(&app).lock().map_err(|_| "state")?;
    if host.voice.is_some() || host.session.is_some() || host.screen.is_some() {
        return Err("busy".into());
    }
    let (release, done) = std::sync::mpsc::channel();
    let (send, recv) = mpsc::channel(1024);
    let permit = Permit::default();
    let worker = permit.clone();
    let key = id.clone();
    let window = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let mic = worker.clone();
        let recording = tokio::task::spawn_blocking(move || {
            microphone(send, if cloud { 24000 } else { 16000 }, mic, done)
        });
        let provider = async {
            if cloud {
                speech::realtime(recv, worker.clone(), |delta| {
                    let _ = window.emit_to("main", "partial", (&key, delta));
                })
                .await
            } else {
                speech::local(recv, &language, worker.clone()).await
            }
        };
        let response = async {
            let (_, text) = tokio::try_join!(
                async { recording.await.map_err(|_| "mic_interrupted".to_owned())? },
                provider
            )?;
            worker.check()?;
            Ok::<_, String>(text)
        };
        let result = tokio::time::timeout(Duration::from_secs(120), response)
            .await
            .unwrap_or_else(|_| Err("speech_timeout".into()));
        let mut h = match state(&window).lock() {
            Ok(h) => h,
            Err(_) => return,
        };
        if h.voice.as_ref().is_some_and(|v| v.id == key) {
            let _ = window.emit_to("main", "transcript", (&key, result));
            h.voice = None;
        }
    });
    host.voice = Some(Voice {
        id,
        permit,
        release: Some(release),
        task,
    });
    Ok(())
}

#[tauri::command]
pub(super) fn mic_finish(app: AppHandle, id: String) -> Result<()> {
    let mut host = state(&app).lock().map_err(|_| "state")?;
    if let Some(v) = host.voice.as_mut()
        && v.id == id
    {
        v.release
            .take()
            .ok_or("not_listening")?
            .send(())
            .map_err(|_| "mic_interrupted")?;
    }
    Ok(())
}
