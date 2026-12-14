//! Speech providers operate on a bounded mono PCM stream. They never dispatch actions.
use crate::{Permit, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::process::Stdio;
use tokio::{
    io::AsyncWriteExt,
    sync::mpsc,
    time::{Duration, timeout},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

pub type Samples = mpsc::Receiver<Vec<i16>>;
const LIMIT: usize = 60 * 24_000;

#[derive(Default)]
pub struct Resample {
    carry: u64,
    sum: f32,
    count: u32,
}
impl Resample {
    /// Preserve the fractional conversion position across device callbacks.
    pub fn convert(&mut self, mono: impl Iterator<Item = f32>, hz: u32, out: u32) -> Vec<i16> {
        let mut result = Vec::new();
        if hz == 0 || out == 0 {
            return result;
        }
        for value in mono {
            self.sum += value.clamp(-1., 1.);
            self.count += 1;
            self.carry += out as u64;
            if self.carry >= hz as u64 {
                let sample = (self.sum / self.count as f32 * i16::MAX as f32).round() as i16;
                while self.carry >= hz as u64 {
                    self.carry -= hz as u64;
                    result.push(sample);
                }
                self.sum = 0.;
                self.count = 0;
            }
        }
        result
    }
}

fn wav(data: &[i16]) -> Vec<u8> {
    let len = data.len() as u32 * 2;
    let mut buffer = b"RIFF".to_vec();
    buffer.extend((36 + len).to_le_bytes());
    buffer.extend(b"WAVEfmt ");
    buffer.extend(16u32.to_le_bytes());
    buffer.extend([1, 0, 1, 0]);
    buffer.extend(16000u32.to_le_bytes());
    buffer.extend(32000u32.to_le_bytes());
    buffer.extend([2, 0, 16, 0]);
    buffer.extend(b"data");
    buffer.extend(len.to_le_bytes());
    buffer.extend(data.iter().flat_map(|x| x.to_le_bytes()));
    buffer
}

fn valid(text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 2000 || text.contains('\0') {
        return Err("no_speech".into());
    }
    Ok(text.to_owned())
}

pub fn available(cloud: bool) -> bool {
    if cloud {
        return std::env::var("OPENAI_API_KEY").is_ok_and(|s| !s.trim().is_empty());
    }
    ["OPENSKY_WHISPER_BIN", "OPENSKY_WHISPER_MODEL"]
        .iter()
        .all(|key| {
            std::env::var_os(key).is_some_and(|p| {
                std::path::Path::new(&p).is_absolute() && std::path::Path::new(&p).is_file()
            })
        })
}

pub async fn local(mut stream: Samples, lang: &str, permit: Permit) -> Result<String> {
    if !matches!(lang, "tr" | "en") || !available(false) {
        return Err("whisper_config".into());
    }
    let mut samples = Vec::new();
    while let Some(block) = stream.recv().await {
        permit.check()?;
        if samples.len() + block.len() > 60 * 16_000 {
            return Err("speech_limit".into());
        }
        samples.extend(block);
    }
    permit.check()?;
    if samples.len() < 3200 {
        return Err("no_speech".into());
    }
    let mut cmd = tokio::process::Command::new(
        std::env::var_os("OPENSKY_WHISPER_BIN").ok_or("whisper_config")?,
    );
    cmd.arg("-m")
        .arg(std::env::var_os("OPENSKY_WHISPER_MODEL").ok_or("whisper_config")?)
        .args(["-l", lang, "-nt", "-np", "-otxt", "-of", "-", "-f", "-"]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "whisper_start")?;
    let mut input = child.stdin.take().ok_or("whisper_io")?;
    input
        .write_all(&wav(&samples))
        .await
        .map_err(|_| "whisper_io")?;
    drop(input);
    let out = timeout(Duration::from_secs(60), child.wait_with_output())
        .await
        .map_err(|_| "speech_timeout")?
        .map_err(|_| "whisper_io")?;
    permit.check()?;
    if !out.status.success() {
        return Err("whisper_failed".into());
    }
    valid(std::str::from_utf8(&out.stdout).map_err(|_| "whisper_encoding")?)
}

fn event(value: &Value, committed: bool, partial: &mut impl FnMut(&str)) -> Result<Option<String>> {
    match value["type"].as_str() {
        Some("conversation.item.input_audio_transcription.delta") => {
            if let Some(text) = value["delta"].as_str() {
                partial(text);
            }
            Ok(None)
        }
        Some("conversation.item.input_audio_transcription.completed") if committed => {
            valid(value["transcript"].as_str().ok_or("no_speech")?).map(Some)
        }
        Some("error" | "conversation.item.input_audio_transcription.failed") => {
            Err("transcription_error".into())
        }
        _ => Ok(None),
    }
}

/// A session carries a single push-to-talk turn and has no automatic VAD.
pub async fn realtime(
    mut stream: Samples,
    permit: Permit,
    mut partial: impl FnMut(&str),
) -> Result<String> {
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| "missing_api_key")?;
    let mut request = "wss://api.openai.com/v1/realtime?intent=transcription"
        .into_client_request()
        .map_err(|_| "speech_request")?;
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {key}")
            .parse()
            .map_err(|_| "missing_api_key")?,
    );
    let (mut socket, _) = timeout(Duration::from_secs(10), connect_async(request))
        .await
        .map_err(|_| "speech_timeout")?
        .map_err(|_| "speech_connection")?;
    let config = json!({"type":"session.update","session":{"type":"transcription","audio":{"input":{
        "format":{"type":"audio/pcm","rate":24000},"transcription":{"model":"gpt-live-transcribe"},"turn_detection":null
    }}}});
    socket
        .send(Message::Text(config.to_string().into()))
        .await
        .map_err(|_| "speech_connection")?;
    let mut committed = false;
    let mut ready = false;
    let mut count = 0;
    loop {
        tokio::select! {
            sample=stream.recv(),if !committed && ready=>{
                permit.check()?;
                let packet=if let Some(block)=sample {
                    count+=block.len();
                    if count>LIMIT{return Err("speech_limit".into());}
                    let bytes:Vec<_>=block.iter().flat_map(|s|s.to_le_bytes()).collect();
                    json!({"type":"input_audio_buffer.append","audio":STANDARD.encode(bytes)})
                }else {
                    if count<4800{return Err("no_speech".into());}
                    committed=true;
                    json!({"type":"input_audio_buffer.commit"})
                };
                socket.send(Message::Text(packet.to_string().into())).await.map_err(|_|"speech_connection")?;
            }
            msg=socket.next()=>{
                permit.check()?;
                match msg{
                    Some(Ok(Message::Text(raw)))=>{
                        let value:Value=serde_json::from_str(&raw).map_err(|_|"speech_protocol")?;
                        if value["type"]=="session.updated"{ready=true;}
                        if let Some(text)=event(&value,committed,&mut partial)?{return Ok(text);}
                    }
                    None|Some(Err(_))|Some(Ok(Message::Close(_)))=>return Err("speech_connection".into()),
                    _=>{}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_finalize_after_release() {
        let mut seen = String::new();
        let delta =
            json!({"type":"conversation.item.input_audio_transcription.delta","delta":"Baş"});
        let end = json!({"type":"conversation.item.input_audio_transcription.completed","transcript":"Başlık"});
        assert_eq!(
            event(&delta, false, &mut |s| seen.push_str(s)).unwrap(),
            None
        );
        assert_eq!(seen, "Baş");
        assert_eq!(event(&end, false, &mut |_| {}).unwrap(), None);
        assert_eq!(
            event(&end, true, &mut |_| {}).unwrap().as_deref(),
            Some("Başlık")
        );
        assert!(event(&json!({"type":"error"}), true, &mut |_| {}).is_err());
    }
    #[test]
    fn mic_frames_match_expected_sample_count() {
        for rate in [16000, 22050, 44100, 48000, 96000] {
            let mut converter = Resample::default();
            let input = vec![0.3; rate];
            let mut pcm = Vec::new();
            for frame in input.chunks(319) {
                pcm.extend(converter.convert(frame.iter().copied(), rate as u32, 16000));
            }
            assert_eq!(pcm.len(), 16000);
            let audio = wav(&pcm);
            assert_eq!(audio.len(), 32044);
            assert_eq!(&audio[..4], b"RIFF");
        }
    }
}
