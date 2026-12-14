# OpenSky Desktop implementation plan

**Release goal** · A cross-platform Rust desktop assistant that follows a user-selected window. Provide reviewed control for general application windows, verified note editing with Codex, Turkish voice and a second MCP client. The pilot must exercise the same workflow on Windows, macOS and Linux.

## General application workflow

Select a browser or another visible window. Capture only that window and offer a local point, a Codex request or one-frame MCP sharing. Present the proposed point, text or key. Require approval for every window input, recheck the selected target, then expire the frame. Verify click, double-click, scroll and Tab using state transitions on a synthetic browser page.

## Note workflow to demonstrate

Open a blank note and bind it in the glass panel. Use Guide to point out the editor. Switch to Act and ask for a heading and three lines. Change the language of the remaining lines after the heading. Stop or focus another application mid-task. Verify the destination, order and absence of duplicate content. Continue only after a fresh observation and explicit resume.

## Delivery sequence

1. **Foundation** · Rust workspace, native build jobs for each OS, Codex protocol check and reproducible dependency lock.
2. **Panel** · Floating draggable Tauri window, selection, Guide/Act, text, push-to-talk, local Stop, shortcut configuration, accessible labels, live light/dark theme, reduced motion and solid fallback.
3. **Desktop engine** · UI Automation on Windows, Accessibility on macOS, AT-SPI on Linux. Capture only the authorized target, preview before sharing and discard stale frames. Track bounds and scale in a click-through overlay. Keep password fields, destructive actions and privilege changes out of scope.
4. **Agents** · Connect a dedicated restricted Codex App Server session. Implement observe, highlight, invoke, type_text, scroll and verify through a local MCP bridge. Enforce session, generation, observation, element and operation identity at execution. Never blindly repeat an uncertain write.
5. **Voice** · Push to talk, provisional and final transcripts, separate microphone permission, local cancellation and connection loss handling. Measure speech latency separately from the model and application.
6. **Cross-platform pilot** · Second independent MCP client, packaging, smoke tests, high-DPI and focus-change trials. Publish evidence by platform in [STATUS.md](STATUS.md).

## Verification gates

| Trial | Pass condition |
| --- | --- |
| Appearance | 20 live theme changes preserve typed text, focus and task. Check solid fallback, contrast, keyboard use and screen reader labels. |
| Geometry | At 100%, 125%, 150% and 200% on two displays the callout stays on the selected element. |
| Stop | 100 cancellations, no new dispatch after the local stop gate. Measure input-to-gate p95 below 100 ms. |
| Focus and stale responses | Zero wrong-target writes in 50 focus, closure and delayed-response trials. |
| Task accuracy | At least 18 of 20 tasks across two permitted test applications, verified by final state. |
| Turkish voice | At least 18 of 20 short spoken commands recognized with correct intent and destination. Test corrections and cancellation separately. |
| Portability | An independent second MCP client observes, highlights and writes to a permitted editor. Report steering separately. |

Do not treat simulated events as host-level evidence. Record tool versions, timings, frame counts and provider-reported usage without document contents. Keep each unverified gate open. Official public behavior and any optional REA client investigation are separate evidence sources. No Skydive package is required for the implementation.
