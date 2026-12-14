<img src="ui/opensky.svg" align="right" width="82" height="82" alt="OpenSky Desktop logo">

# OpenSky Desktop

**Open-source desktop AI assistant for Windows, macOS and Linux, built with Rust and Tauri.** OpenSky connects an AI agent to a window you select. Ask it to point out a control, review the next action, or dictate text while you work.

[English](README.md) · [Türkçe](README.tr.md) · [Development plan](docs/PLAN.md) · [Verification](docs/STATUS.md) · [MIT](LICENSE)

> **Pre-alpha** · Under active development. Check the [platform report](docs/STATUS.md) for what has actually been exercised before using a build with real documents.

## How does OpenSky work?

1. **Select a window.** Keep the target visible in a floating glass panel that follows your system's light or dark appearance.
2. **Choose Guide or Act.** Guide points to the intended location. Act permits a limited set of operations on the selected editor.
3. **Steer or stop.** A correction invalidates pending work. Stop takes effect locally, even when a model request is still in flight.

The first use case is a short note. Ask “Write a weekly plan”, then “Keep the heading and write the remaining items in Turkish”. The pilot targets text input, push-to-talk voice control, navigation and result verification.

## Why separate the AI agent from desktop control?

The **Model Context Protocol (MCP)** exposes observation and editing tools. The Rust host owns the selected window, input permissions and stop control. Codex App Server handles conversation and mid-task corrections. Other MCP clients can reuse the same tools, with steering support determined by the client.

| Component | Purpose |
| --- | --- |
| Rust session engine | Reject expired observations, repeated actions and work after cancellation |
| Tauri desktop panel | Glass UI, system theme, microphone state and visible stop control |
| Platform adapters | Windows UI Automation, macOS Accessibility and Linux AT-SPI |
| Local MCP bridge | Exchange scoped requests over stdio and local IPC |
| Voice input | Stream Turkish or English speech and wait for the final transcript before editing |

## Build from source

Install stable Rust and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system. Follow the [verification report](docs/STATUS.md) for current build coverage.

~~~sh
git clone https://github.com/hemreduru/opensky-desktop.git
cd opensky-desktop
cargo test --workspace --locked
cargo build --workspace --locked
cargo run --locked -p opensky-desktop
~~~

## Frequently asked questions

**Is this an OpenAI product?** OpenSky Desktop is an independent open-source project inspired by the interaction model of [Skydive](https://openai.com/index/meet-skydive/). It has no affiliation with OpenAI and does not depend on proprietary Skydive client code.

**Does a local controller mean offline AI?** The controller runs on your machine. A remote agent or speech service can receive the content you authorize. Keep private documents out of development builds.

**Does it support every application?** Application support depends on accessible controls and the platform permissions granted. The pilot focuses on note editors. Unsupported controls should remain read-only.

**How can I help?** [Report a reproducible issue](https://github.com/hemreduru/opensky-desktop/issues) with your OS version, display scale and editor version. Use synthetic text and remove account information, screenshots of private documents and credentials.

Released under the [MIT License](LICENSE).
