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
        assert_eq!(tools.len(), 8);
        for name in [
            "window_preview",
            "suggest_step",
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn window_preview_cannot_inject_input() {
    let queue = Arc::new(Mutex::new(Vec::new()));
    let review = queue.clone();
    let pair = ipc::listen_window(
        Permit::default(),
        Mode::Act,
        "aW1hZ2U=".into(),
        move |step| {
            review.lock().unwrap().push(step);
            Ok(())
        },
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
        client.call(1,"initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"preview-test","version":"0.1.0"}}));
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        let res = client.call(
            2,
            "tools/call",
            json!({"name":"window_preview","arguments":{}}),
        );
        assert_eq!(res["content"][1]["type"], "image");
        let meta: Value =
            serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
        let other = client.call(3, "tools/call", json!({"name":"observe","arguments":{}}));
        assert_eq!(other["isError"], true);
        let mut suggestion = json!({"name":"suggest_step","arguments":{"frame":"stale","x":400,"y":500,"action":"click","description":"Example"}});
        assert_eq!(
            client.call(4, "tools/call", suggestion.clone())["isError"],
            true
        );
        suggestion["arguments"]["frame"] = meta["frame"].clone();
        let ok = client.call(5, "tools/call", suggestion.clone());
        assert_eq!(ok["content"][0]["text"], "staged_for_local_review");
        assert_eq!(client.call(6, "tools/call", suggestion)["isError"], true);
    });
    tokio::time::timeout(std::time::Duration::from_secs(30), actor)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(queue.lock().unwrap().len(), 1);
    drop(pair);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "only follows native_editor_pilot on disposable CI hosts"]
async fn mcp_native_editor() {
    use opensky::platform::Native;
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let fixture = std::env::var("OPENSKY_FIXTURE").unwrap();
    assert_eq!(fixture.len(), 36);
    let target = Native
        .targets()
        .unwrap()
        .into_iter()
        .find(|t| t.title.contains(&fixture))
        .expect("fixture editor");
    let session = Arc::new(Session::new(Arc::new(Native), target, Mode::Act));
    let before = session.observe().unwrap().view.text;
    assert!(before.starts_with(&fixture) && before.ends_with("Son."));
    let mark = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let check = mark.clone();
    let pair = ipc::listen(
        session.clone(),
        Arc::new(move |_, a| {
            if let Some(Action::Highlight) = a {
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
        client.call(1,"initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"native-fixture","version":"0.1.0"}}));
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        let obs = client.tool(2, "observe", json!({}));
        let obs = client.tool(3, "highlight", scope(&obs, "mark"));
        let mut args = scope(&obs, "edit");
        args["text"] = "\nMCP · tamam".into();
        let obs = client.tool(4, "type_text", args);
        let _ = client.tool(5, "verify", scope(&obs, "check"));
    });
    tokio::time::timeout(std::time::Duration::from_secs(30), actor)
        .await
        .unwrap()
        .unwrap();
    assert!(mark.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(
        session.observe().unwrap().view.text,
        format!("{before}\nMCP · tamam")
    );
    println!(
        "Native MCP observe, highlight request, append and read-back passed on {}",
        session.target.app
    );
    drop(pair);
}
