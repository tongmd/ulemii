# A reading timer that comes with you

Ask Ulemii to make a focus timer on your phone. Start it, then put the phone away. The face on your desk smiles and shows a short caption. When the doorbell rings, pause at the round screen. Reopen the app and pick up at the same second.

[在桌边试一次](#在桌边试一次) · [Demo and evidence](DEMO.md) · [Firmware PR](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/pull/1) · [Optional Huishui link](https://github.com/404-NOT-FOUND-ERROR/DeskBot/pull/1)

<p align="center">
<img src="demo/02-running.png" width="29%" alt="Chinese mobile workspace counting down a reading session with the simulated body">
<img src="demo/04-paused.png" width="29%" alt="The simulated desk device paused the same round">
<img src="demo/06-restored.png" width="29%" alt="The reopened mobile workspace shows the same remaining time">
</p>

*Mobile web rehearsal with a simulated body. [Three real USB runs](DEMO.md#a-real-clock-on-the-desk) show what happens when a start request or its reply goes missing.*

## Try it on one computer

Use stable Rust, Python 3.11+ and a current browser. From this Ulemii checkout, build the regular CLI and launch an isolated workspace. The launcher creates its own adapter key, SQLite file and adjacent redb workspace. Keep these files outside your checkout.

```sh
cargo build --locked --release --bin ulemi
mkdir -p "$HOME/.local/share/ulemii-focus"
python -B examples/deskbot/bridge.py --simulate --ulemi target/release/ulemi \
  --db "$HOME/.local/share/ulemii-focus/simulation.sqlite"
```

On Windows use PowerShell and the executable with its extension.

```powershell
cargo build --locked --release --bin ulemi
$dir = Join-Path $env:LOCALAPPDATA "UlemiiFocus"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
python -B examples/deskbot/bridge.py --simulate --ulemi target/release/ulemi.exe --db "$dir/simulation.sqlite"
```

1. Visit [the local workspace](http://127.0.0.1:19620/). In **Chat**, type **Create a 25-minute reading focus timer app**. Explicit focus and Pomodoro requests use an English or Chinese template with a duration of 1–60 minutes, default 25. Reading, study, writing and thesis prompts give the app a topic. This path works without model credentials.
2. Enter the six digits displayed by the local adapter. Click **Start**. Type `pause` in the launcher's terminal to simulate a tap. Ask **How much time is left?** in the app, close the tab, then open **Apps** and select the same timer.
3. Try `offline`, `online`, `resume`, `finish`, `start`, `cancel` and `reboot`. **Disconnect** revokes the app's grant, leaves the physical timer alone and issues a new code. The terminal also accepts `disconnect`, `code` and `quit`.

## Phone and real hardware

Use the mobile **browser** and desktop browser with the same local Ulemii server. The adapter runs on the USB host. This integration targets the single-owner CLI. The hosted service and standalone native mobile databases stay separate.

1. Prepare the [DeskBot-Hardware change](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/tree/fa6f7ed34a34fa8dca1354bb29b865e32a8255ce). Use an ESP-Vocat ESP32-S3 N32R16, 360 × 360 round display, 32 MiB Flash and 16 MiB PSRAM. Build and install your device's **diagnostic** profile following the [firmware guide](https://github.com/404-NOT-FOUND-ERROR/DeskBot-Hardware/blob/fa6f7ed34a34fa8dca1354bb29b865e32a8255ce/docs/ulemii-focus.md). Keep its full application ELF SHA-256 from the verified build report. The offline CI image uses a loopback profile.
2. Connect the head by USB. Close the serial monitor and return to the home face. Use `python -m pip install pyserial==3.5` in your local Python environment. Connect the phone and PC to a trusted private Wi-Fi network that lets clients reach one another. The face uses its usual Wi-Fi for Xiaozhi voice. Tap control works locally.
3. In the commands below substitute your actual **PC Wi-Fi IPv4 address**, **port** and **64-character lowercase ELF digest**. Choose a fresh trace filename for each run. The trace is optional.

```powershell
$hostIp = "192.168.1.23"
$elf = (Get-Content -Raw "PATH_TO_BUILD_REPORT.json" | ConvertFrom-Json).app_elf_sha256
python -B examples/deskbot/bridge.py --ulemi target/release/ulemi.exe --host $hostIp `
  --port COM4 --firmware $elf --db "$dir/desk.sqlite" --trace "$dir/trial-01.jsonl"
```

```sh
python -B examples/deskbot/bridge.py --ulemi target/release/ulemi --host "$PC_WIFI_IP" \
  --port /dev/ttyACM0 --firmware "$APP_ELF_SHA256" \
  --db "$HOME/.local/share/ulemii-focus/desk.sqlite" \
  --trace "$HOME/.local/share/ulemii-focus/trial-01.jsonl"
```

4. Open the printed URL on the phone. Enter username `ulemii` and the temporary password shown locally. This is a private-network HTTP demo with Basic authentication. Use a trusted network, keep the console out of recordings and stop the session with `quit` when finished. The adapter always listens on loopback. Only the workspace listens at the selected address.
5. Create the timer in Chat and pair. A USB identity beacon can take about ten seconds. Start from the app, observe the smile and caption, then pause on the round timer page or say **暂停番茄钟**. Close and reopen the same app. Compare the paused value. Disconnect, pair again with the new code, and resume. The desk timer also accepts a voice start such as **帮我设一个两分钟的番茄钟**.
6. Keep using the same two database files and board on subsequent launches. Use a fresh database path for a different board or for the simulator. If an app was removed while the adapter was stopped, type `disconnect` in the adapter terminal. A lost cable preserves the running board's timer. A power cycle starts a new boot with an idle timer.

### USB from one computer

Use `--host 127.0.0.1` with the real port, ELF digest and an isolated database. Open the local workspace in two windows. Start in one, pause in the other and reopen the app from the gallery. Pairing again waits for a fresh identity beacon. On our ESP-Vocat this took 9–11 seconds. Leave the window open while it connects.

## How it works

```mermaid
flowchart LR
  Phone[Phone] <--> U[Ulemii workspace]
  PC[Desktop] <--> U
  U <-->|Owner-scoped requests| B[Loopback adapter]
  B <-->|Studio USB| D[Native timer]
  Tap[Round screen] --> D
  Voice[Xiaozhi] --> D
  D --> C[Expression and caption]
  B <-->|Optional| T[Huishui]
```

- [Rust](../../crates/ulemi-server/src/api/deskbot.rs) creates a versioned AppSpec via the ordinary app job and gallery. It matches the complete spec before mounting [workspace controls](../../web/deskbot.js). A generated iframe gets neither the hardware API nor a pairing key. Editing the template into a different app releases its grant when the adapter is running.
- `POST /api/apps/{id}/deskbot` checks the current app version. `open` and `read` return a snapshot. `pair` requires an operation ID and code, `disconnect` an operation ID and binding. `start`, `pause`, `resume` and `cancel` require both plus a fresh state stamp. The server derives the owner and duration. Only the host calls the adapter, using a fixed loopback URL with redirects and proxies disabled.
- [The adapter](bridge.py) grants one app at a time, remembers a pinned device digest, rotates codes after five minutes or five failed attempts, and stores the latest 512 operation receipts. Reads expose opaque bindings and state stamps only to the paired app. An active round stays with its owner across disconnect. Finish or cancel it before switching apps.
- [The USB client](body.py) checks the board, approved ELF, boot, nonce, session and sequence. The board checks round and revision under the display lock. After a complete write times out, the adapter reads on the same lease. A matching tag confirms execution. If the clock still has the original round, revision and phase, the adapter retries the same command once. A newer local action takes precedence.
- Only the native clock advances the round. The app interpolates the display between snapshots. Polling runs every 420 ms while visible. The adapter caches snapshots for 300 ms and waits at least 280 ms after a USB reply before sending another request. Returning from a hidden tab or the gallery clears old confirmations and reads the device again.
- [Huishui](town.py) is opt-in. Start the [town service](https://github.com/404-NOT-FOUND-ERROR/DeskBot/blob/6e8262b4c2aa2c0026e36c0b274d3fdbe49d5bd3/contracts/huishui-local.v1.md) with a separate random 32-byte `ULEMI_TOWN_KEY` in lowercase hex, enable the town's tool-sharing preference, and supply the same variable and `--town 43723` to the real adapter. The background worker reads the name, place and activity. It sends a round digest and minutes after observing natural completion. Disconnect clears pending deliveries. Up to eight undelivered completions are held in memory. Simulation always uses isolated test data.

For separate processes, set the same random 32-byte lowercase hex `ULEMI_DESKBOT_KEY` and optional `ULEMI_DESKBOT_PORT` (default 19621) on both. Launch the bridge without `--ulemi`, then start `ulemi serve` in the same account. Set `ULEMI_TOKEN` for a non-loopback workspace. The one-command launcher manages these credentials for you.

## Reproduce the tests

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release --bin ulemi
export ULEMI_BIN="$PWD/target/release/ulemi"
python -B -m unittest discover -s examples/deskbot -v
python -B examples/deskbot/verify_trace.py --source simulated examples/deskbot/demo/simulated.jsonl
python -B examples/deskbot/verify_trace.py --source usb --pause-at app examples/deskbot/demo/usb/events.jsonl
npm install --prefix "$HOME/.ulemi/browser" playwright@1.59.1
export NODE_PATH="$HOME/.ulemi/browser/node_modules"
node "$NODE_PATH/playwright/cli.js" install chromium --only-shell
DESKBOT_EVIDENCE="$HOME/.local/share/ulemii-focus/replay" node crates/ulemi-server/tests/deskbot.cjs
node crates/ulemi-server/tests/deskbot.cjs --phone-http
```

The second run opens the touch viewport on a plain HTTP test origin. Playwright routes it to the same loopback server. This checks that app creation, pairing and recovery work with the browser APIs available over a private Wi-Fi connection. The desktop window stays on localhost. A phone on an actual network is the final field check.

Optional cross-repository tests use the two linked checkouts, a C++17 compiler and Node 24. With the repositories side by side, run these from Ulemii.

```sh
hw=../DeskBot-Hardware
c++ -std=c++17 -I"$hw/firmware/body/main/boards/esp_vocat" "$hw/tests/ulemii_transport.cc" -o /tmp/ulemii-peer
DESKBOT_TEST_PEER=/tmp/ulemii-peer HUISHUI_DIR=../DeskBot/apps/huishui \
  python -B -m unittest discover -s examples/deskbot -v
```

## 在桌边试一次

先按上面的 PowerShell 示例启动独立工作区。在手机浏览器打开电脑窗口中的地址，登录后发一句「帮我做一个 25 分钟的阅读专注钟」。输入六位配对码，等桌宠回到主页，点「开始」。

圆屏会用表情和一行字回应。在番茄钟页按「暂停」，或说「暂停番茄钟」。关掉手机页面，再从「应用」打开刚才那一份。可以问「还剩多久」，也可以在电脑继续。临时拔线后，计时留在桌上。主动断开后，用新配对码接回这轮。

[复测与演示](DEMO.md)里分别列出电脑模拟、固件构建和真实设备的验证结果。
