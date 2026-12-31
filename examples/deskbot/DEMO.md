# A bookmark for your time

**Fairhand · fh_64342b396c80ae688322cbca853c6572** · [Setup](README.md) · [Test runner](../../crates/ulemi-server/tests/deskbot.cjs) · [Event log](demo/simulated.jsonl) · [Measurements](demo/results.json)

A reader asks for a 25-minute focus app, starts it on the phone and puts the phone down. At the desk they pause. When they come back, they find the same book in the same place and the timer at **24:57**.

## Browser rehearsal

These captures use the Ulemii release server on Windows with Playwright 1.59.1, isolated storage, a 390 × 844 touch viewport in Chinese, a 1366 × 860 desktop in English and a **simulated** body. The second app in the gallery checks that a different timer cannot take over this one.

| Ask in Chat | Pair from the new app | Start |
| --- | --- | --- |
| ![Chinese prompt to create a 25-minute reading timer](demo/00-prompt.png) | ![An empty code field on the timer](demo/01-pair.png) | ![A green ring as reading begins](demo/02-running.png) |

The first HTTP acknowledgement was deliberately dropped. The same operation reached the adapter again. It returned the current progress and the body played one cue. Both browsers showed the running timer within **281 ms** of the tap.

![The same reading session on desktop](demo/03-desktop.png)

| Pause at the desk | Open Apps in a fresh browser context | Reopen the timer |
| --- | --- | --- |
| ![Paused with an amber ring](demo/04-paused.png) | ![Two apps with independent pairing rights](demo/05-gallery.png) | ![Still paused at 24:57](demo/06-restored.png) |

Both screens showed the pause within **406 ms**. The adapter read **1,496,600 ms** from the simulated body, then returned the same value when the reader reopened the app. We also minimized the app with a disconnect confirmation visible and simulated the tab going into the background. Each return cleared the old confirmation and waited for a fresh device reading before showing the controls. The reader resumed from the computer.

| Link interrupted | Explicit disconnect | Rejoin with a fresh code |
| --- | --- | --- |
| ![Controls wait for a verified reading](demo/07-offline.png) | ![The app asks for a new code](demo/08-unpaired.png) | ![Round one is still running](demo/09-rejoined.png) |

Recovery took **402 ms** after the simulator came back online. Re-pairing kept round 1, with **1,495,051 ms** left. A pause from the previous grant was rejected. Re-pairing took **223 ms**. These timings cover each action through the first matching state on both browsers in one local run. USB discovery and physical display latency are separate measurements.

## What the tests cover

| Scenario | Result |
| --- | --- |
| Concurrent starts | Twelve identical writes produced one start, one cue and eleven receipt replays. Concurrent pause and end accepted one action. |
| Two apps | One pairing won. The other received no timer state. Repeated pairing and adapter restarts kept the previous app’s completed duration private. |
| Retry and disconnect | Tests lost replies at the HTTP and device boundaries, restarted the adapter, disconnected while offline, changed boots, replaced the board and expired the USB lease. |
| Native clock | The C++ host fixture runs the firmware Studio decoder and countdown. A simulated tap, fresh USB lease, re-pair and resume preserved the paused milliseconds. |
| Daily life | An opt-in test town received natural completions once, including a quick restart. A disconnect cleared the pending share. |

Run the [test commands](README.md#reproduce-the-tests) to reproduce this session. The trace records relative times, actions, status and a per-recording round number. The sample contains no login details, prompts, pairing codes, bindings, device identifiers or raw serial logs.

## Phone and physical board

**Pending field run.** This table identifies the builds prepared for the desk. Firmware checks and physical observations have separate records.

| Item | Version or evidence |
| --- | --- |
| Ulemii | Local web workspace and CLI v0.1.0 on [493320c](https://github.com/tongmd/ulemii/commit/493320c8ad2299dedcf75e4aa1c0a18f9bb124df) plus this PR |
| Head | ESP-Vocat ESP32-S3 N32R16, 360 × 360 round display, 32 MiB Flash, 16 MiB PSRAM, USB Serial/JTAG |
| Firmware | [DeskBot-Hardware #1](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/pull/1) · [6a8393f](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/commit/6a8393ff72dd3a45d5be55086786ff90241d98fc) · ESP-IDF v5.5.5 · [builds and rollback](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/blob/6a8393ff72dd3a45d5be55086786ff90241d98fc/docs/ulemii-focus.md) |
| Public build | Offline profile `build-gnqsgm8j` · ELF SHA-256 `3b7f1d8f203ded3162985080a3626d0ef03936e6d18761f708f513c802189ade` |
| Desk candidate | Diagnostic profile `build-tm1bgy1v` · ELF SHA-256 `e9ffbcefe432f2194e9065063866229695bff6fb2d4e1dfe6adb5a845561f512` · includes local character and audio work · rollback `build-q6srij6r` |
| Optional town | [DeskBot #1](https://github.com/404-NOT-FOUND-ERROR/DeskBot/pull/1) · [6e8262b](https://github.com/404-NOT-FOUND-ERROR/DeskBot/commit/6e8262b4c2aa2c0026e36c0b274d3fdbe49d5bd3) |

### Record a field run

1. Match flash readback and the running ELF to the candidate. Start the [USB launcher](README.md#phone-and-real-hardware) with a fresh trace. Use an empty workspace for public captures.
2. On a phone, create a reading timer in Chat and pair it. Keep the credentials and the code off camera. Start from the app while the head is idle. Check for a smile and the caption **一起专注 25 分钟**.
3. Pause on the round timer page or say **暂停番茄钟**. Let the phone show the pause. Close the tab, reopen the app from Apps in a fresh tab and compare the seconds.
4. Disconnect in the app, pair again with the new code, then resume the same round. Check for a single start cue. End the test round and check the home screen.
5. Record the phone OS/browser, board, firmware digest, physical response and three spoken turns on the same boot. Crop personal content and private network details from photos or recordings. Share the redacted trace and observations together.

```sh
python -B examples/deskbot/verify_trace.py --source simulated examples/deskbot/demo/simulated.jsonl
python -B examples/deskbot/verify_trace.py --source usb /path/to/trial-01.jsonl
```

The checker verifies the recorded source, one start through re-pairing, the cue receipt, a pause observed on readback and matching progress on reopen. A cue receipt means the firmware submitted the expression and caption. The person at the desk confirms what appeared on the display and how the voice sounded.
