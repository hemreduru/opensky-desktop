//! OS accessibility helpers receive structured messages on stdin, never a shell command.
use crate::{Action, Driver, Permit, Result, Target, View};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

pub struct Native;
#[cfg(target_os = "linux")]
fn helper() -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.args(["-I", "-c", include_str!("linux.py")]);
    Ok(cmd)
}
#[cfg(target_os = "macos")]
fn helper() -> Result<Command> {
    let mut path = std::env::current_exe().map_err(|_| "helper_path")?;
    path.set_file_name("opensky-access");
    if !path.is_file()
        && let Some(profile) = path
            .ancestors()
            .find(|p| p.file_name().is_some_and(|s| s == "deps" || s == "build"))
            .and_then(std::path::Path::parent)
    {
        path = profile.join("opensky-access");
    }
    Ok(Command::new(path))
}

fn exchange<T: DeserializeOwned>(data: Value, permit: Option<&Permit>) -> Result<T> {
    let mut child = helper()?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(
            if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
                Stdio::inherit()
            } else {
                Stdio::null()
            },
        )
        .spawn()
        .map_err(|_| "helper_missing")?;
    let mut input = child.stdin.take().ok_or("stdin")?;
    let output = child.stdout.take().ok_or("stdout")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output.take(32_000_000)).lines().take(3) {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let answer = (|| {
        writeln!(input, "{data}").map_err(|_| "helper_input")?;
        let read = || {
            rx.recv_timeout(Duration::from_secs(5))
                .map_err(|_| "helper_timeout_or_unavailable".to_owned())
        };
        let mut line = read()?;
        for boundary in ["ready", "dispatch"] {
            if line != boundary {
                break;
            }
            permit.ok_or("unexpected_action")?.check()?;
            writeln!(input, "commit").map_err(|_| "dispatch_failed")?;
            line = read()?;
        }
        let value: Value = serde_json::from_str(&line).map_err(|_| "helper_protocol")?;
        if let Some(msg) = value["error"].as_str() {
            return Err(msg.into());
        }
        serde_json::from_value(value).map_err(|_| "invalid_platform_reply".into())
    })();
    drop(input);
    if answer.is_err() && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        eprintln!(
            "Platform helper exit {:?}, code {:?}",
            child.try_wait(),
            answer.as_ref().err()
        );
    }
    let _ = child.kill();
    let _ = child.wait();
    answer
}

impl Driver for Native {
    fn targets(&self) -> Result<Vec<Target>> {
        exchange(json!({"op":"list"}), None)
    }
    fn inspect(&self, t: &Target) -> Result<View> {
        exchange(
            json!({"op":"read","target":t,"owner":std::process::id()}),
            None,
        )
    }
    fn apply(&self, t: &Target, v: &View, a: &Action, permit: &Permit) -> Result<()> {
        exchange(
            json!({"op":"act","target":t,"view":v,"action":a,"owner":std::process::id()}),
            Some(permit),
        )
    }
    fn screenshot(&self, t: &Target) -> Result<Vec<u8>> {
        let image: String = exchange(
            json!({"op":"capture","target":t,"owner":std::process::id()}),
            None,
        )?;
        STANDARD.decode(image).map_err(|_| "capture_failed".into())
    }
}

use crate::{
    Bounds,
    computer::{Computer, Step},
};
impl Computer for Native {
    fn windows(&self) -> Result<Vec<Target>> {
        exchange(json!({"op":"windows","owner":std::process::id()}), None)
    }
    fn geometry(&self, t: &Target) -> Result<Bounds> {
        exchange(
            json!({"op":"geometry","target":t,"owner":std::process::id()}),
            None,
        )
    }
    fn frame(&self, t: &Target) -> Result<Vec<u8>> {
        let raw: String = exchange(
            json!({"op":"frame","target":t,"owner":std::process::id()}),
            None,
        )?;
        STANDARD.decode(raw).map_err(|_| "capture_failed".into())
    }
    fn dispatch(&self, t: &Target, b: Bounds, step: &Step, permit: &Permit) -> Result<()> {
        let (x, y) = step.point(b)?;
        permit.check()?;
        exchange(
            json!({"op":"dispatch","target":t,"bounds":b,"owner":std::process::id(),
            "x":x,"y":y,"step":step}),
            Some(permit),
        )
    }
}
