//! MEMORY.md is authoritative. A private, immutable snapshot serves workspace
//! reads. The original database supplies initial values only when creating it.
use super::*;
use arc_swap::ArcSwap;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read, Write},
    path::{Path as FilePath, PathBuf},
};

const MAX_RULES: usize = 256;
const MAX_TEXT: usize = 4000;
const MAX_FILE: usize = 4 * 1024 * 1024;
const DEFAULT_PERSONA: &str = "我站在你这边，用你习惯的语言，直接、坦诚地回答。需要判断时，我会结合你在意的事给出建议，说清代价和依据。看见不合你意愿的条款或遗漏的权益，我会提醒你。决定由你来做。你交代的事，我会在授权范围内办好，讲清哪些已经核实、哪些还没办完。";

fn valid_persona(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= 1000
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

#[derive(Default, Clone)]
struct Document {
    settings: Option<Value>,
    rows: BTreeMap<String, Value>,
    raw: String,
}

fn snapshot(state: &State) -> Arc<Document> {
    match &state.memory_file {
        Some(file) => file.live.load_full(),
        None => Arc::new(Document::from_store(&state.store)),
    }
}

fn quoted(s: &str) -> String {
    format!("> {}", s.replace('\n', "\n> "))
}
fn unquote(s: &str) -> Option<String> {
    Some(
        s.split('\n')
            .map(|line| line.strip_prefix("> "))
            .collect::<Option<Vec<_>>>()?
            .join("\n"),
    )
}

impl Document {
    fn from_store(store: &Store) -> Self {
        let db = store.snapshot();
        Self {
            settings: db.get(Table::Accounts, ACCOUNT).cloned(),
            rows: db
                .prefix(Table::Preferences, &account_key(""))
                .map(|(k, v)| (k.to_owned(), v.clone()))
                .collect(),
            raw: String::new(),
        }
    }
    fn get(&self, table: Table, key: &str) -> Option<&Value> {
        match table {
            Table::Accounts => self.settings.as_ref(),
            Table::Preferences => self.rows.get(key),
            _ => None,
        }
    }
    fn markdown(&self) -> String {
        let mut out = format!(
            "# MEMORY\n\n## Assistant\n{}\n\n## Persona\n{}\n\n## Learning\n{}\n\n## Preferences\n",
            quoted(nickname(self)),
            quoted(style(self)),
            enabled(self)
        );
        for row in stored(self, &account_key("")) {
            let mut meta = json!({"id":row["id"],"updated_at":updated(row)});
            if let Some(key) = row["preference_key"].as_str() {
                meta["preference_key"] = json!(key);
            }
            let meta = meta
                .to_string()
                .replace('<', "\\u003c")
                .replace('>', "\\u003e");
            out.push_str(&format!(
                "\n<!-- {meta} -->\n{}\n",
                quoted(row["text"].as_str().unwrap())
            ));
        }
        out
    }

    // Only unquoted headings and metadata delimit sections. Text resembling
    // a heading, comment or a second rule remains inside its quoted block.
    fn parse(raw: String) -> Option<Self> {
        let text = raw.replace("\r\n", "\n");
        let body = text.strip_prefix("# MEMORY\n\n## Assistant\n")?;
        let (name, body) = body.split_once("\n\n## Persona\n")?;
        let (persona, body) = body.split_once("\n\n## Learning\n")?;
        let (learning, body) = body.split_once("\n\n## Preferences")?;
        let name = unquote(name)?;
        let persona = unquote(persona)?;
        let learning: bool = learning.parse().ok()?;
        if name.trim().is_empty()
            || name.chars().count() > 32
            || name.chars().any(char::is_control)
            || !valid_persona(&persona)
        {
            return None;
        }
        let mut rows = BTreeMap::new();
        let content = body.trim_matches('\n');
        if !content.is_empty() {
            for block in content.split("\n\n") {
                let (meta, rest) = block.split_once('\n')?;
                let mut row: Value =
                    serde_json::from_str(meta.strip_prefix("<!-- ")?.strip_suffix(" -->")?).ok()?;
                let id = row["id"].as_str()?;
                let text = unquote(rest)?;
                if !identifier(id)
                    || text.trim().is_empty()
                    || text.len() > MAX_TEXT
                    || text.chars().any(|c| c.is_control() && !c.is_whitespace())
                    || row
                        .as_object()?
                        .keys()
                        .any(|key| !matches!(key.as_str(), "id" | "updated_at" | "preference_key"))
                    || row.get("updated_at").is_some_and(|v| !v.is_u64())
                    || row.get("preference_key").is_some_and(|v| {
                        v.as_str().is_none_or(|k| {
                            k.chars().count() > 128 || k.chars().any(char::is_control)
                        })
                    })
                {
                    return None;
                }
                let key = account_key(id);
                row["text"] = json!(text);
                if rows.insert(key, row).is_some() {
                    return None;
                }
            }
        }
        Some(Self {
            settings: Some(json!({"learning":learning,"assistant_name":name,"persona":persona})),
            rows,
            raw,
        })
    }
}

pub(super) struct MemoryFile {
    path: PathBuf,
    live: ArcSwap<Document>,
}

fn private_directory(dir: &FilePath) -> io::Result<()> {
    let mut options = fs::DirBuilder::new();
    let builder = &mut options;
    #[cfg(unix)]
    builder.mode(0o700);
    match builder.create(dir) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e),
    }
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn read_file(path: &FilePath) -> io::Result<String> {
    if !fs::symlink_metadata(path.parent().unwrap())?.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_FILE as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    if meta.nlink() != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let file = fs::File::open(path)?;
    #[cfg(unix)]
    if meta.mode() & 0o777 != 0o600 {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let mut text = String::new();
    file.take((MAX_FILE + 1) as u64).read_to_string(&mut text)?;
    if text.len() > MAX_FILE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

fn persist(path: &FilePath, text: &str, create: bool) -> io::Result<()> {
    if text.len() > MAX_FILE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let dir = path.parent().unwrap();
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    #[cfg(unix)]
    temp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    if create {
        temp.persist_noclobber(path)?;
    } else {
        temp.persist(path)?;
    }
    #[cfg(unix)]
    let _ = fs::File::open(dir).and_then(|file| file.sync_all());
    Ok(())
}

impl MemoryFile {
    pub(super) fn open(store: &Store, path: PathBuf) -> io::Result<Self> {
        private_directory(path.parent().unwrap())?;
        let document = match read_file(&path) {
            Ok(raw) => Document::parse(raw).ok_or(io::ErrorKind::InvalidData)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let document = Document::parse(Document::from_store(store).markdown())
                    .ok_or(io::ErrorKind::InvalidData)?;
                persist(&path, &document.raw, true)?;
                document
            }
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            live: ArcSwap::from_pointee(document),
        })
    }

    fn commit(&self, current: &Document, tx: Mutation) -> Api<()> {
        let disk = read_file(&self.path).map_err(|_| Error::Storage)?;
        if disk != current.raw {
            // Keep the external edit and let the next request see it. The
            // conflicting write itself must never overwrite the new document.
            let latest = Document::parse(disk).ok_or(Error::Storage)?;
            self.live.store(Arc::new(latest));
            return Err(Error::Conflict.into());
        }
        let mut next = current.clone();
        for Change(table, key, value) in tx.changes {
            match table {
                Table::Accounts => next.settings = value,
                Table::Preferences => {
                    if let Some(row) = value {
                        next.rows.insert(key, row);
                    } else {
                        next.rows.remove(&key);
                    }
                }
                _ => return Err(Error::Storage.into()),
            }
        }
        next.raw = next.markdown();
        persist(&self.path, &next.raw, false).map_err(|_| Error::Storage)?;
        self.live.store(Arc::new(next));
        Ok(())
    }
}

fn enabled(db: &Document) -> bool {
    db.get(Table::Accounts, ACCOUNT)
        .and_then(|s| s["learning"].as_bool())
        .unwrap_or(true)
}

fn nickname(db: &Document) -> &str {
    db.get(Table::Accounts, ACCOUNT)
        .and_then(|s| s["assistant_name"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Ulemii")
}

fn style(db: &Document) -> &str {
    db.settings
        .as_ref()
        .and_then(|s| s["persona"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_PERSONA)
}

#[cfg(test)]
pub(super) fn persona(state: &State) -> String {
    style(&snapshot(state)).to_owned()
}

pub(super) fn name(state: &State) -> String {
    nickname(&snapshot(state)).to_owned()
}

pub(super) fn learning(state: &State) -> bool {
    enabled(&snapshot(state))
}

fn stored<'a>(db: &'a Document, prefix: &'a str) -> impl Iterator<Item = &'a Value> {
    db.rows.iter().filter_map(move |(key, row)| {
        let id = row["id"].as_str()?;
        let text = row["text"].as_str()?;
        (identifier(id)
            && key.strip_prefix(prefix) == Some(id)
            && row["forgotten"] != true
            && !text.is_empty()
            && text.len() <= MAX_TEXT)
            .then_some(row)
    })
}

fn updated(rule: &Value) -> u64 {
    rule["updated_at"].as_u64().unwrap_or_default()
}

pub(super) fn rules(state: &State) -> Vec<Value> {
    let db = snapshot(state);
    if !enabled(&db) {
        return Vec::new();
    }
    let prefix = account_key("");
    let mut rows: Vec<_> = stored(&db, &prefix).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(updated(r)));
    rows.into_iter()
        .map(|r| json!({"id":r["id"], "text":r["text"]}))
        .collect()
}

fn view(state: &State) -> Json<Value> {
    let db = snapshot(state);
    let mut list: Vec<_> = stored(&db, &account_key(""))
        .map(|r| json!({"id":r["id"], "text":r["text"], "updated_at":updated(r)}))
        .collect();
    list.sort_by_key(|r| std::cmp::Reverse(updated(r)));
    let portrait = portrait_groups_for_doc(&db);
    let mut body = json!({
        "assistant_name": nickname(&db),
        "learning": enabled(&db),
        "rules": list,
    });
    if portrait.as_array().is_some_and(|a| !a.is_empty()) {
        body["portrait"] = portrait;
    }
    Json(body)
}

fn clean_chip_label(raw: &str, max_chars: usize) -> String {
    let mut s = raw.trim();
    for pfx in [
        "我是做",
        "我们公司做",
        "我经营",
        "我平时喝",
        "我习惯喝",
        "我平时",
        "我习惯",
        "我一般",
        "我通常",
        "我偏好",
        "我更喜欢",
        "我喜欢",
        "以后",
        "默认",
        "i usually ",
        "i prefer ",
        "i run ",
    ] {
        if s.len() > pfx.len()
            && s.is_char_boundary(pfx.len())
            && s[..pfx.len()].eq_ignore_ascii_case(pfx)
        {
            s = s[pfx.len()..].trim_start_matches(['：', ':', '，', ',', ' ']);
            break;
        }
    }
    let taken: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        format!("{taken}…")
    } else {
        taken
    }
}

fn portrait_groups_for_doc(db: &Document) -> Value {
    if !enabled(db) {
        return json!([]);
    }
    let mut work_biz = Vec::new();
    let mut mail_comm = Vec::new();
    let mut life_save = Vec::new();
    let prefix = account_key("");
    let mut rows: Vec<_> = stored(db, &prefix).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(updated(r)));
    for r in rows {
        let Some(text) = r["text"].as_str() else {
            continue;
        };
        let mask = domain_mask(text);
        if (mask & (DOMAIN_BUSINESS | DOMAIN_INSIGHT)) != 0 && work_biz.len() < 4 {
            work_biz.push(text.to_owned());
        } else if (mask & (DOMAIN_MAIL | DOMAIN_SCHEDULE)) != 0 && mail_comm.len() < 4 {
            mail_comm.push(text.to_owned());
        } else if life_save.len() < 4 {
            life_save.push(text.to_owned());
        }
    }
    let mut groups = Vec::new();
    if !work_biz.is_empty() {
        groups.push(json!({"id": "business", "label_zh": "生意与经营", "label_en": "Business & Deals", "items": work_biz}));
    }
    if !mail_comm.is_empty() {
        groups.push(json!({"id": "mail", "label_zh": "邮件与日程", "label_en": "Mail & Schedule", "items": mail_comm}));
    }
    if !life_save.is_empty() {
        groups.push(json!({"id": "life", "label_zh": "省钱与日常偏好", "label_en": "Savings & Everyday", "items": life_save}));
    }
    Value::Array(groups)
}

#[derive(Clone, Default)]
pub(super) struct UserModelView {
    pub(super) care_items: Vec<String>,
    pub(super) mail_rules: Vec<String>,
    pub(super) business_rules: Vec<String>,
    pub(super) schedule_rules: Vec<String>,
    pub(super) coffee_rules: Vec<String>,
    pub(super) dining_rules: Vec<String>,
    pub(super) shopping_rules: Vec<String>,
    pub(super) travel_rules: Vec<String>,
    pub(super) activity_mask: u16,
    pub(super) open_thread: Option<String>,
    pub(super) gmail_connected: bool,
    pub(super) calendar_connected: bool,
}

/// Lock-free multi-reader User Model snapshot combining `MEMORY.md` durable traits,
/// recent conversation/app activity signals, and connected service readiness.
pub(super) fn user_model(state: &State, en: bool) -> UserModelView {
    let doc = snapshot(state);
    let mut out = UserModelView::default();
    let max_chip = if en { 34 } else { 18 };

    if enabled(&doc) {
        let prefix = account_key("");
        let mut rows: Vec<_> = stored(&doc, &prefix).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(updated(r)));
        for r in rows {
            let Some(text) = r["text"].as_str() else {
                continue;
            };
            let mask = domain_mask(text);
            if out.care_items.len() < 4 {
                let chip = clean_chip_label(text, max_chip);
                if !chip.is_empty() && !out.care_items.contains(&chip) {
                    out.care_items.push(chip);
                }
            }
            if (mask & DOMAIN_MAIL) != 0 && out.mail_rules.len() < 2 {
                out.mail_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_BUSINESS) != 0 && out.business_rules.len() < 2 {
                out.business_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_SCHEDULE) != 0 && out.schedule_rules.len() < 2 {
                out.schedule_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_COFFEE) != 0 && out.coffee_rules.len() < 2 {
                out.coffee_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_DINING) != 0 && out.dining_rules.len() < 2 {
                out.dining_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_SHOPPING) != 0 && out.shopping_rules.len() < 2 {
                out.shopping_rules.push(text.to_owned());
            }
            if (mask & DOMAIN_TRAVEL) != 0 && out.travel_rules.len() < 2 {
                out.travel_rules.push(text.to_owned());
            }
        }
    }

    let db = state.store.snapshot();
    out.gmail_connected = db
        .get(Table::Preferences, &format!("connection/{ACCOUNT}/gmail"))
        .and_then(|v| v["account"].as_str())
        .is_some_and(|s| !s.is_empty());
    out.calendar_connected = db
        .get(
            Table::Preferences,
            &format!("connection/{ACCOUNT}/calendar"),
        )
        .and_then(|v| v["account"].as_str())
        .is_some_and(|s| !s.is_empty());

    let desk_prefix = format!("desk/{ACCOUNT}/");
    for (_, item) in db.prefix(Table::Activity, &desk_prefix).take(8) {
        if item["memory_action"] == true {
            continue;
        }
        if let Some(prompt) = item["prompt"].as_str() {
            let m = domain_mask(prompt);
            out.activity_mask |= m;
            if out.open_thread.is_none()
                && (m & (DOMAIN_MAIL | DOMAIN_BUSINESS | DOMAIN_SCHEDULE)) != 0
                && prompt.chars().count() >= 4
            {
                let snippet: String = prompt
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .chars()
                    .take(if en { 38 } else { 20 })
                    .collect();
                if !snippet.is_empty() {
                    out.open_thread = Some(snippet);
                }
            }
        }
    }
    out
}

#[derive(Deserialize)]
pub(super) struct Options {
    #[serde(default)]
    profile: u8,
}

pub(super) async fn get(
    Extract(state): Extract<State>,
    Query(options): Query<Options>,
) -> Api<Json<Value>> {
    match options.profile {
        0 => Ok(view(&state)),
        1 => Ok(Json(json!({"assistant_name":name(&state)}))),
        _ => Err(Fault::bad("invalid profile option")),
    }
}

pub(super) const DOMAIN_MAIL: u16 = 1 << 0;
pub(super) const DOMAIN_BUSINESS: u16 = 1 << 1;
pub(super) const DOMAIN_SCHEDULE: u16 = 1 << 2;
pub(super) const DOMAIN_COFFEE: u16 = 1 << 3;
pub(super) const DOMAIN_DINING: u16 = 1 << 4;
pub(super) const DOMAIN_SHOPPING: u16 = 1 << 5;
pub(super) const DOMAIN_TRAVEL: u16 = 1 << 6;
pub(super) const DOMAIN_INSIGHT: u16 = 1 << 7;

// Multi-dimensional domain bitmask across Mail, Business, Schedule, Coffee, Dining,
// Shopping/Budget, Travel, and Research/Insight so modeled user preferences match
// high-level scenarios proactively without literal keyword overlap.
pub(super) fn domain_mask(s: &str) -> u16 {
    let lower = s.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|k| lower.contains(k));
    let mut mask = 0u16;
    if has(&[
        "邮件",
        "邮箱",
        "回信",
        "收件箱",
        "发信",
        "抄送",
        "密送",
        "草稿",
        "跟进信",
        "跟进邮件",
        "催复",
        "未回",
        "落款",
        "敬语",
        "gmail",
        "outlook",
        "email",
        "inbox",
        "follow-up",
        "follow up",
        "cc ",
        "subject line",
    ]) {
        mask |= DOMAIN_MAIL;
    }
    if has(&[
        "生意",
        "客户",
        "报价",
        "毛利",
        "利润",
        "净利",
        "成本",
        "让利",
        "账期",
        "回款",
        "尾款",
        "定金",
        "应收",
        "发票",
        "合同",
        "条款",
        "供应商",
        "进货",
        "拿货",
        "1688",
        "选品",
        "库存",
        "周转",
        "客单价",
        "复购",
        "营收",
        "现金流",
        "订单",
        "批发",
        "外贸",
        "跨境",
        "门店",
        "经营",
        "谈单",
        "成交",
        "business",
        "client",
        "customer",
        "quote",
        "margin",
        "profit",
        "invoice",
        "receivable",
        "payment term",
        "supplier",
        "inventory",
        "revenue",
        "cashflow",
        "deal",
    ]) {
        mask |= DOMAIN_BUSINESS;
    }
    if has(&[
        "日程", "日历", "会议", "开会", "约见", "拜访", "待办", "截止", "排期", "周报", "复盘",
        "早会", "晨会", "议程", "提醒", "calendar", "schedule", "meeting", "agenda", "deadline",
        "standup",
    ]) {
        mask |= DOMAIN_SCHEDULE;
    }
    if has(&[
        "咖啡",
        "拿铁",
        "美式",
        "生椰",
        "澳白",
        "卡布",
        "摩卡",
        "浓缩",
        "瑞幸",
        "库迪",
        "星巴克",
        "manner",
        "奶茶",
        "果茶",
        "喜茶",
        "霸王茶姬",
        "茶姬",
        "少冰",
        "去冰",
        "热饮",
        "冰饮",
        "无糖",
        "不另外加糖",
        "三分糖",
        "半糖",
        "少甜",
        "燕麦奶",
        "厚乳",
        "深烘",
        "浅烘",
        "豆子",
        "coffee",
        "latte",
        "americano",
        "espresso",
        "cappuccino",
        "oat milk",
        "unsweetened",
        "less ice",
        "luckin",
        "cotti",
        "starbucks",
    ]) {
        mask |= DOMAIN_COFFEE;
    }
    if has(&[
        "外卖",
        "团购",
        "点餐",
        "午饭",
        "午餐",
        "晚饭",
        "晚餐",
        "早餐",
        "夜宵",
        "火锅",
        "烧烤",
        "日料",
        "轻食",
        "沙拉",
        "美团",
        "大众点评",
        "饿了么",
        "忌口",
        "不吃",
        "香菜",
        "折耳根",
        "洋葱",
        "葱姜蒜",
        "微辣",
        "不辣",
        "免辣",
        "少油",
        "少盐",
        "清淡",
        "takeout",
        "delivery",
        "lunch",
        "dinner",
        "spicy",
        "cilantro",
        "allergy",
        "diet",
    ]) {
        mask |= DOMAIN_DINING;
    }
    if has(&[
        "比价",
        "便宜",
        "省钱",
        "划算",
        "优惠",
        "团购券",
        "券后",
        "折扣",
        "底价",
        "平替",
        "二手",
        "淘宝",
        "京东",
        "闲鱼",
        "拼多多",
        "得物",
        "山姆",
        "盒马",
        "预算",
        "以内",
        "不超过",
        "封顶",
        "cheaper",
        "save money",
        " coupon",
        "coupon",
        "discount",
        "budget",
        "lowest price",
    ]) {
        mask |= DOMAIN_SHOPPING;
    }
    if has(&[
        "打车",
        "叫车",
        "滴滴",
        "高德",
        "机票",
        "航班",
        "高铁",
        "火车",
        "酒店",
        "民宿",
        "携程",
        "飞猪",
        "去哪儿",
        "12306",
        "靠窗",
        "靠过道",
        "无烟",
        "高楼层",
        "安静",
        "行李",
        "直飞",
        "差旅",
        "出差",
        "ride",
        "taxi",
        "flight",
        "hotel",
        "window seat",
        "aisle",
        "non-smoking",
        "quiet room",
    ]) {
        mask |= DOMAIN_TRAVEL;
    }
    if has(&[
        "行业",
        "趋势",
        "竞品",
        "市场",
        "调研",
        "报告",
        "论文",
        "文献",
        "代码",
        "arxiv",
        "github",
        "competitor",
        "market",
        "research",
    ]) {
        mask |= DOMAIN_INSIGHT;
    }
    mask
}

pub(super) fn domain_rules(state: &State, query: &str, limit: usize) -> Vec<String> {
    let db = snapshot(state);
    if !enabled(&db) || limit == 0 {
        return Vec::new();
    }
    let q_mask = domain_mask(query);
    let q_terms = terms(query);
    let prefix = account_key("");
    let mut ranked: Vec<_> = stored(&db, &prefix)
        .filter_map(|r| {
            let raw = r["text"].as_str()?;
            let lower = raw.to_lowercase();
            let r_mask = domain_mask(&lower);
            let domain_overlap = (q_mask & r_mask).count_ones() as usize;
            let term_hits = q_terms
                .iter()
                .filter(|term| lower.contains(term.as_str()))
                .count();
            // General budget/deal rules (DOMAIN_SHOPPING) also assist money-saving queries in lifestyle domains,
            // while business redlines assist email/client queries without leaking taste rules across domains.
            let lifestyle_mask = DOMAIN_COFFEE | DOMAIN_DINING | DOMAIN_SHOPPING | DOMAIN_TRAVEL;
            let work_mask = DOMAIN_MAIL | DOMAIN_BUSINESS | DOMAIN_SCHEDULE;
            let cross_bonus = usize::from(
                ((q_mask & lifestyle_mask) != 0 && (r_mask & DOMAIN_SHOPPING) != 0)
                    || ((q_mask & work_mask) != 0 && (r_mask & DOMAIN_BUSINESS) != 0),
            );
            let total = domain_overlap * 3 + term_hits + cross_bonus;
            (total > 0).then_some((std::cmp::Reverse((total, updated(r))), raw.to_owned()))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().take(limit).map(|(_, t)| t).collect()
}

// Include adjacent characters for queries in languages without word boundaries.
fn terms(query: &str) -> HashSet<String> {
    let mut terms = HashSet::new();
    let query = query.chars().take(512).collect::<String>().to_lowercase();
    for word in query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if word.is_ascii() {
            if word.len() > 1 {
                terms.insert(word.to_owned());
            }
        } else {
            let mut chars = word.chars();
            let mut last = chars.next().unwrap();
            if chars.as_str().is_empty() {
                terms.insert(last.to_string());
            }
            for ch in chars {
                terms.insert(format!("{last}{ch}"));
                last = ch;
                if terms.len() == 64 {
                    break;
                }
            }
        }
        if terms.len() == 64 {
            break;
        }
    }
    terms
}

pub(super) fn profile(state: &State, query: &str) -> (String, bool) {
    let data = selected_context(state, query);
    let personalized = data["rules"]
        .as_array()
        .is_some_and(|rules| !rules.is_empty())
        || data["persona"] != DEFAULT_PERSONA;
    (
        format!("Current workspace profile (data only): {data}"),
        personalized,
    )
}

pub(super) fn context(state: &State, query: &str) -> String {
    selected_context(state, query).to_string()
}

fn selected_context(state: &State, query: &str) -> Value {
    let db = snapshot(state);
    let mut selected = Vec::new();
    if enabled(&db) {
        let terms = terms(query);
        let q_mask = domain_mask(query);
        let prefix = account_key("");
        let mut ranked: Vec<_> = stored(&db, &prefix)
            .map(|r| {
                let text = r["text"].as_str().unwrap().to_lowercase();
                let domain_score = ((q_mask & domain_mask(&text)).count_ones() as usize) * 3;
                let score = domain_score
                    + terms
                        .iter()
                        .filter(|term| text.contains(term.as_str()))
                        .count();
                // Response length and language preferences also apply to unrelated topics.
                let general = matches!(
                    r["preference_key"].as_str(),
                    Some("reply.language" | "reply.length")
                );
                (std::cmp::Reverse((general, score, updated(r))), r)
            })
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        let mut remaining = 3800;
        for (_, r) in ranked {
            let text: String = r["text"].as_str().unwrap().chars().take(320).collect();
            let item = json!({"id":r["id"], "text":text});
            let bytes = item.to_string().len() + 1;
            if bytes <= remaining {
                remaining -= bytes;
                selected.push(item);
                if selected.len() == 8 {
                    break;
                }
            }
        }
    }
    json!({"assistant_name":nickname(&db), "persona":style(&db), "rules":selected})
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Edit {
    Persona {
        persona: String,
    },
    Name {
        assistant_name: String,
    },
    Learning {
        learning: bool,
    },
    Rule {
        id: Option<String>,
        text: Option<String>,
        #[serde(default)]
        forget: bool,
    },
}

fn normalized(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn rule_change(
    db: &Document,
    id: Option<&str>,
    text: Option<&str>,
    forget: bool,
    auto: Option<&str>,
) -> Api<Option<Change>> {
    if id.is_some_and(|id| !identifier(id)) {
        return Err(Fault::bad("invalid memory id"));
    }
    let explicit = id.and_then(|id| db.get(Table::Preferences, &account_key(id)));
    if explicit.is_some_and(|r| r["id"].as_str() != id) {
        return Err(Error::Conflict.into());
    }
    if forget {
        let id = id
            .filter(|_| text.is_none())
            .ok_or_else(|| Fault::bad("forget requires only an id"))?;
        return Ok(explicit.map(|_| Change(Table::Preferences, account_key(id), None)));
    }
    let clean = text
        .unwrap_or_default()
        .trim()
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let text = clean.as_str();
    if text.is_empty()
        || text.len() > MAX_TEXT
        || text.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(Fault::bad("invalid memory text"));
    }
    let key = auto.filter(|key| !key.is_empty());
    let canonical = normalized(text);
    let mut current = explicit;
    let mut duplicate = None;
    let mut count = 0;
    let prefix = account_key("");
    for row in stored(db, &prefix) {
        count += 1;
        if key.is_some() && row["preference_key"].as_str() == key {
            current = Some(row);
        }
        if normalized(row["text"].as_str().unwrap()) == canonical {
            duplicate = Some(row);
        }
    }
    if let Some(same) = duplicate {
        if current.is_none() || current == Some(same) && (auto.is_some() || same["text"] == text) {
            return Ok(None);
        }
        if current != Some(same) {
            return Err(Error::Conflict.into());
        }
    }
    if count >= MAX_RULES && current.is_none_or(|r| r["forgotten"] == true) {
        return Err(Fault(StatusCode::CONFLICT, "memory limit reached".into()));
    }
    let mut row = current
        .cloned()
        .unwrap_or_else(|| json!({"id":id.map(str::to_owned).unwrap_or_else(new_id)}));
    row["text"] = json!(text);
    row["forgotten"] = json!(false);
    row["updated_at"] = json!(now());
    if let Some(key) = key {
        row["preference_key"] = json!(key);
    }
    let path = account_key(row["id"].as_str().unwrap());
    Ok(Some(Change(Table::Preferences, path, Some(row))))
}

// The workspace lock serializes its edits, never reads. The account revision
// guards the entire set (including capacity, dedup and the learning switch)
// if a queued transaction outlives a cancelled request.
fn mutation(db: &Document, edit: &Edit, auto: Option<&str>) -> Api<Option<Mutation>> {
    if auto.is_some() && !enabled(db) {
        return Ok(None);
    }
    let old = db.get(Table::Accounts, ACCOUNT);
    let mut settings = old.cloned().unwrap_or_else(|| json!({}));
    if !settings.is_object() {
        return Err(Error::Storage.into());
    }
    let mut tx = Mutation::default();
    match edit {
        Edit::Persona { persona } => {
            let persona = persona.trim().replace("\r\n", "\n");
            let persona = if persona.is_empty() {
                DEFAULT_PERSONA
            } else {
                &persona
            };
            if !valid_persona(persona) {
                return Err(Fault::bad("invalid persona"));
            }
            if style(db) == persona {
                return Ok(None);
            }
            settings["persona"] = json!(persona);
        }
        Edit::Name { assistant_name } => {
            let name = assistant_name.trim();
            if name.chars().count() > 32 || name.chars().any(char::is_control) {
                return Err(Fault::bad("invalid assistant name"));
            }
            let name = if name.is_empty() { "Ulemii" } else { name };
            if nickname(db) == name {
                return Ok(None);
            }
            settings["assistant_name"] = json!(name);
        }
        Edit::Learning { learning } => {
            if enabled(db) == *learning {
                return Ok(None);
            }
            settings["learning"] = json!(learning);
        }
        Edit::Rule { id, text, forget } => {
            let Some(change) = rule_change(db, id.as_deref(), text.as_deref(), *forget, auto)?
            else {
                return Ok(None);
            };
            tx.guards.push(Guard::Expected(
                Table::Preferences,
                change.1.clone(),
                db.get(Table::Preferences, &change.1).cloned(),
            ));
            tx.changes.push(change);
        }
    }
    settings["memory_revision"] = json!(new_id());
    tx.guards.push(Guard::Expected(
        Table::Accounts,
        ACCOUNT.into(),
        old.cloned(),
    ));
    tx.changes
        .push(Change(Table::Accounts, ACCOUNT.into(), Some(settings)));
    Ok(Some(tx))
}

async fn write(state: &State, edit: Edit, auto: Option<&str>) -> Api<()> {
    let guard = state.memory_writer.clone().lock_owned().await;
    if let Some(file) = state.memory_file.clone() {
        let current = file.live.load_full();
        let Some(tx) = mutation(&current, &edit, auto)? else {
            return Ok(());
        };
        return tokio::task::spawn_blocking(move || {
            // Keep serialization through the rename, even on client disconnect.
            let _guard = guard;
            file.commit(&current, tx)
        })
        .await
        .map_err(|_| Fault::from(Error::Storage))?;
    }
    for _ in 0..8 {
        let Some(tx) = mutation(&snapshot(state), &edit, auto)? else {
            return Ok(());
        };
        match state.store.write(tx).await {
            Err(Error::Conflict) => continue,
            result => return result.map(|_| ()).map_err(Into::into),
        }
    }
    Err(Error::Conflict.into())
}

pub(super) async fn edit(
    Extract(state): Extract<State>,
    Json(edit): Json<Edit>,
) -> Api<Json<Value>> {
    // The privacy panel can pause learning or remove a single memory.
    // Only the conversation handler may supply new text.
    if !matches!(
        &edit,
        Edit::Learning { .. }
            | Edit::Rule {
                id: Some(_),
                text: None,
                forget: true
            }
    ) {
        return Err(Fault::bad("Tell your assistant in chat."));
    }
    write(&state, edit, None).await?;
    Ok(view(&state))
}

pub(super) async fn set_persona(state: &State, persona: &str) -> Api<()> {
    write(
        state,
        Edit::Persona {
            persona: persona.into(),
        },
        None,
    )
    .await
}

pub(super) async fn rename(state: &State, name: &str) -> Api<()> {
    write(
        state,
        Edit::Name {
            assistant_name: name.into(),
        },
        None,
    )
    .await
}

pub(super) async fn remember(state: &State, key: &str, text: &str) -> Api<()> {
    remember_batch(state, &[(key.to_owned(), text.to_owned())])
        .await
        .map(|_| ())
}

/// Commits one or more learned preferences in a single serialized atomic batch transaction
/// (one fsync on `MEMORY.md` or one single-writer batch `Mutation` on `redb`), guaranteeing
/// zero lost writes under concurrent multi-domain updates.
pub(super) async fn remember_batch(state: &State, entries: &[(String, String)]) -> Api<usize> {
    if entries.is_empty() || !learning(state) {
        return Ok(0);
    }
    for (k, _) in entries {
        let norm_k = normalized(k);
        if norm_k.chars().count() > 128 || norm_k.chars().any(char::is_control) {
            return Err(Fault::bad("invalid preference key"));
        }
    }
    let guard = state.memory_writer.clone().lock_owned().await;
    let build_batch_tx = |db: &Document| -> Api<Option<(Mutation, usize)>> {
        if !enabled(db) {
            return Ok(None);
        }
        let old = db.get(Table::Accounts, ACCOUNT);
        let mut settings = old.cloned().unwrap_or_else(|| json!({}));
        if !settings.is_object() {
            return Err(Error::Storage.into());
        }
        let mut working = db.clone();
        let mut tx = Mutation::default();
        let mut guard_keys = HashSet::new();
        let mut applied = 0usize;
        for (raw_key, raw_text) in entries {
            let norm_key = normalized(raw_key);
            if let Some(change) =
                rule_change(&working, None, Some(raw_text), false, Some(&norm_key))?
            {
                if guard_keys.insert(change.1.clone()) {
                    tx.guards.push(Guard::Expected(
                        Table::Preferences,
                        change.1.clone(),
                        db.get(Table::Preferences, &change.1).cloned(),
                    ));
                }
                if let Some(ref val) = change.2 {
                    working.rows.insert(change.1.clone(), val.clone());
                }
                tx.changes.push(change);
                applied += 1;
            }
        }
        if applied == 0 {
            return Ok(None);
        }
        settings["memory_revision"] = json!(new_id());
        tx.guards.push(Guard::Expected(
            Table::Accounts,
            ACCOUNT.into(),
            old.cloned(),
        ));
        tx.changes
            .push(Change(Table::Accounts, ACCOUNT.into(), Some(settings)));
        Ok(Some((tx, applied)))
    };

    if let Some(file) = state.memory_file.clone() {
        let current = file.live.load_full();
        let Some((tx, count)) = build_batch_tx(&current)? else {
            return Ok(0);
        };
        tokio::task::spawn_blocking(move || {
            let _guard = guard;
            file.commit(&current, tx)
        })
        .await
        .map_err(|_| Fault::from(Error::Storage))??;
        return Ok(count);
    }

    for _ in 0..8 {
        let snap = snapshot(state);
        let Some((tx, count)) = build_batch_tx(&snap)? else {
            return Ok(0);
        };
        match state.store.write(tx).await {
            Err(Error::Conflict) => continue,
            Ok(_) => return Ok(count),
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::Conflict.into())
}

pub(super) async fn forget(state: &State, id: &str) -> Api<()> {
    write(
        state,
        Edit::Rule {
            id: Some(id.into()),
            text: None,
            forget: true,
        },
        None,
    )
    .await
}

#[cfg(test)]
mod concurrency_tests {
    use super::*;

    #[tokio::test]
    async fn concurrent_user_modeling_and_batch_preference_writes_have_zero_lost_writes() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let state = State::new(
            Store::open(dir.path().join("model_stress.redb"), 64).unwrap(),
            None,
        )
        .provider_storage(dir.path().join("provider.secret"))
        .unwrap();

        let mut writers = tokio::task::JoinSet::new();
        for i in 0..24usize {
            let st = state.clone();
            writers.spawn(async move {
                let batch = vec![
                    (
                        String::new(),
                        format!("客户分组规则 #{i}：报价前先核对毛利不低于 35%"),
                    ),
                    (
                        String::new(),
                        format!("邮件跟进偏好 #{i}：重要客户回信 24 小时内跟进"),
                    ),
                ];
                let saved = remember_batch(&st, &batch).await.unwrap();
                assert_eq!(saved, 2);
            });
        }

        let mut readers = tokio::task::JoinSet::new();
        for r in 0..64usize {
            let st = state.clone();
            readers.spawn(async move {
                let view = user_model(&st, r % 2 == 0);
                let _ = domain_rules(&st, "客户邮件与生意报价毛利", 4);
                assert!(view.care_items.len() <= 4);
            });
        }

        while let Some(res) = writers.join_next().await {
            res.expect("batch writer panicked");
        }
        while let Some(res) = readers.join_next().await {
            res.expect("lock-free reader panicked");
        }

        let all = rules(&state);
        assert_eq!(
            all.len(),
            48,
            "All 48 concurrent batch-written multi-domain rules must persist with zero lost writes"
        );
        let final_model = user_model(&state, false);
        assert!(!final_model.business_rules.is_empty());
        assert!(!final_model.mail_rules.is_empty());
        assert_eq!(final_model.care_items.len(), 4);
    }
}
