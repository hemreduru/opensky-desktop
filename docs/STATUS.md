# OpenSky Desktop 0.1.0 verification

**Developer pilot · 15 December 2026** · [Source](../README.md) · [Test plan](PLAN.md) · [Setup](GUIDE.md)

## Desktop evidence

These checks use native programs in disposable desktop sessions. Each editor starts with a unique fixture. Each edit is read back, compared with the entire expected document and checked for duplicate dispatch. The browser test loads a local page in a throwaway Chrome profile on Windows and Linux, or an isolated WKWebView window on macOS. The page changes its title only on the expected sequence of trusted input events. No customer data or live website is involved.

| Platform | Native note test | General application control | Independent MCP client |
| --- | --- | --- | --- |
| [Windows x64](https://github.com/hemreduru/opensky-desktop/actions/runs/49417400313/job/152108651543) | Notepad, 10/10 edits | Chrome click, double-click, scroll and Tab verified | Notepad pass |
| [Ubuntu 24.04 x64](https://github.com/hemreduru/opensky-desktop/actions/runs/49417400313/job/152108651940) | Mousepad and Pluma, 10/10 each | Same four Chrome actions in X11 under Xvfb | Both editors pass |
| [macOS 14+ arm64](https://github.com/hemreduru/opensky-desktop/actions/runs/49417400313/job/152108651137) | TextEdit, 10/10 edits | WebKit fixture click, double-click, scroll and Tab verified | TextEdit pass |

The MCP test starts the actual stdio server from an independent JSON-RPC client. It confirms observation, delivery of the highlight request, append and read-back. The separate window test shares a synthetic image, rejects a stale frame, stages a suggestion and refuses a replay. It never approves input. Compatibility with other commercial agent UIs depends on their stdio and image support.

[Pilot packages](https://github.com/hemreduru/opensky-desktop/actions/runs/49417435165) were built from [2188497](https://github.com/hemreduru/opensky-desktop/commit/2188497269e5e890895738ae1d5928f35792e397). Each package passed the panel startup and Stop test. The [archive hashes](SHA256SUMS.txt) apply to the inner platform archives after extracting GitHub's artifact wrapper. The Mac app is ad hoc signed, without notarization. The Windows archive passed startup again after downloading and extracting it on Windows 11.

### Limits observed during testing

A [Windows Chrome test process](https://github.com/hemreduru/opensky-desktop/actions/runs/49413823842/job/152096117194) exited with an access violation after its first click. We changed the WinRT worker lifetime, added mapped-buffer checks, and added eight repeated frame acquisitions to the test. The [repeated capture run](https://github.com/hemreduru/opensky-desktop/actions/runs/49417400313/job/152108651543) passed all eight captures followed by four verified Chrome actions. The original fault was intermittent. A passing run cannot rule out recurrence.

The [macOS Chrome harness](https://github.com/hemreduru/opensky-desktop/actions/runs/49413473767/job/152094775263) could not find the expected test window. The Mac browser fixture now uses the same local HTML in a standalone WebKit view. A passing WebKit trial does not certify Chrome or Safari.

## Local Windows tests

The following development measurements use Rust 1.100.1, the Turkish panel and synthetic inputs. They are individual observations on one machine. Re-run the tests below for your hardware.

| Check | Result | Interpretation |
| --- | --- | --- |
| Theme | 20 system light/dark transitions retained focus, typed Turkish text and the selected job | Browser rendering with mocked IPC. Manual theme overrides, forced colors, reduced motion, reduced transparency, 348 px layout and control labels are also exercised. |
| Stop | 100 in-flight synthetic operations, zero post-revocation dispatches | A separate 100-call Tauri test with an inert session measured local p95 of 1 ms to revoke and 1.6 ms for the full roundtrip. This excludes physical keyboard latency, model cancellation and work already handed to the OS. |
| Target changes | 50 simulated focus, closure, replacement, position and content changes, zero wrong-target dispatches | A second test in the panel delivered 50 delayed responses after Stop or focus loss. None restored the approval control. Native tests also reject stale window titles. |
| Geometry | Scales 100%, 125%, 150% and 200%, including a display left of the origin | Rust coordinate math and the rendered overlay size in a browser at each scale. Physical dual-monitor alignment remains unverified. |
| Speech | 18/20 exact Turkish transcripts after punctuation and case normalization | Windows SAPI Tolga, 20 synthetic utterances, about 45.4 seconds of audio. No real microphone recording. |
| Speech interpretation | 20/20 expected intent and target pairs on one batched Codex classification of those same transcripts | Classification only. A transcript must still be reviewed. No spoken command was dispatched. |

The local whisper.cpp b5907 run with large-v3-turbo Q5 took 16.84 seconds per phrase on average, including process startup and model loading. The smaller Q5 model matched only 11/20. The larger model misheard the commands for pointing at the upper button and undoing the last change. See [utterances](../scripts/turkish.txt), [actual transcripts](../scripts/turkish-transcripts.txt) and [timing per phrase](turkish-speech.csv). Live cloud transcription and real microphone handling still need an end-to-end test.

During an earlier run on a [hidden macOS panel](https://github.com/hemreduru/opensky-desktop/actions/runs/49412927480/job/152093022742) the Stop roundtrip p95 reached 144 ms. That run failed the 100 ms threshold. The updated CI test runs the panel in the foreground with an inert session, reports time to revocation separately, and checks both timings against the same 100 ms limit. The [Mac package run](https://github.com/hemreduru/opensky-desktop/actions/runs/49417435165/job/152108609368) measured 1 ms to revoke and 2 ms for the roundtrip. The [Linux package run](https://github.com/hemreduru/opensky-desktop/actions/runs/49417435165/job/152108609688) measured 1 ms for both.

## Live Codex pilot

The CLI was 0.177.4. The restricted ephemeral app-server profile used a synthetic note, a project icon, and the published test phrases. Timing includes local child startup. Usage is the provider's thread total. It does not imply a currency amount.

| Test | Elapsed | Frames sent | Input / output tokens |
| --- | ---: | ---: | ---: |
| Append the word Merhaba | 4.55 s | 0 | 5,301 / 47 |
| Point to the icon's blue circle | 5.86 s | 1 | 5,535 / 115 |
| Change the remaining lines to English | 7.34 s | 0 | 10,690 / 156 |
| Classify the 20 synthetic transcripts together | 7.92 s | 0 | 5,625 / 262 |

The visual proposal landed at normalized (707, 664) without a click. An early steering trial retained the original language despite a correction. The adapter now requires the current request tag and can request a replacement in the same thread. Asking explicitly in Turkish to change the remaining text from Turkish to English passed twice. An ambiguous correction can still return the wrong meaning. Review each proposal.

## Reproduce

~~~sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
~~~

- Run scripts/panel-test.cjs with Node and Playwright installed. Set CHROME_PATH for a local Chrome executable. OPENSKY_PREVIEWS optionally chooses the preview output folder.
- Run the built desktop executable with --smoke-test to exercise startup and 100 panel Stop calls. No application input or audio capture is requested.
- See [the workflow](../.github/workflows/desktop.yml) for isolated editor and browser fixtures. Do not run these input tests in a working desktop session.
- The optional live tests use a signed-in Codex CLI and account usage. Run **cargo test --workspace --locked --test live_codex -- --ignored --nocapture --test-threads=1**. Set OPENSKY_METRICS=1 for counts.
- On a Windows host with the Tolga voice, set OPENSKY_TEST_AUDIO to an empty folder and supply the two local Whisper paths in [Setup](GUIDE.md). Run scripts/speech-trials.ps1 from the repository root.

## Remaining checks

A full interactive accessibility review with screen readers, user microphone trials, physical mixed-DPI displays and ongoing use across a wider range of apps remain open. There is no general compatibility claim for Wayland, protected content or elevated apps. The developer packages lack commercial code signing and Apple notarization.
