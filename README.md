<img src="ui/opensky.svg" align="right" width="72" alt="OpenSky logo">

# OpenSky Desktop

**An open-source desktop AI assistant for Windows, macOS and Linux.** Point at a button in a selected window, dictate an instruction, or review the next click proposed by Codex or a vision-capable MCP agent. The local Rust host controls input. The Tauri panel follows your system's light and dark themes.

[![Desktop tests](https://github.com/hemreduru/opensky-desktop/actions/workflows/desktop.yml/badge.svg)](https://github.com/hemreduru/opensky-desktop/actions/workflows/desktop.yml) · [Türkçe](README.tr.md) · [Setup and MCP](docs/GUIDE.md) · [Platform tests](docs/STATUS.md) · [Roadmap](docs/PLAN.md) · [MIT](LICENSE)

<p align="center">
  <img src="docs/panel-light.png" width="46%" align="top" alt="Light Guide mode pointing at a calendar button">
  <img src="docs/panel-dark.png" width="46%" align="top" alt="Dark Act mode waiting for the user to confirm one click">
</p>

*The Turkish panel in a browser test with a simulated calendar. This is an unsigned developer preview. Use disposable, non-sensitive windows.*

## Can it control a browser or another desktop app?

Yes, when the OS permits capture and input. Window mode works by selecting a visible window, without an editor-specific plugin. Start with **Pencere seç** and open the preview. Click a point yourself, send the image and a prompt to Codex, or share that one frame with a trusted MCP client.

| Mode | What happens |
| --- | --- |
| Göster · Guide | A ring points out the target. No mouse or keyboard input is dispatched. |
| Uygula · Act | Review a click, double-click, short scroll, text entry or supported key. Each window gesture requires local confirmation. |
| Durdur · Stop | Revoke the current session locally. Ctrl+Shift+F8 is the default shortcut. Input already delivered cannot be recalled. |

In a browser, try “Where is the search button?” in Guide. In Act, review a click on the search field. Take a new preview before typing. Each step is separate. Check the visible result yourself. A second capture detects large visual changes, but cannot determine the meaning of a button.

**Note editing** has a separate workflow. Supported editors expose text through native controls. OpenSky appends the reviewed proposal line by line and reads it back. A paired MCP client with note Act permission can append text directly for that session.

## Quick start

Install stable Rust, the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) and the [platform dependencies](docs/GUIDE.md). The panel UI is included. Manual controls run without an AI account.

~~~sh
git clone https://github.com/hemreduru/opensky-desktop.git
cd opensky-desktop
cargo build --workspace --locked
cargo test --workspace --locked
cargo run --locked -p opensky-desktop
~~~

For a packaged pilot, see [builds from the packaging workflow](https://github.com/hemreduru/opensky-desktop/actions/workflows/pilot.yml) and [launch instructions](PILOT.md). Artifacts are temporary and can require a GitHub login. The UI is currently Turkish.

## What runs locally?

- **Desktop control** uses Windows Graphics Capture and UI Automation, macOS ScreenCaptureKit and Accessibility, or X11 and AT-SPI on Linux. General window input on native Wayland is unsupported.
- **The agent connection** uses Codex App Server or the bundled stdio Model Context Protocol server. The desktop panel selects the window. OpenSky exposes no tool for choosing arbitrary windows, shell execution or arbitrary key combinations.
- **Push-to-talk** transcribes with a local multilingual whisper.cpp model, or optionally with an OpenAI transcription service using a separate API key. Check the final text before submitting it.
- **Glass appearance** uses Windows Acrylic or macOS vibrancy when available, with an opaque fallback on Linux and when transparency is disabled.

## Frequently asked questions

**Is this an OpenAI product?** OpenSky is an independent project inspired by the interaction model of [Skydive](https://openai.com/index/meet-skydive/). It has no affiliation with OpenAI and uses its own implementation.

**Which AI agents work?** Codex CLI has a dedicated integration. A compatible MCP client can use the stdio bridge with an ephemeral pairing code. Window inspection requires image support. See [the tool reference and test configuration](docs/GUIDE.md).

**Does it control every app?** Permission dialogs, protected content, inaccessible text fields, elevated windows and some remote or graphics-heavy applications may fail. Clicks and shortcuts may have irreversible effects. Never use a preview to approve a sensitive action.

**How can I report a bug?** [Open an issue](https://github.com/hemreduru/opensky-desktop/issues) with your OS, display scale, application version and reproducible steps. Use synthetic data. Remove pairing codes, secrets and private screenshots.

[MIT license](LICENSE) · [Platform verification](docs/STATUS.md)
