//! Local-only IPC. Each pairing code is single-session and must stay out of logs.
use crate::{Action, Observation, Request, Result, Session};
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, ListenerOptions, Name,
    tokio::{Stream, prelude::*},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    time::{Duration, timeout},
};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct Grant {
    endpoint: String,
    secret: String,
}

impl Grant {
    pub fn from_code(code: &str) -> Result<Self> {
        let (endpoint, secret) = code.split_once('.').ok_or("invalid_pairing")?;
        for part in [endpoint, secret] {
            if Uuid::parse_str(part)
                .map_err(|_| "invalid_pairing")?
                .to_string()
                != part
            {
                return Err("invalid_pairing".into());
            }
        }
        Ok(Self {
            endpoint: endpoint.into(),
            secret: secret.into(),
        })
    }
    pub fn code(&self) -> String {
        format!("{}.{}", self.endpoint, self.secret)
    }
    fn name(&self) -> std::io::Result<Name<'static>> {
        let name = format!("opensky-{}.sock", self.endpoint);
        if GenericNamespaced::is_supported() {
            name.to_ns_name::<GenericNamespaced>()
        } else {
            std::path::Path::new("/tmp")
                .join(name)
                .to_fs_name::<GenericFilePath>()
        }
    }
    pub async fn request(&self, request: Option<Request>) -> Result<Observation> {
        timeout(Duration::from_secs(12), async {
            let mut socket = Stream::connect(self.name().map_err(|_| "bad_endpoint")?)
                .await
                .map_err(|_| "pair_again")?;
            let body = Envelope {
                secret: self.secret.clone(),
                request,
            };
            write(&mut socket, &body).await?;
            read::<Result<Observation>>(&mut socket, 524288).await?
        })
        .await
        .map_err(|_| "host_timeout")?
    }
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    secret: String,
    request: Option<Request>,
}

async fn write<T: Serialize>(socket: &mut Stream, data: &T) -> Result<()> {
    let mut bytes = serde_json::to_vec(data).map_err(|_| "invalid_message")?;
    bytes.push(b'\n');
    socket
        .write_all(&bytes)
        .await
        .map_err(|_| "connection_closed".into())
}

async fn read<T: serde::de::DeserializeOwned>(socket: &mut Stream, max: u64) -> Result<T> {
    let mut line = Vec::new();
    BufReader::new(socket.take(max))
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| "read_error")?;
    if line.last() != Some(&b'\n') {
        return Err("incomplete_message".into());
    }
    serde_json::from_slice(&line).map_err(|_| "invalid_message".into())
}

pub type Observer = Arc<dyn Fn(&Observation, Option<&Action>) + Send + Sync>;

pub struct Pairing {
    pub grant: Grant,
    task: tokio::task::JoinHandle<()>,
    session: Arc<Session>,
}

impl Drop for Pairing {
    fn drop(&mut self) {
        self.session.stop();
        self.task.abort();
    }
}

pub fn listen(session: Arc<Session>, observer: Observer) -> Result<Pairing> {
    let grant = Grant {
        endpoint: Uuid::new_v4().to_string(),
        secret: Uuid::new_v4().to_string(),
    };
    let name = grant.name().map_err(|_| "bad_endpoint")?;
    let socket = ListenerOptions::new()
        .name(name)
        .create_tokio()
        .map_err(|_| "cannot_listen")?;
    let secret = grant.secret.clone();
    let host = session.clone();
    let task = tokio::spawn(async move {
        while host.permit.check().is_ok() {
            let Ok(mut stream) = socket.accept().await else {
                break;
            };
            let Ok(Ok(msg)) =
                timeout(Duration::from_secs(3), read::<Envelope>(&mut stream, 32768)).await
            else {
                continue;
            };
            if msg.secret != secret {
                continue;
            }
            let session = host.clone();
            let observer = observer.clone();
            let response = tokio::task::spawn_blocking(move || {
                let view = match &msg.request {
                    Some(req) => session.run(req),
                    None => session.observe(),
                }?;
                session.permit.check()?;
                observer(&view, msg.request.as_ref().map(|r| &r.action));
                Ok::<_, String>(view)
            })
            .await
            .unwrap_or_else(|_| Err("driver_failure".into()));
            let _ = timeout(Duration::from_secs(2), write(&mut stream, &response)).await;
        }
    });
    Ok(Pairing {
        grant,
        task,
        session,
    })
}
