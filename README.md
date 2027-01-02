<div align="center">
  <img src="assets/bear.png" width="86" alt="Ulemii bear wearing a green scarf" />
  <h1>Ulemii</h1>
  <p><b>An agent who stands by you.</b></p>
  <p>Ulemii answers to you alone. Available on web, iOS and Android.</p>
  <a href="https://app.ulemii.com/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/open-dark.svg">
      <img alt="Open Ulemii" src="assets/readme/open-light.svg" height="44">
    </picture>
  </a>
  <br />
  <br />
  <a href="https://github.com/tongmd/ulemii/actions/workflows/ci.yml"><img src="https://github.com/tongmd/ulemii/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
  <a href="https://github.com/tongmd/ulemii/actions/workflows/mobile.yml"><img src="https://github.com/tongmd/ulemii/actions/workflows/mobile.yml/badge.svg" alt="Mobile Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue.svg" alt="License" /></a>
  <br />
  <p>
    <a href="https://ulemii.com/">Website</a> •
    <a href="https://app.ulemii.com/ulemii.apk">Android APK</a> •
    <a href="https://docs.google.com/forms/d/e/1FAIpQLSckrULbwm5t1j0UiV7KwVIUwq2-qsMnI4pkikL7Ii1J6K55QA/viewform">Request access</a>
  </p>
  <p>
    <a href="#quick-start">Quick start</a> •
    <a href="#installation">Installation</a> •
    English · <a href="#简体中文">简体中文</a>
  </p>
</div>

<p align="center">
  <img src="assets/readme/chat.png" width="38%" alt="Ulemii remembers a checked bag, then recommends a different fare for a carry-on trip.">
  <img src="assets/readme/fare.gif" width="38%" alt="A Ulemii app recalculates the total for each fare when you toggle the bag or edit prices.">
</p>
<p align="center"><em>Ask once in chat. Turn the same decision into an app you can use again.</em></p>

## Why Ulemii?

A booking agent offers the lowest fare. A shop offers a discount. Another assistant offers to send a reply. **Who checks whether the offer is good for you?**

[**Your context**](https://ulemii.com/#principles) · You usually check a bag on the way home. The &#36;189 fare costs &#36;244 after the &#36;55 bag fee. Standard includes the bag for &#36;209, saving you **&#36;35**. Traveling with a free carry-on this time? Basic saves **&#36;20**. Your usual preference stays intact.

[**Your money**](https://ulemii.com/#examples) · A shop offers 20% off a &#36;200 pair of earbuds. You show Ulemii an earlier support email promising a free replacement if the left earbud fails again. It helps you claim that replacement before you spend **&#36;160**.

[**Your call**](https://ulemii.com/#review) · You asked for a quote on a lower internet bill. Another assistant drafted an acceptance of a **24-month contract**. Ulemii flags the added commitment and suggests a reply you can review.

> Please quote the total monthly cost, including fees, and tell me how long the rate lasts. Please leave my plan unchanged.

The [system prompt](crates/ulemii-server/src/api/prompts.rs) puts your interests first across chat, app generation and app actions. It asks Ulemii to challenge a recommendation when the evidence calls for it, respect your decision and distinguish a proposal from a completed action.

## Features

| | What you can do |
| --- | --- |
| [Chat](crates/ulemii-server/src/api/desk.rs) | Ask a question, check another agent’s work or get live interactive components in the conversation—sliders, draft switchers, charts, comparison tables, timelines, route maps, timers and checklists. |
| [Memory](crates/ulemii-server/src/api/memory.rs) | Model what matters to you across mail follow-ups, business margins and terms, schedules and everyday savings. Review any preference, correct it, forget it or pause learning. |
| [Mini apps](web/library/) | Open a packing list, plan a trip or track new papers. Pin a favorite to your home screen. |
| [Custom apps](crates/ulemii-server/src/api/versions.rs) | Describe a tool, try it and ask for changes. Ulemii quietly polishes frequently used tools around your habits in the background and lets you restore an earlier version while keeping your records. |
| [Connections](crates/ulemii-server/src/api/connections.rs) | Connect Drive, Calendar, GitHub or signed-in phone apps via [multiDrive](crates/ulemii-server/src/api/multidrive.rs). Chat and apps share the connections you authorize. |
| [Permissions](crates/ulemii-server/src/api/grants.rs) | Review proposed changes, remember a permission within its scope and revoke it later. |
| [Tasks](crates/ulemii-server/src/api/schedules.rs) | Set a schedule for Paper watch. It sends your keywords to Crossref and tracks results it has seen. |
| [Mobile](apps/mobile/) | Dictate a request, unlock a saved session with biometrics or review a message draft on your phone. |

## Supported models

Ulemii runs a Rust server with an embedded web interface. The built-in packing list works without a model. For chat and app generation, use a model that supports tool calls and structured JSON output.

| [Model configuration](crates/ulemii-server/src/api/agent.rs) | API used |
| --- | --- |
| [On-device Gemma 4](crates/ulemii-server/src/api/edge.rs) | Bundled `Gemma 4 E2B` multimodal runtime (`LiteRT-LM` in Android APK + quantized Gemma GGUF on desktop) powering direct 16 kHz audio input, multi-scenario proactive anticipation across mail follow-ups, business operations, schedules and money-saving comparisons, automatic app-operation preference recall, interactive companion bear dynamics, real-time keystroke prediction, millisecond everyday high-EQ replies and proactive refusal reframing |
| [ChatGPT account](crates/ulemii-server/src/api/chatgpt.rs) | Direct OpenAI OAuth sign-in powering chat, Ultra-Fast Tier instant app generation, schedules and parallel phone virtual screens |
| [Antigravity account](crates/ulemii-server/src/api/agy.rs) | Direct Google Antigravity OAuth sign-in (Gemini and Claude models) powering chat, Ultra-Fast Tier instant app generation, schedules and multimodal phone virtual screens |
| Server default | Responses for tool calls and Chat Completions for app generation |
| [Custom provider](crates/ulemii-server/src/api/provider.rs) | An OpenAI-compatible HTTPS endpoint using either Responses or Chat Completions |

The model provider receives your request and relevant context, which can include app content and connected tool results. Keep API keys on the server.

## Installation

**macOS 13 or later** · Install Node.js 20+ and run these commands on Apple Silicon or Intel.

```sh
npm install -g ulemii
ulemii
```

The local workspace opens at [127.0.0.1:19620](http://127.0.0.1:19620/). Data stays in `~/.local/share/ulemii/workspace.redb`. Use `ulemii serve` for terminal-only startup, Ctrl+C to stop, or `ulemii cloud` for hosted GitHub sign-in. The universal executable is ad-hoc signed. Installation needs no Rust toolchain.


**Hosted** · [Sign in](https://app.ulemii.com/) with an existing account or [apply for the trial](https://docs.google.com/forms/d/e/1FAIpQLSckrULbwm5t1j0UiV7KwVIUwq2-qsMnI4pkikL7Ii1J6K55QA/viewform). New registrations are restricted. The [Android APK](https://app.ulemii.com/ulemii.apk) supports both the hosted workspace and standalone on-device execution (embedding Ulemii and `multiDrive` inside the APK, pairing via Android Wireless Debugging without a computer, and signing in directly with either a ChatGPT or Antigravity account). The [iOS project](apps/mobile/ios/) uses the hosted workspace.

**Local** · With Git and stable Rust installed, start the server from a terminal.

```sh
git clone https://github.com/tongmd/ulemii.git
cd ulemii
mkdir -p "$HOME/.local/share/ulemii"
cargo run --locked --release --bin ulemii -- serve \
  --db "$HOME/.local/share/ulemii/workspace.redb"
```

## Quick start

### Try a built-in app

Open [127.0.0.1:19620](http://127.0.0.1:19620/) and choose **+ → Mini apps → Trip Packing**. Check **Passport** and tap **Save unpacked items**. Ulemii saves a note containing **Charger** and **Travel journal**. This runs locally without a key or account.

<p align="center">
  <img src="assets/readme/library.png" width="35%" alt="Mini apps in the Ulemii library, including Trip Packing and Paper watch.">
  <img src="assets/readme/remaining.png" width="35%" alt="Trip Packing with Passport checked and a note listing the two items left to pack.">
</p>

### Connect a model

Open **Connections → ChatGPT account** or **Connections → Antigravity account** in the workspace to sign in directly over OAuth—either account powers chat, custom mini app creation, scheduled tasks and `multiDrive` parallel phone virtual screens without an API key, and you can switch between them at any time.

Alternatively, stop the server and set environment variables for an OpenAI-compatible API key:

```sh
export OPENAI_API_KEY='your-api-key'
export OPENAI_BASE_URL='https://api.openai.com/v1'
export ULEMII_MODEL='your-model-id'
```

Generated HTML apps use browser checks. With Node.js and npm installed, set up Playwright and restart the server from the repository root.

```sh
npm install --prefix "$HOME/.ulemii/browser" playwright@1.59.1
export NODE_PATH="$HOME/.ulemii/browser/node_modules"
"$NODE_PATH/.bin/playwright" install chromium --only-shell
./target/release/ulemii serve --db "$HOME/.local/share/ulemii/workspace.redb"
```

### Build your own app

Choose **+ → Create app**. To try the comparison shown above, ask Ulemii to build a fare calculator.

> Make a phone-sized fare calculator for SFO to JFK. Basic is &#36;189 plus &#36;55 for a checked bag. Standard is &#36;209 with the bag included. Let me edit all three prices and toggle “Check a bag”. Show both totals and how much I save.

Open the app, toggle the bag, then ask for a change in the same app.

> Add a seat selection fee for each fare. Keep my bag toggle.

## 简体中文

**Ulemii 是你的个人智能体，只忠于你的利益。** 它会记住你在意的事，帮你检查别人的建议，把决定权留给你。

- [机票](https://ulemii.com/#principles) · 你回家通常要托运行李。189 美元的基础票加上托运费要 244 美元，买 209 美元的标准票能省 35 美元。这次只带免费随身行李，换回基础票又能省 20 美元。
- [耳机](https://ulemii.com/#examples) · 左耳机又坏了。比起花 160 美元买打折新品，先拿客服的承诺申请免费换新。
- [宽带](https://ulemii.com/#review) · 你只想询价，另一个助手却在草稿里接受了两年合约。Ulemii 会指出多出来的承诺，帮你把草稿改成只询价。

平时直接问，对话里就能即时生成可交互的滑块测算器、邮件草稿切换台、对比图表、路线地图、日程时间轴与核对清单；反复要用的功能还可以让它做成小应用，Ulemii 也会在后台贴着你的使用习惯静默把小工具打磨得更顺手，并且完整保留你的每一条记录。比如让它做个报价或机票比价器，拖动滑块或勾选托运就实时重算总价，下次打开同一个应用告诉它「把选座费也加进去」，就能接着改。

它不仅帮你省钱比价，还会围绕邮件跟进、生意经营（报价毛利底线、账期与货源核对）、日程衔接与日常消费为你建模，主动替你惦记关键细节。

[登录工作台](https://app.ulemii.com/)目前仅限已有账号和获准注册的用户。安卓用户安装 [Android APK](apps/mobile/android/) 后无需额外下载模型权重，即可直接点选「本机直接运行（连 GPT / AGY）」，在手机本机离线运行 APK 内置的 `Gemma 4 E2B` 端侧多模态大模型、Ulemii 与 `multiDrive` 虚拟屏引擎：原生支持 16 kHz 语音与音频文件直通输入（直接理解原声内容与语气）、打字实时预测输入并预热回答、毫秒级高情商回应日常对话、遇到生硬拒绝自动转化为高情商可行方案，所有即时生成应用默认走 Ultra-Fast Tier 极速通道；任选登录 ChatGPT 或 Antigravity（AGY）账号即可免电脑驱动全部功能，两个账号也可随时一键切换。也可以按[本地安装](#installation)的命令启动，打开[工作台](http://127.0.0.1:19620/)，点 **＋ → 应用中心 → 出行清单**。勾选 **护照**，点 **保存未装箱物品**，就能得到一条列有充电器和旅行手账的笔记。此操作无需模型密钥。对话和生成应用可在工作台「连接」中直接授权 ChatGPT 或 Antigravity 账号，或[配置模型密钥](#connect-a-model)。

## Development

<details>
<summary><strong>How an app works</strong></summary>

A question can end with an answer, a table or an interactive checklist in chat. When you ask for a reusable app, the server creates a versioned definition. An app can use a component tree with named actions or sandboxed HTML, CSS and JavaScript. For example, Trip Packing runs a fixed action, while **Research Card Workbench** can ask a model to extract findings from a paper.

The server checks generated interactions in an isolated browser and can ask the model to repair a failed check. Validation uses simulated tool results. Set `ULEMII_BROWSER_CHECKS=required` to require browser validation for every new, revised or restored app.

**Manage** lets you inspect versions and restore an earlier definition. Your notes and records keep their current values. Review schedules after a revision because they refer to an approved version.

| Area | Source |
| --- | --- |
| App definitions, validation and built-in examples | [ulemii-core](crates/ulemii-core/src/lib.rs) |
| HTTP routes, generation and version history | [Server](crates/ulemii-server/src/api.rs), [version checks](crates/ulemii-server/src/api/versions.rs) |
| Storage and tools | [ulemii-store](crates/ulemii-store/src/lib.rs), [ulemii-tools](crates/ulemii-tools/src/lib.rs) |
| Web workspace, app bridge and templates | [Web UI](web/), [runtime](web/runtime.js), [mini apps](web/library/) |
| Memory, permissions and scheduled actions | [Memory](crates/ulemii-server/src/api/memory.rs), [grants](crates/ulemii-server/src/api/grants.rs), [schedules](crates/ulemii-server/src/api/schedules.rs) |

</details>

<details>
<summary><strong>Try the HTTP API</strong></summary>

With the local server running, open the built-in packing list from a second terminal.

```sh
base=http://127.0.0.1:19620
curl -fsS "$base/health"
curl -fsS -H 'Content-Type: application/json' \
  -d '{"request_id":"readme-packing-001","locale":"en"}' \
  "$base/api/library/packing/open"
```

The second request returns `202 Accepted` with `job_id` and `app_id`. Check `GET /api/jobs/{job_id}` until the status is `done`, then open `/mini/{app_id}/` in your browser. Use a fresh `request_id` for each new operation and keep it unchanged when retrying that operation.

| Request | Purpose |
| --- | --- |
| `POST /api/desk` | Send `prompt` and `request_id`. Include `parent_id` for a follow-up. |
| `GET /api/desk/{request_id}` | Read the answer and tool results. |
| `GET /api/apps` | List installed apps and their versions. |
| `POST /api/apps` | Create an app from a `prompt` and `request_id`. |
| `POST /api/apps/{id}/revise` | Send the change with `expected_version`, `prompt` and `request_id`. |
| `GET /api/jobs/{job_id}/events` | Stream generation progress using server-sent events. |
| `GET /api/apps/{id}/notes` | Read saved notes, including the unpacked items. |

See the [route definitions](crates/ulemii-server/src/api.rs) for the complete API.

</details>

<details>
<summary><strong>Host a workspace and configure sign-in</strong></summary>

Keep the server on loopback behind an HTTPS reverse proxy. Set `ULEMII_TOKEN` to a strong, private workspace password. The server requires it when listening on a non-loopback address or enabling public sign-in. The token also grants API access to the owner workspace through `Authorization: Bearer <token>`.

Set `ULEMII_PUBLIC_ORIGIN` to your exact HTTPS origin, such as `https://app.example.com`, without a trailing slash. Forward the original `Origin`, `Authorization` and cookies. Preserve redirects and `Set-Cookie`. Have the proxy replace `X-Real-IP` with the client address.

**Choose who can register before enabling a sign-in provider.** Set `ULEMII_REGISTRATION_EMAIL` to one email address to restrict new registrations. Configure the mailer so that address can register and set a password. Existing accounts can still sign in. Leaving the variable unset allows new accounts through configured providers. `ULEMII_SIGNIN_EMAILS` limits email sign-in separately.

| Provider | Server settings | Callback path |
| --- | --- | --- |
| Email | `ULEMII_MAILER` is the absolute path to an executable that reads one JSON line with `to` and `code` from stdin and exits with status 0 on success. | Enter the code on the requesting device. |
| Google sign-in | `ULEMII_GOOGLE_CLIENT_ID`, `ULEMII_GOOGLE_CLIENT_SECRET` | `/auth/google/callback` |
| Google tools | `ULEMII_GOOGLE_AGENT_CLIENT_ID`, `ULEMII_GOOGLE_AGENT_CLIENT_SECRET` | `/auth/google/callback` |
| GitHub | `ULEMII_GITHUB_CLIENT_ID`, `ULEMII_GITHUB_CLIENT_SECRET` | `/auth/github/callback` |

Register the full callback URL with each provider. Google sign-in and Google tools require distinct Web OAuth clients when both are enabled. To add a sign-in method to an email workspace, open **Connections → Sign-in methods** and verify the workspace password. Accounts with matching email addresses stay separate until explicitly linked.

Stop the server before copying the entire data directory. Keep the database, its `.key`, `.agent`, `.accounts` and `.workspaces` companions together when present. The agent’s preferences live in `<database>.agent/MEMORY.md`. Store backups privately.

</details>

<details>
<summary><strong>Mobile clients and shortcuts</strong></summary>

The native clients in this repository connect to [app.ulemii.com](https://app.ulemii.com/). For a self-hosted workspace, open its URL in your mobile browser.

In **Mini apps**, open **… → Add to home screen** on a generated app, or choose the same action under **Manage** while using it. Confirm in the launcher or browser. The shortcut uses the app's own artwork and opens the same app and records in your workspace.

For Meituan delivery, pair an Android phone in **Connections → Phone virtual-screen apps** and connect a supported multiDrive model account. Search for a dish or restaurant under **Meituan delivery**. Ulemii uses one read-only screen to compare menu items and fees. Tap **Order in Meituan** in the Android client to search for the selected item in Meituan Waimai or Meituan. On web or iOS, copy the search text. Choose options, check the delivery address and total, and submit the order in Meituan.

- **Android** · [Download the signed APK](https://app.ulemii.com/ulemii.apk) for Android 8 or later. To build locally, use JDK 17 and Android SDK 35. Run `./gradlew assembleDebug` in [apps/mobile/android](apps/mobile/android/).
- **iOS** · Open [LiveUI.xcodeproj](apps/mobile/ios/LiveUI.xcodeproj/) in Xcode, choose the `LiveUI` scheme and set your signing team for a physical device. You can also open an app link in Safari and choose **Share → Add to Home Screen**.

Enable biometric unlock for a saved session in **Connections** on supported devices. An expired session requires sign-in again.

</details>

<details>
<summary><strong>Run the checks</strong></summary>

From the repository root, use the [Rust CI checks](.github/workflows/ci.yml) and the browser test for the packing list. The browser test uses the Playwright setup above and creates a temporary workspace.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --bin ulemii
ULEMII_BIN="$PWD/target/release/ulemii" node --test crates/ulemii-server/tests/workbench.cjs
```

[Mobile CI](.github/workflows/mobile.yml) also builds Android and runs the iOS simulator tests.

</details>

## Contributors

[Meet the contributors](https://github.com/tongmd/ulemii/graphs/contributors) or [report a problem](https://github.com/tongmd/ulemii/issues). For a decision that went wrong, include what you asked for, what Ulemii suggested and which constraint it missed. Remove personal details and credentials.

## Citation

For research on the agent-as-app workflow, see [LiveUIBench](https://arxiv.org/abs/2610.27977) by Tong Zhang, Yuxuan Cheng, Ruimin Zhang, Yun Peng and Tao Xie. [BibTeX](citation.bib) · [Citation metadata](CITATION.cff)

## License

[Apache License 2.0](LICENSE) · [Privacy](https://ulemii.com/privacy/) · [Terms](https://ulemii.com/terms/)

## npm releases

For a significant update, raise the stable version in `npm/package.json` on `main`. GitHub Actions tests the package before publishing through npm trusted publishing. Ordinary commits keep the existing version. To retry, run `npm-publish.yml` from `main` with **publish** checked. An existing npm version is never overwritten.
