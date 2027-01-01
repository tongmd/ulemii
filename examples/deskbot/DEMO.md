# A bookmark for your time

**Fairhand · fh_64342b396c80ae688322cbca853c6572** · [Setup](README.md) · [Test runner](../../crates/ulemi-server/tests/deskbot.cjs) · [Event log](demo/simulated.jsonl) · [Measurements](demo/results.json)

A reader asks for a 25-minute focus app, starts it and puts the screen away. A knock at the door interrupts the chapter. When they return, the timer should remember their place as well as a bookmark does.

## A real clock on the desk

Two Chromium windows on Windows shared one ESP-Vocat connected over USB. The 390 × 844 touch viewport created the app from **帮我做一个 25 分钟的阅读专注钟** and started it. The desktop window paused it. A fresh browser context reopened the saved app. After disconnecting and pairing again, both windows still showed **24:55**. The device reported **1,494,805 ms** at all three stops.

| Start | Pause from desktop | Reopen | Pair again |
| --- | --- | --- | --- |
| ![Running at 25 minutes](demo/usb/02-started.png) | ![Paused at 24:55](demo/usb/04-paused.png) | ![New browser, same time](demo/usb/06-reopened.png) | ![New grant, same time](demo/usb/08-reconnected.png) |

The browser discarded the first HTTP start response in all three runs. The adapter replayed the receipt. In the last two runs a test shim at the host serial boundary also dropped one frame. The board ran its normal diagnostic firmware throughout.

| Trace | Start | Pause | Re-pair | Paused, reopened and paired again | Board starts |
| --- | ---: | ---: | ---: | ---: | ---: |
| [HTTP response lost](demo/usb/events.jsonl) | [245 ms](demo/usb/result.json) | 479 ms | 11,096 ms | 1,494,805 ms | [1](demo/usb/summary.json) |
| [Also drop the first USB write](demo/usb/outbound/events.jsonl) | [1,813 ms](demo/usb/outbound/result.json) | 552 ms | 9,115 ms | 1,494,715 ms | [1](demo/usb/outbound/summary.json) |
| [Also consume the first USB reply](demo/usb/reply/events.jsonl) | [1,507 ms](demo/usb/reply/result.json) | 428 ms | 10,105 ms | 1,493,565 ms | [1](demo/usb/reply/summary.json) |

Times run from the browser action to agreement between both windows, including USB discovery on re-pairing. Each row represents one run. The [second app](demo/usb/other-app.png) saw an occupied device. A request from the old grant returned `revoked`. The new grant resumed and ended the test round. A final USB read confirmed the same board and boot, exactly one additional round, and a ready clock.

The [wire tests](test_transport.py) reproduce both losses against the firmware's C++ decoder and clock. The adapter reads before retrying. A missing write needed a second attempt using the same tag. A missing reply needed only a read. Each case put one start on the wire.

The firmware returned `presented` for the expression and caption. The next hands-on checks are a real phone, a pause from the body, the visible cue and three spoken turns.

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
| Mobile web environment | A second Chromium run uses a plain HTTP test origin for the touch viewport and localhost for desktop. It checks that the browser reports a non-secure context on the phone side, then repeats the full handoff with the simulator. |
| Daily life | An opt-in test town received natural completions once, including a quick restart. A disconnect cleared the pending share. |

Run the [test commands](README.md#reproduce-the-tests) to reproduce this session. The trace records relative times, actions, status and a per-recording round number. The sample contains no login details, prompts, pairing codes, bindings, device identifiers or raw serial logs.

## Versions and installation

The installed diagnostic build passed application readback, NVS comparison and boot identity checks. Five display checks passed. In the longer run, the reminder had already stopped before the scripted tap. The first 14 steps passed, then the three-step reminder sequence passed separately on the same boot.

| Item | Version or evidence |
| --- | --- |
| Ulemii | Local web workspace and CLI v0.1.0 at [0973ac7](https://github.com/tongmd/ulemii/commit/0973ac75e1c055c9165d18a5981ad06069940449) with the Python adapter in this PR · Windows executable SHA-256 `390fb0f8a01c2e7247eaa8af859397165b86bcf20598d35dd734e332b918ef67` |
| Head | ESP-Vocat ESP32-S3 N32R16, 360 × 360 round display, 32 MiB Flash, 16 MiB PSRAM, USB Serial/JTAG |
| Firmware | [DeskBot-Hardware #1](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/pull/1) · ESP-IDF v5.5.5 · [builds, USB results and rollback](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/blob/fa6f7ed34a34fa8dca1354bb29b865e32a8255ce/docs/ulemii-focus.md) |
| Public build | [1db5666](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/commit/1db5666ff2e148d5e70f7cf0b84620a252fec824) · Offline profile `build-5lx12qp2` · ELF SHA-256 `fba4f3c382f79984e19c37328a916f33929a7c65e33c59aaaa52a4e39ab69f1a` |
| Installed on the desk | Diagnostic profile `build-tm1bgy1v` · ELF SHA-256 `e9ffbcefe432f2194e9065063866229695bff6fb2d4e1dfe6adb5a845561f512` · [focus implementation](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/commit/6a8393ff72dd3a45d5be55086786ff90241d98fc) plus local character and audio work · rollback `build-q6srij6r` |
| Optional town | [DeskBot #1](https://github.com/404-NOT-FOUND-ERROR/DeskBot/pull/1) · [6e8262b](https://github.com/404-NOT-FOUND-ERROR/DeskBot/commit/6e8262b4c2aa2c0026e36c0b274d3fdbe49d5bd3) |

### Record a phone run

1. Match flash readback and the running ELF to the candidate. Start the [USB launcher](README.md#phone-and-real-hardware) with a fresh trace. Use an empty workspace for public captures.
2. On a phone, create a reading timer in Chat and pair it. Keep the credentials and the code off camera. Start from the app while the head is idle. Check for a smile and the caption **一起专注 25 分钟**.
3. Pause on the round timer page or say **暂停番茄钟**. Let the phone show the pause. Close the tab, reopen the app from Apps in a fresh tab and compare the seconds.
4. Disconnect in the app, pair again with the new code, then resume the same round. Check for a single start cue. End the test round and check the home screen.
5. Record the phone OS/browser, board, firmware digest, physical response and three spoken turns on the same boot. Crop personal content and private network details from photos or recordings. Share the redacted trace and observations together.

```sh
python -B examples/deskbot/verify_trace.py --source simulated examples/deskbot/demo/simulated.jsonl
python -B examples/deskbot/verify_trace.py --source usb --pause-at app examples/deskbot/demo/usb/events.jsonl
python -B examples/deskbot/verify_trace.py --source usb /path/to/trial-01.jsonl
```

The checker verifies the recorded source, one start through re-pairing, the cue receipt and matching progress on reopen. By default it expects the pause to first appear in a device read with no preceding app pause. Use `--pause-at app` for the three USB runs above. The person at the desk confirms the physical action, display and sound.
