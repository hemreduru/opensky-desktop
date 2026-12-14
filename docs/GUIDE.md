# OpenSky Desktop setup and MCP guide

[Home](../README.md) · [Türkçe](../README.tr.md) · [Verification](STATUS.md)

## Choose a platform

| Platform | Setup |
| --- | --- |
| Windows x64 | Use WebView2 and an ordinary desktop session. Build with stable Rust MSVC and the Windows SDK. |
| macOS 14+ | Use Xcode Command Line Tools for the Swift adapter. The pilot targets Apple Silicon. Keep opensky-access beside the executable. Check Accessibility and Screen Recording in System Settings. The helper's --check-permissions option reports existing grants. The microphone has a separate consent dialog. |
| Linux x64 | The pilot targets Ubuntu 24.04 with X11, XComposite, XTest and AT-SPI. The helper runs /usr/bin/python3 with system packages. Native Wayland window control is unsupported. Some accessible note editors may still work. |

Ubuntu build and runtime packages include libwebkit2gtk-4.1-dev, libgtk-3-dev, libxdo-dev, libayatana-appindicator3-dev, librsvg2-dev, libasound2-dev, libssl-dev, python3-gi, gir1.2-atspi-2.0, at-spi2-core, python3-xlib and python3-pil. See [the build workflow](../.github/workflows/desktop.yml).

Follow [Quick start](../README.md#quick-start). Manual controls need no account. Select a test window without private data. The interface starts in Turkish with **Göster** selected. Drag the header to move it. **Ayarlar** changes the controller, appearance, stop shortcut and voice provider.

## Control a selected window

**Uygulama kontrolü** is the default. Choose a visible window, then use the target or arrow button to capture a local preview. The image may contain private content. OpenSky has no general-purpose redaction.

- Pick a point yourself. In **Uygula**, select a single click, double-click, scroll, text or key. Typing requires a compatible focused input and at most 500 single-line characters.
- **Codex’e gönder** sends the preview and task to Codex. The suggested point, text or key is shown before input. A correction can request a replacement proposal in the same thread.
- **MCP ile paylaş** grants the holder of a temporary code access to this frame and one suggestion. Use a trusted client that accepts image results.
- **Onayla** consumes a proposed input. OpenSky rechecks the target and compares the frame immediately before dispatch. Screen changes can be missed, and the focused field can change. Inspect both the description and highlighted point. After each step check the target and select a fresh preview.
- **Yenile** starts over locally. **Durdur** revokes the grant. A window preview expires after 120 seconds. New window titles, geometry changes or loss of focus can end the session sooner. After a navigation, select the window again.

Supported keys include Tab, Enter, Escape, arrows, Home, End, Page Up, Page Down, Find, Location and Select All. Enter and clicks can submit forms. Keep passwords, payments, message sending, destructive edits and permission dialogs out of the pilot. Stop cannot undo an input that has reached the operating system.

## Edit a note

Start with a short blank document. Available adapters include Windows Notepad, macOS TextEdit, and Linux Mousepad and Pluma. An editor must expose a single compatible editing area.

- **Yerel metin** appends the literal text in Act mode.
- **Codex · Notlar** asks before sending the command and current document. Screenshot sharing is optional. During planning, type a change and use **Düzelt**. Review the new lines. **Onayla ve ekle** appends and checks each line. If you interrupt writing, inspect the existing document before requesting the remaining lines.
- **MCP istemcisi** opens a note session. A paired agent can read the entire note. Act lets it append, focus and scroll directly. It does not get the window screenshot through that pairing.

Codex integration needs a signed-in Codex CLI on PATH. The adapter starts a dedicated ephemeral app-server process with a read-only profile. It rejects unexpected tools and active MCP servers. If profile isolation fails, use manual mode. Codex usage counts against your account. Set OPENSKY_METRICS=1 for optional elapsed time and provider token counts on stderr, where available.

## Connect a Model Context Protocol client

Start a pairing in the panel. Launch opensky-mcp as a **stdio** server in a trusted local client. Set OPENSKY_PAIRING in the child process environment for that session. Never commit or publish the value. The following illustrates a common client configuration shape. Use your client's secret management or an ephemeral launch environment for the actual value.

~~~json
{
  "mcpServers": {
    "opensky": {
      "command": "/absolute/path/to/opensky-mcp",
      "env": { "OPENSKY_PAIRING": "SESSION_CODE_FROM_THE_PANEL" }
    }
  }
}
~~~

Use opensky-mcp.exe on Windows. The client must be restarted with a new code after Stop. The bridge has no network listener. A third-party client can still send the shared content to its own model service or use unrelated tools.

| Tool | Scope and result |
| --- | --- |
| window_preview | Window pairing only. Returns PNG and metadata containing frame and mode. |
| suggest_step | One proposal tied to frame. Supply action, x, y and description. Coordinates range from 0 to 1000 from top left. Supply text, key or lines for that action only. |
| observe | Note pairing only. Returns the current session, observation, element and note text. |
| highlight | Ask the panel to outline the editor. |
| invoke | Focus the editor in Act. |
| type_text | Append literal text in Act and read back. |
| scroll | Move up or down by up to 20 lines in Act. |
| verify | Check that the selected document still matches the previous observation. |

Every note action after observe requires the latest session, observation and element, and a fresh operation ID. Observations expire after 30 seconds. A mismatched result ends the session. Never retry an uncertain edit. A staged visual proposal reports no execution status. Only the user can approve it.

## Push-to-talk

Hold the microphone or focus it and hold Space. Release to transcribe. The transcript goes into the command field for review. During active work, pressing the microphone cancels the previous session before recording. Use **Durdur** or Escape to cancel. Recording is capped at 59 seconds.

- **Whisper · Yerel** needs an external [whisper.cpp](https://github.com/ggml-org/whisper.cpp) executable and a multilingual model. Set OPENSKY_WHISPER_BIN and OPENSKY_WHISPER_MODEL to absolute paths before launching. The test used whisper-cli b5907 and ggml-large-v3-turbo-q5_0.bin. Model weights are not bundled.
- **OpenAI · Çevrimiçi** streams microphone audio using OPENAI_API_KEY. This requires separate billing and compatible service access. Live cloud transcription has not been verified in this pilot.

Only theme, transparency and the stop shortcut are stored in panel preferences. Authorized content may be retained by other clients or services under their own settings. The local app cannot revoke content that has already been shared.
