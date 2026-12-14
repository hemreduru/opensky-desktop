//! Independent NDJSON client exercises the packaged rmcp server and local IPC.
use opensky::{ipc, *};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Note(Mutex<String>);
impl Driver for Note {
    fn targets(&self) -> Result<Vec<Target>> {
        Ok(vec![Target {
            id: "one".into(),
            app: "Fixture".into(),
            title: "test".into(),
        }])
    }
    fn inspect(&self, _: &Target) -> Result<View> {
        Ok(View {
            element: "document".into(),
            bounds: Bounds {
                x: 1,
                y: 2,
                width: 250,
                height: 350,
            },
            active: true,
            editable: true,
            text: self.0.lock().unwrap().clone(),
        })
    }
    fn apply(&self, _: &Target, _: &View, a: &Action, permit: &Permit) -> Result<()> {
        permit.check()?;
        if let Action::TypeText { text } = a {
            self.0.lock().unwrap().push_str(text);
        }
        Ok(())
    }
}

struct Client(Child);
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Client {
    fn send(&mut self, msg: Value) {
        writeln!(self.0.stdin.as_mut().unwrap(), "{msg}").unwrap();
    }
    fn call(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        let mut reader = BufReader::new(self.0.stdout.as_mut().unwrap());
        for _ in 0..10 {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            let result: Value = serde_json::from_str(&line).unwrap();
            if result["id"] == id {
                assert!(result["error"].is_null(), "{result}");
                return result["result"].clone();
            }
        }
        panic!("no response");
    }
    fn tool(&mut self, id: i64, name: &str, args: Value) -> Value {
        let r = self.call(id, "tools/call", json!({"name":name,"arguments":args}));
        assert_ne!(r["isError"], true, "{r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
    }
}
fn scope(view: &Value, id: &str) -> Value {
    json!({"session":view["session"],"observation":view["observation"],"operation":id,"element":view["element"]})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_mcp_stdio_round_trip() {
    let d = Arc::new(Note::default());
    let session = Arc::new(Session::new(
        d.clone(),
        d.targets().unwrap().remove(0),
        Mode::Act,
    ));
    let highlighted = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let check = highlighted.clone();
    let pair = ipc::listen(
        session.clone(),
        Arc::new(move |_, action| {
            if let Some(Action::Highlight) = action {
                check.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }),
    )
    .unwrap();
    let code = pair.grant.code();
    let actor = tokio::task::spawn_blocking(move || {
        let mut client = Client(
            Command::new(env!("CARGO_BIN_EXE_opensky-mcp"))
                .env("OPENSKY_PAIRING", code)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let hello=client.call(1,"initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"independent-client","version":"0.1.0"}}));
        assert!(hello["capabilities"]["tools"].is_object(), "{hello}");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        let list = client.call(2, "tools/list", json!({}));
        let tools = list["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 6);
        for name in [
            "observe",
            "highlight",
            "type_text",
            "verify",
            "scroll",
            "invoke",
        ] {
            assert!(tools.iter().any(|t| t["name"] == name));
        }
        let v = client.tool(3, "observe", json!({}));
        let v = client.tool(4, "highlight", scope(&v, "A"));
        let mut args = scope(&v, "B");
        args["text"] = "Türkçe · Çarşamba".into();
        let v = client.tool(5, "type_text", args.clone());
        assert_eq!(v["text"], "Türkçe · Çarşamba");
        let v = client.tool(6, "verify", scope(&v, "C"));
        let duplicate = client.call(
            7,
            "tools/call",
            json!({"name":"type_text","arguments":args}),
        );
        assert_eq!(duplicate["isError"], true);
        session.stop();
        let stopped = client.call(
            8,
            "tools/call",
            json!({"name":"invoke","arguments":scope(&v,"D")}),
        );
        assert_eq!(stopped["isError"], true);
    });
    tokio::time::timeout(std::time::Duration::from_secs(30), actor)
        .await
        .unwrap()
        .unwrap();
    assert!(highlighted.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(*d.0.lock().unwrap(), "Türkçe · Çarşamba");
    drop(pair);
}
