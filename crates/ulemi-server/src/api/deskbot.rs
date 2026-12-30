//! Local DeskBot capability. Only the workspace host talks to the loopback
//! adapter. App HTML, user prompts, credentials and raw hardware IDs never cross
//! this boundary. The adapter receives an opaque workspace/app identity.
use super::*;
use sha2::{Digest, Sha256};

// Preserve the stock workspace for hosted, guest and native clients.
// Only opted-in CLI workspaces load the focus renderer and style sheet.
pub(super) fn shell(enabled: bool) -> &'static str {
    const INDEX: &str = include_str!("../../../../web/index.html");
    static CONNECTED: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        INDEX.replacen(
            "</title>",
            r#"</title>
  <link rel="stylesheet" href="/deskbot.css">
  <script data-cfasync="false" defer src="/deskbot.js"></script>"#,
            1,
        )
    });
    if enabled { &CONNECTED } else { INDEX }
}

pub(super) struct Bridge {
    workspace: String,
    endpoint: String,
    key: String,
    client: reqwest::Client,
    slots: Semaphore,
    lifecycle: tokio::sync::RwLock<()>,
}

impl State {
    /// Only the local CLI owner opts in. Hosted workspaces, guests and native
    /// clients don't inherit a connection from a process-wide environment.
    pub async fn with_deskbot_from_env(
        mut self,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let Ok(key) = std::env::var("ULEMI_DESKBOT_KEY") else {
            return Ok(self);
        };
        if self.guest || std::env::var_os("ULEMI_PUBLIC_ORIGIN").is_some() {
            return Err("DeskBot requires a local owner workspace".into());
        }
        if !hex(&key, 64) {
            return Err("ULEMI_DESKBOT_KEY must contain 64 lowercase hexadecimal digits".into());
        }
        let port = std::env::var("ULEMI_DESKBOT_PORT")
            .unwrap_or_else(|_| "19621".into())
            .parse::<std::num::NonZeroU16>()?;
        let slot = account_key("deskbot-workspace");
        let workspace = self
            .store
            .snapshot()
            .get(Table::Preferences, &slot)
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let workspace = if let Some(id) = workspace {
            id
        } else {
            let id = new_id();
            self.store
                .write(Mutation {
                    guards: vec![Guard::Missing(Table::Preferences, slot.clone())],
                    changes: vec![Change(Table::Preferences, slot, Some(json!(id)))],
                    ..Mutation::default()
                })
                .await?;
            id
        };
        self.deskbot = Some(Arc::new(Bridge {
            workspace,
            endpoint: format!("http://127.0.0.1:{port}/v1/focus"),
            key,
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_millis(600))
                .timeout(Duration::from_secs(4))
                .build()?,
            slots: Semaphore::new(8),
            lifecycle: Default::default(),
        }));
        Ok(self)
    }
}

fn hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// One explicitly requested build. Questions, ordinary conversation and
// changing an existing app keep the normal model/tool path.
pub(super) fn intent(prompt: &str) -> bool {
    let p = prompt.trim().to_ascii_lowercase();
    let request = [
        "can you ",
        "could you ",
        "would you ",
        "可以帮我",
        "能帮我",
        "帮我",
        "请帮我",
    ]
    .iter()
    .any(|lead| p.starts_with(lead));
    let p = if request {
        p.trim_end_matches(['?', '？'])
    } else {
        &p
    };
    let has = |items: &[&str]| items.iter().any(|word| p.contains(word));
    p.len() <= 512
        && !has(&[
            "怎么",
            "如何",
            "原理",
            "为什么",
            "不要",
            "别做",
            "不想",
            "不用",
            "不需要",
            "不做",
            "不创建",
            "别创建",
            "不要再",
            "not create",
            "not build",
            "not make",
            "取消",
            "instead of",
            "not a",
            "do i",
            "what makes",
            "can i",
            "是什么",
            "?",
            "？",
            "how do",
            "how to",
            "what is",
            "do not",
            "don't",
            "explain",
        ])
        && has(&[
            "创建",
            "做个",
            "做一",
            "生成",
            "制作",
            "设计",
            "开发",
            "新建",
            "建个",
            "建一",
            "给我一个",
            "给我个",
            "想要",
            "需要",
            "搭建",
            "做专注",
            "做番茄",
            "create ",
            "build ",
            "make ",
            "design ",
            "i want ",
            "i need ",
        ])
        && (has(&[
            "番茄钟",
            "专注钟",
            "pomodoro",
            "专注计时",
            "专注倒计时",
            "专注时钟",
            "focus timer",
            "focus countdown",
            "focus clock",
        ]) || (has(&["专注", "focus"]) && has(&["计时器", "timer"])))
}

fn minutes(prompt: &str) -> Api<u8> {
    let text = prompt.to_ascii_lowercase();
    for (i, c) in text.char_indices() {
        if !c.is_ascii_digit() || i > 0 && text.as_bytes()[i - 1].is_ascii_digit() {
            continue;
        }
        let n = text[i..].bytes().take_while(u8::is_ascii_digit).count();
        let rest = text[i + n..].trim_start_matches([' ', '-']);
        let hour = rest.starts_with("小时") || rest.starts_with("hour") || rest.starts_with("hr");
        let minute = rest.starts_with("分钟")
            || rest.starts_with("min")
            || rest
                .strip_prefix('m')
                .is_some_and(|s| !s.starts_with(char::is_alphabetic));
        if (minute || hour) && text[..i].ends_with(['.', '−', '-', '负']) {
            return Err(Fault::bad("请用整数分钟 / Use whole minutes"));
        }
        if hour {
            if rest.contains("分钟") || rest.contains("min") || rest.contains('半') {
                return Err(Fault::bad("请输入 1 至 60 分钟 / Choose 1–60 minutes"));
            }
            return match &text[i..i + n] {
                "1" => Ok(60),
                _ => Err(Fault::bad("请输入 1 至 60 分钟 / Choose 1–60 minutes")),
            };
        }
        if minute {
            return text[i..i + n]
                .parse::<u8>()
                .ok()
                .filter(|v| (1..=60).contains(v))
                .ok_or_else(|| Fault::bad("请输入 1 至 60 分钟 / Choose 1–60 minutes"));
        }
    }
    if text.contains("一个半小时") || text.contains("一小时半") {
        return Err(Fault::bad("请输入 1 至 60 分钟 / Choose 1–60 minutes"));
    }
    if text.contains("半小时") || text.contains("半个小时") || text.contains("half an hour")
    {
        return Ok(30);
    }
    if text.contains("一小时") || text.contains("一个小时") || text.contains("one hour") {
        return Ok(60);
    }
    if text.contains("小时")
        || text.contains("hour")
        || text.contains("秒")
        || text.contains("seconds")
    {
        return Err(Fault::bad("请输入 1 至 60 分钟 / Choose 1–60 minutes"));
    }
    // Common spoken Chinese durations, including 两分钟 and 二十五分钟.
    if let Some((prefix, _)) = text.split_once("分钟") {
        let digit = |c: char| {
            "零一二三四五六七八九"
                .find(if c == '两' { '二' } else { c })
                .map(|i| i / 3)
        };
        let chars: Vec<_> = prefix
            .trim_end()
            .chars()
            .rev()
            .take_while(|&c| c == '十' || digit(c).is_some())
            .collect();
        if !chars.is_empty() {
            let value = match chars.as_slice() {
                ['十'] => 10,
                [v] => digit(*v).unwrap_or(0),
                [v, '十'] => 10 + digit(*v).unwrap_or(0),
                ['十', t] => 10 * digit(*t).unwrap_or(0),
                [v, '十', t] => 10 * digit(*t).unwrap_or(0) + digit(*v).unwrap_or(0),
                _ => 0,
            };
            if !(1..=60).contains(&value) {
                return Err(Fault::bad("请输入 1 至 60 分钟"));
            }
            return Ok(value as u8);
        }
    }
    Ok(25)
}

const PREFIX: &str = "<main data-ulemii-focus=\"1\" data-minutes=\"";
fn template(duration: u8, zh: bool, topic: &str) -> Value {
    let name = if zh { "专注钟" } else { "Focus" };
    let title = if topic.is_empty() {
        format!("{name} · {duration} min")
    } else {
        format!("{topic} · {name}")
    };
    let fallback = if zh {
        "在已连接桌宠的 Ulemii 工作区打开，接着这一轮。"
    } else {
        "Open in your connected Ulemii workspace to continue this round."
    };
    let html = format!(
        r#"{PREFIX}{duration}"><h1>{title}</h1><p>{duration:02}:00</p><p>{fallback}</p></main>"#
    );
    json!({"mode":"html","title":title,"html":html,"icon":{"bg":"#204a43","paths":[
        ["#fff5d9","M32 10 A22 22 0 1 0 32 54 A22 22 0 1 0 32 10 Z"],
        ["#23534a","M30 17 L34 17 L34 31 L45 38 L42 42 L30 33 Z"],
        ["#e7ab66","M27 7 L37 7 L37 12 L27 12 Z"]
    ]}})
}

pub(super) fn build(prompt: &str, locale: Option<&str>) -> Api<AppSpec> {
    let p = prompt.to_ascii_lowercase();
    let zh = locale == Some("zh") || prompt.chars().any(|c| ('一'..='鿿').contains(&c));
    let topic = match () {
        _ if p.contains("论文") || p.contains("thesis") => {
            if zh {
                "论文"
            } else {
                "Thesis"
            }
        }
        _ if p.contains("读书") || p.contains("阅读") || p.contains("read") => {
            if zh {
                "阅读"
            } else {
                "Reading"
            }
        }
        _ if p.contains("学习") || p.contains("study") => {
            if zh {
                "学习"
            } else {
                "Study"
            }
        }
        _ if p.contains("写作") || p.contains("writ") => {
            if zh {
                "写作"
            } else {
                "Writing"
            }
        }
        _ => "",
    };
    AppSpec::parse(template(minutes(prompt)?, zh, topic)).map_err(Fault::bad)
}

// Reconstruct the exact first-party spec. HTML fragments, preview pages and
// app-authored "permissions" can never opt in to a device on their own.
pub(super) fn duration(spec: &Value) -> Option<u8> {
    let minutes: u8 = spec["html"]
        .as_str()?
        .strip_prefix(PREFIX)?
        .split_once('"')?
        .0
        .parse()
        .ok()?;
    let title = spec["title"].as_str()?;
    let zh = title.contains("专注钟");
    let topic = title
        .strip_suffix(if zh { " · 专注钟" } else { " · Focus" })
        .unwrap_or("");
    ((1..=60).contains(&minutes)
        && matches!(
            topic,
            "" | "论文" | "阅读" | "学习" | "写作" | "Thesis" | "Reading" | "Study" | "Writing"
        )
        && *spec == template(minutes, zh, topic))
    .then_some(minutes)
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Control {
    version: u64,
    action: String,
    #[serde(default)]
    binding: String,
    #[serde(default)]
    stamp: String,
    #[serde(default)]
    op_id: String,
    #[serde(default)]
    code: String,
}

impl Control {
    fn valid(&self) -> bool {
        if matches!(self.action.as_str(), "read" | "open") {
            return self.op_id.is_empty()
                && self.code.is_empty()
                && self.stamp.is_empty()
                && self.binding.is_empty();
        }
        if !identifier(&self.op_id) {
            return false;
        }
        if self.action == "pair" {
            return self.binding.is_empty()
                && self.stamp.is_empty()
                && self.code.len() == 6
                && self.code.bytes().all(|c| c.is_ascii_digit());
        }
        if !self.code.is_empty() || !hex(&self.binding, 32) {
            return false;
        }
        (self.action == "disconnect" && self.stamp.is_empty())
            || (matches!(
                self.action.as_str(),
                "start" | "pause" | "resume" | "cancel"
            ) && hex(&self.stamp, 32))
    }
}

pub(super) async fn control(
    Extract(state): Extract<State>,
    Path(id): Path<String>,
    Json(cmd): Json<Control>,
) -> Api<Json<Value>> {
    let bridge = state.deskbot.as_ref().ok_or_else(Fault::missing)?;
    if !identifier(&id) || !cmd.valid() {
        return Err(Fault::bad("Invalid DeskBot request"));
    }
    let permit = bridge.slots.try_acquire().map_err(|_| Error::Overloaded)?;
    let _access = bridge.lifecycle.read().await;
    let row = table_item(&state.store, Table::Apps, &id)?;
    if row["version"] != cmd.version {
        return Err(Error::Conflict.into());
    }
    let duration = duration(&row["spec"]).ok_or_else(Fault::missing)?;
    let reply = bridge.send(&id, duration, &cmd).await?;
    drop(permit);
    Ok(Json(reply))
}

impl Bridge {
    async fn send(&self, id: &str, duration: u8, cmd: &Control) -> Api<Value> {
        let owner = Sha256::digest(format!("{}/{}", self.workspace, id))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let offline = |_| {
            Fault(
                StatusCode::SERVICE_UNAVAILABLE,
                "DeskBot adapter unavailable".into(),
            )
        };
        let response = self
            .client
            .post(&self.endpoint)
            .bearer_auth(&self.key)
            .json(&json!({
                "owner":owner,"action":cmd.action,"binding":cmd.binding,"stamp":cmd.stamp,
                "op_id":cmd.op_id,"code":cmd.code,"minutes":duration,
            }))
            .send()
            .await
            .map_err(offline)?
            .error_for_status()
            .map_err(offline)?;
        if response.content_length().is_none_or(|n| n > 8192) {
            return Err(Error::Storage.into());
        }
        let result: Value = response.json().await.map_err(offline)?;
        if !result["state"].is_string() || !result["result"].is_string() {
            return Err(Error::Storage.into());
        }
        Ok(result)
    }
}

// Serialize the final release with outstanding actions. Local deletion stays
// available if the USB adapter is stopped. Its console can also unpair offline.
pub(super) async fn release_if_detached(state: &State, id: &str) {
    let Some(bridge) = state.deskbot.as_ref() else {
        return;
    };
    let _exclusive = bridge.lifecycle.write().await;
    if table_item(&state.store, Table::Apps, id).is_ok_and(|row| duration(&row["spec"]).is_some()) {
        return;
    }
    // Internal only. The public validator rejects this action.
    let cmd = Control {
        action: "retire".into(),
        op_id: new_id(),
        ..Default::default()
    };
    let _ = bridge.send(id, 1, &cmd).await;
}

/// A narrow, read-only local answer for the open app. The model and the
/// conversation history never receive an adapter response or a pairing code.
pub(super) async fn progress(
    state: &State,
    id: &str,
    version: u64,
    prompt: &str,
) -> Api<Option<Value>> {
    let p = prompt
        .trim()
        .trim_end_matches(['?', '？', '。'])
        .to_ascii_lowercase();
    let zh = matches!(
        p.as_str(),
        "还有多久"
            | "还剩多久"
            | "还剩几分钟"
            | "专注钟还剩多久"
            | "番茄钟还剩多久"
            | "现在暂停了吗"
    );
    if !zh
        && !matches!(
            p.as_str(),
            "how much time is left"
                | "how long is left"
                | "how much time is left on my timer"
                | "is my timer paused"
        )
    {
        return Ok(None);
    }
    let Some(bridge) = state.deskbot.as_ref() else {
        return Ok(None);
    };
    let _permit = bridge.slots.try_acquire().map_err(|_| Error::Overloaded)?;
    let _access = bridge.lifecycle.read().await;
    let row = table_item(&state.store, Table::Apps, id)?;
    let Some(mins) = duration(&row["spec"]) else {
        return Ok(None);
    };
    if row["version"] != version {
        return Err(Error::Conflict.into());
    }
    let cmd = Control {
        version,
        action: "read".into(),
        ..Default::default()
    };
    let live = bridge.send(id, mins, &cmd).await.ok();
    let live = live.as_ref().filter(|v| v["state"] == "connected");
    let phase = live.and_then(|v| v["phase"].as_str());
    let answer = match phase {
        Some("running" | "paused") => {
            let t = live
                .and_then(|v| v["remaining_ms"].as_u64())
                .ok_or(Error::Storage)?
                .div_ceil(1000);
            let paused = phase == Some("paused");
            if zh {
                format!(
                    "{}，还剩 {} 分 {:02} 秒。",
                    if paused {
                        "已经暂停"
                    } else {
                        "正在专注"
                    },
                    t / 60,
                    t % 60
                )
            } else {
                format!(
                    "{} · {}:{:02} left.",
                    if paused { "Paused" } else { "Focusing" },
                    t / 60,
                    t % 60
                )
            }
        }
        Some("finished") => if zh {
            "这轮已经结束了。"
        } else {
            "This round is complete."
        }
        .into(),
        Some("ready") => if zh {
            "还没开始新的一轮。"
        } else {
            "Ready for a new round."
        }
        .into(),
        _ => if zh {
            "现在读不到桌上的进度，连接后再问我吧。"
        } else {
            "Reconnect to check the timer on your desk."
        }
        .into(),
    };
    Ok(Some(json!({"intent":"answered","answer":answer})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_connected_workspaces_load_controls() {
        assert!(!shell(false).contains("/deskbot."));
        let html = shell(true);
        assert_eq!(html.matches("/deskbot.css").count(), 1);
        assert_eq!(html.matches("/deskbot.js").count(), 1);
        assert!(html.find("/deskbot.js").unwrap() < html.find("/app.js").unwrap());
    }

    #[test]
    fn explicit_build_only() {
        for prompt in [
            "帮我做一个25分钟的阅读专注钟",
            "Create a 5-minute focus timer app",
            "Make a pomodoro",
            "Can you make me a 20m focus timer?",
            "能帮我做个专注计时器吗？",
        ] {
            assert!(intent(prompt), "{prompt}");
        }
        for prompt in [
            "番茄钟是怎么做的",
            "Pause my timer",
            "Create a calendar",
            "不要做专注钟",
            "不用创建番茄钟",
            "I need an app that helps me focus on reading",
            "我做饭的时候需要专注，应用该怎么用",
            "做个专注力测试应用",
            "How to build a focus timer?",
        ] {
            assert!(!intent(prompt), "{prompt}");
        }
    }

    #[test]
    fn generated_specs_round_trip_without_prompt_html() {
        for (prompt, expected) in [
            ("做个一分钟专注钟", 1),
            ("建个两分钟的专注钟", 2),
            ("写作二十五分钟", 25),
            ("half an hour", 30),
            ("Reading 5-min focus timer", 5),
            ("Create a 20m focus timer", 20),
            ("给我一个半个小时的学习专注钟", 30),
            ("帮我做个一个小时的阅读专注钟", 60),
            ("六十分钟", 60),
            ("番茄钟 <script>", 25),
        ] {
            let spec = build(prompt, None).unwrap();
            let mut saved = json!(spec);
            assert_eq!(duration(&saved), Some(expected), "{prompt}");
            assert!(!saved["html"].as_str().unwrap().contains("<script>"));
            saved["html"] = json!(format!("{}<b>edit</b>", saved["html"].as_str().unwrap()));
            assert_eq!(duration(&saved), None);
        }
        assert!(build("0 minutes", None).is_err());
        assert!(build("61分钟", None).is_err());
        assert!(build("2 hours", None).is_err());
        for prompt in [
            "1.5 minutes",
            "1.1 hours",
            "-1 hour",
            "一个半小时",
            "1 hour 10 min",
        ] {
            assert!(build(prompt, None).is_err(), "{prompt}");
        }
    }
}
