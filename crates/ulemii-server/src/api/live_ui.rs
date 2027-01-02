//! Inline Open-Intelligent-UI (`openui-lang`) validation, answer fence extraction,
//! and instant offline component synthesis for rich interactive conversation turns.
//! Inspired by OpenUI Lang 1.0: declarative reactive `$variables`, `@functions`,
//! charts, sliders, segmented controls, timelines, tables, maps, drawings, and drafts.

use super::*;

const MAX_PROGRAM_BYTES: usize = 24_000;
const MAX_STATEMENTS: usize = 160;

pub(super) const PROMPT_GUIDE: &str = r#"Inline interactive components (`show_ui`):
Whenever a user asks to compare options or prices, calculate quotes/margins/splits/loans, plan a schedule or day route, draft or follow up on an email with tone options, inspect metrics/trends, or walk through a checklist/mechanism — and they did NOT ask to build a permanent workspace app — prefer answering with `show_ui` so the conversation itself renders a live interactive component alongside your concise prose answer.
Write `program` in `openui-lang` (positional arguments, one `id = Expr` or `$state = initial` per line, `root = Col([...])` or `root = Card([...])` entry point):
- State & expressions: `$price = 128`, `$discount = 15`, `net = @Round($price * (1 - $discount / 100), 2)`, ternary `cond ? a : b`, `+ - * / == != > < >= <= && || !`.
- Layout: `Col(children, gap?)`, `Row(children, gap?, align?, justify?, wrap?)`, `Grid(children, columns?, minChildWidth?, gap?)`, `Card(children, "soft"|"outline", gap?, padding?)`, `Carousel(children, itemWidth?, gap?)`, `Box(children, direction?, gap?, padding?, bg?, radius?)`, `Divider()`, `Spacer()`, `Popover(trigger, content)`.
- Text & display: `Title(text, "sm"|"md"|"lg"|"xl"|"2xl")`, `Text(textOrInlineList, "xs"|"sm"|"md"|"lg", color?, weight?)`, `Caption(text)`, `Label(text)`, `Badge(text, "neutral"|"info"|"success"|"warning"|"danger"|"purple")`, `List(items, "bullet"|"number"|"none", timeline?)`, `ListItem(title, description?, marker?)`, `Table(columns, rows)`, `Quote(text, cite?)`, `Code(code, lang?)`.
- Interactive inputs (first arg is `$var` two-way binding): `Slider($val, min, max, step?, label?, unit?)`, `SegmentedControl($val, options)`, `RadioGroup($val, options, label?, "pills"|"cards"|"list")`, `Checkbox($checked, label, lineThrough?)`, `Input($val, label?, "text"|"number", placeholder?)`, `TextArea($val, label?, placeholder?, rows?)`, `Select($val, options, label?)`, `DatePicker($val, label?)`, `Timer($seconds, label?)`, `Button(label, action?, "solid"|"soft"|"outline"|"ghost", color?, size?, icon?)`, `IconButton(icon, action, label?)`, `Pressable(children, action, selected?, padding?, bg?, radius?)`, `Form(children)`.
- Media, charts, maps & drawings: `Chart("bar"|"line"|"area"|"donut"|"pie"|"scatter", dataRows, xKey?, seriesKeys?)`, `Map(markers, route?, $selected?, height?)` with `MapMarker(label, lat, lng, category?, icon?)`, `SearchImage(query, aspectRatio?, radius?)`, `Svg(shapes, viewBox, label?, width?, height?)` (`Circle`, `Rect`, `Line`, `Path`, `Polygon`, `SvgText`, `G`), `Flashcard(front, back, hint?)`, `Celebration(whenBool)`.
- Functions & actions: `@Round`, `@Floor`, `@Ceil`, `@Abs`, `@Clamp`, `@Min`, `@Max`, `@Sum`, `@Avg`, `@Count`, `@Percent`, `@Payment`, `@Allocate`, `@Format`, `@Join`, `@Default`, `@Plural`, `@Includes`, `@Toggle`, `@Filter`, `@Sort`, `@Top`, `@GroupBy`, `@Range`, `@Each(list, "item", expr)`; actions `@Set($var, val)`, `@Reset($v1, ...)`, `@CopyToClipboard(text)`, `@ToAssistant(prompt)`, `@OpenUrl(httpsUrl)`.
Never expose raw `openui-lang` syntax or technical jargon in `answer`; keep `answer` natural, warm, and concise in the user's language."#;

pub(super) fn tool_definition() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "show_ui",
            "description": "Render an instant interactive UI component inline inside this conversation reply (charts, reactive sliders & calculators, segmented switchers, price/margin comparisons, editable email drafts, route maps, timelines, tables, SVG diagrams, flashcards, or checklists) without creating a separate workspace app.",
            "parameters": {
                "type": "object",
                "properties": {
                    "answer": {
                        "type": "string",
                        "description": "Warm, concise plain-text explanation in the user's language shown above the interactive component."
                    },
                    "title": {
                        "type": "string",
                        "description": "Optional short human-friendly header for the inline interactive card."
                    },
                    "program": {
                        "type": "string",
                        "description": "Declarative openui-lang program defining `root = ...`, optional `$state = ...` reactive variables, and interactive components."
                    }
                },
                "required": ["answer", "program"],
                "additionalProperties": false
            }
        }
    })
}

pub(super) fn validate_program(raw: &str) -> Result<String, &'static str> {
    let trimmed = strip_outer_fence(raw).trim();
    if trimmed.is_empty() || trimmed.len() > MAX_PROGRAM_BYTES {
        return Err("Inline UI program empty or oversized");
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("javascript:")
        || lower.contains("vbscript:")
        || lower.contains("<script")
        || lower.contains("onerror=")
        || lower.contains("onload=")
    {
        return Err("Unsafe inline UI script content");
    }

    let mut has_root = false;
    let mut statements = 0usize;
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut brace_depth = 0i32;
    let mut in_str = false;
    let mut esc = false;

    for ch in trimmed.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' => paren_depth += 1,
            ')' => {
                paren_depth -= 1;
                if paren_depth < 0 {
                    return Err("Unbalanced parentheses in inline UI program");
                }
            }
            '[' => bracket_depth += 1,
            ']' => {
                bracket_depth -= 1;
                if bracket_depth < 0 {
                    return Err("Unbalanced brackets in inline UI program");
                }
            }
            '{' => brace_depth += 1,
            '}' => {
                brace_depth -= 1;
                if brace_depth < 0 {
                    return Err("Unbalanced braces in inline UI program");
                }
            }
            _ => {}
        }
    }
    if in_str || paren_depth != 0 || bracket_depth != 0 || brace_depth != 0 {
        return Err("Unclosed string or delimiter in inline UI program");
    }

    for line in trimmed.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("//") || l.starts_with('#') {
            continue;
        }
        statements += 1;
        if statements > MAX_STATEMENTS {
            return Err("Too many statements in inline UI program");
        }
        if let Some((lhs, rhs)) = l.split_once('=')
            && !rhs.starts_with('=')
        {
            let ident = lhs.trim();
            if ident == "root" {
                has_root = true;
            }
        }
    }
    if !has_root {
        return Err("Inline UI program must define `root = ...`");
    }
    Ok(trimmed.to_owned())
}

fn strip_outer_fence(raw: &str) -> &str {
    let t = raw.trim();
    if let Some(rest) = t
        .strip_prefix("```openui-lang")
        .or_else(|| t.strip_prefix("```openui"))
        .or_else(|| t.strip_prefix("```oui"))
        .or_else(|| t.strip_prefix("```ui"))
        .or_else(|| t.strip_prefix("```"))
        && let Some(inner) = rest.trim_end().strip_suffix("```")
    {
        return inner.trim();
    }
    t
}

pub(super) fn validate_tool_args(args: &Value) -> Result<(String, Value), &'static str> {
    let answer = args["answer"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 24_000)
        .ok_or("Missing answer text")?;
    let program = args["program"]
        .as_str()
        .ok_or("Missing openui-lang program")
        .and_then(validate_program)?;
    let title = args["title"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 160);
    let mut ui = json!({
        "format": "openui-lang",
        "program": program,
    });
    if let Some(t) = title {
        ui["title"] = json!(t);
    }
    Ok((answer.to_owned(), ui))
}

/// Extracts an embedded ```` ```openui ... ``` ```` block from a text reply if present,
/// returning clean user-facing prose (with zero raw DSL syntax) plus the validated `ui` object.
pub(super) fn extract_from_answer(answer: &str) -> (String, Option<Value>) {
    for tag in ["```openui-lang", "```openui", "```oui"] {
        if let Some(start) = answer.find(tag) {
            let after_tag = &answer[start + tag.len()..];
            if let Some(end_rel) = after_tag.find("```") {
                let code = &after_tag[..end_rel];
                let before = answer[..start].trim();
                let after = after_tag[end_rel + 3..].trim();
                let mut prose = String::new();
                if !before.is_empty() {
                    prose.push_str(before);
                }
                if !after.is_empty() {
                    if !prose.is_empty() {
                        prose.push_str("\n\n");
                    }
                    prose.push_str(after);
                }
                if let Ok(valid) = validate_program(code) {
                    if prose.is_empty() {
                        prose = "已为你准备好可直接调节的互动视图：".into();
                    }
                    return (
                        prose,
                        Some(json!({
                            "format": "openui-lang",
                            "program": valid,
                        })),
                    );
                }
            }
        }
    }
    (answer.to_owned(), None)
}

/// Synthesizes an instant local Open-Intelligent-UI interactive card for common
/// user intents (business quote/margin, email follow-up draft, coffee/deal comparison,
/// or day route/timeline) when offline or using the on-device fallback.
pub(super) fn synthesize_contextual_ui(state: &State, prompt: &str, en: bool) -> Option<Value> {
    let lower = prompt.to_lowercase();
    let has = |kws: &[&str]| kws.iter().any(|k| lower.contains(k));

    if has(&[
        "毛利", "报价", "利润", "成本", "折扣", "生意", "回款", "账期", "quote", "margin",
        "pricing", "profit",
    ]) {
        let program = if en {
            r#"root = Card([head, kpis, sliders, chart, actions], "soft", 4, 5)
$unitPrice = 168
$unitCost = 96
$qty = 200
$discount = 5
netPrice = @Round($unitPrice * (1 - $discount / 100), 2)
revenue = @Round(netPrice * $qty, 0)
profit = @Round((netPrice - $unitCost) * $qty, 0)
margin = netPrice > 0 ? @Round((netPrice - $unitCost) / netPrice * 100, 1) : 0
head = Row([Col([Title("Quote & Margin Simulator", "md"), Caption("Drag price, discount, or volume to stress-test your deal bottom line")], 1), Spacer(), Badge(margin >= 35 ? "Healthy margin" : "Watch floor", margin >= 35 ? "success" : "warning")], 3)
kpis = Grid([Card([Caption("Net unit price"), Title("$" + netPrice, "xl")]), Card([Caption("Gross margin"), Title(margin + "%", "xl")]), Card([Caption("Total profit"), Title("$" + profit, "xl")])], 3, 130, 3)
sliders = Grid([Slider($unitPrice, 40, 500, 2, "Quoted unit price", "$"), Slider($unitCost, 20, 350, 2, "Unit landed cost", "$"), Slider($discount, 0, 30, 1, "Client discount", "%"), Slider($qty, 20, 2000, 20, "Order quantity", " pcs")], 2, 200, 4)
chart = Chart("bar", [{item: "Total Cost", amount: $unitCost * $qty}, {item: "Net Revenue", amount: revenue}, {item: "Net Profit", amount: profit}], "item", ["amount"])
actions = Row([Button("Copy quote summary", @CopyToClipboard("Quote $" + netPrice + " × " + $qty + " pcs | Gross margin " + margin + "% | Profit $" + profit), "soft", null, "sm", "copy"), Button("Draft client reply", @ToAssistant("Draft a tactful quote email at $" + netPrice + " per unit for " + $qty + " pcs"), "solid", "primary", "sm", "mail")], 2, null, null, true)"#
        } else {
            r#"root = Card([head, kpis, sliders, chart, actions], "soft", 4, 5)
$unitPrice = 168
$unitCost = 96
$qty = 200
$discount = 5
netPrice = @Round($unitPrice * (1 - $discount / 100), 1)
revenue = @Round(netPrice * $qty, 0)
profit = @Round((netPrice - $unitCost) * $qty, 0)
margin = netPrice > 0 ? @Round((netPrice - $unitCost) / netPrice * 100, 1) : 0
head = Row([Col([Title("报价与毛利即时测算", "md"), Caption("拖动单价、让利幅度或起订量，实时核对这单生意的利润空间")], 1), Spacer(), Badge(margin >= 35 ? "守住毛利线" : "留意利润偏薄", margin >= 35 ? "success" : "warning")], 3)
kpis = Grid([Card([Caption("折后单价"), Title("¥" + netPrice, "xl")]), Card([Caption("预计毛利率"), Title(margin + "%", "xl")]), Card([Caption("整单毛利"), Title("¥" + profit, "xl")])], 3, 120, 3)
sliders = Grid([Slider($unitPrice, 40, 500, 2, "对外报价", "元"), Slider($unitCost, 20, 350, 2, "综合成本", "元"), Slider($discount, 0, 30, 1, "让利折扣", "%"), Slider($qty, 20, 2000, 20, "订单数量", "件")], 2, 190, 4)
chart = Chart("bar", [{label: "总成本", value: $unitCost * $qty}, {label: "折后营收", value: revenue}, {label: "到手毛利", value: profit}], "label", ["value"])
actions = Row([Button("复制测算摘要", @CopyToClipboard("折后单价 ¥" + netPrice + " × " + $qty + "件，毛利率 " + margin + "%，预计毛利 ¥" + profit), "soft", null, "sm", "copy"), Button("按此报价拟客户回信", @ToAssistant("按单价 ¥" + netPrice + "、起订量 " + $qty + " 件帮我拟一封得体干练的客户报价跟进邮件"), "solid", "primary", "sm", "mail")], 2, null, null, true)"#
        };
        return validate_program(program)
            .ok()
            .map(|p| json!({"format": "openui-lang", "program": p}));
    }

    if has(&[
        "邮件",
        "回信",
        "跟进",
        "催款",
        "客户沟通",
        "草稿",
        "email",
        "follow up",
        "follow-up",
        "inbox",
        "reply to",
    ]) {
        let program = if en {
            r#"root = Card([head, toneBar, preview, checklist, actions], "soft", 4, 5)
$tone = "Warm & crisp"
$attach = true
$deadline = true
bodyText = $tone == "Warm & crisp" ? "Hi — wanted to follow up warmly on the proposal we sent over. Everything on our side is lined up; let me know if any detail needs adjusting so we can lock the schedule for you this week." : ($tone == "Firm close" ? "Hi — checking in on the pending sign-off so we can hold your production slot and pricing window through Friday. Please share a quick confirmation when convenient." : "Hi — just a quick note to make sure our last message landed safely. Happy to hop on a 5-minute call anytime.")
head = Row([Col([Title("Follow-up Draft Studio", "md"), Caption("Switch tone and verify commitments before sending")], 1), Spacer(), Badge("Draft only", "info")], 3)
toneBar = SegmentedControl($tone, ["Warm & crisp", "Gentle nudge", "Firm close"])
preview = Card([Text(bodyText, "sm")], "outline", 2, 4)
checklist = Col([Checkbox($attach, "Attachment & quoted figures double-checked", true), Checkbox($deadline, "Clear next step & response date included", true)], 2)
actions = Row([Button("Copy draft", @CopyToClipboard(bodyText), "soft", null, "sm", "copy"), Button("Tailor to specific client", @ToAssistant("Polish this follow-up email in a " + $tone + " tone: " + bodyText), "solid", "primary", "sm", "send")], 2, null, null, true)"#
        } else {
            r#"root = Card([head, toneBar, preview, checks, actions], "soft", 4, 5)
$tone = "温和干练"
$checkQuote = true
$checkNext = true
draft = $tone == "温和干练" ? "您好，顺手跟进一下咱们上次沟通的方案进展。我这边把排期和细节都先替您留好了，您看哪天方便确认一下，我们好第一时间为您推进落地。" : ($tone == "推进拍板" ? "您好，跟您确认一下本单的最终核对意见。目前原料与档期窗口为您保留到本周五，如无其他调整我们即可按约定时点启动。" : "您好，担心前封邮件淹没在收件箱里，简短跟您打个招呼。有任何需要补充测算的地方随时告诉我。")
head = Row([Col([Title("邮件跟进即时草稿台", "md"), Caption("一键切换语气分寸，发信前顺手核对关键承诺")], 1), Spacer(), Badge("确认后再发", "info")], 3)
toneBar = SegmentedControl($tone, ["温和干练", "礼貌轻催", "推进拍板"])
preview = Card([Text(draft, "sm")], "outline", 2, 4)
checks = Col([Checkbox($checkQuote, "已核对正文数字与承诺附件一致", true), Checkbox($checkNext, "已写明下一步确认时间点", true)], 2)
actions = Row([Button("复制这版措辞", @CopyToClipboard(draft), "soft", null, "sm", "copy"), Button("结合具体客户背景细化", @ToAssistant("请按「" + $tone + "」的语气帮我细化这封跟进邮件：" + draft), "solid", "primary", "sm", "mail")], 2, null, null, true)"#
        };
        return validate_program(program)
            .ok()
            .map(|p| json!({"format": "openui-lang", "program": p}));
    }

    if has(&[
        "咖啡",
        "拿铁",
        "美式",
        "瑞幸",
        "库迪",
        "省钱",
        "比价",
        "哪家更便宜",
        "哪一家咖啡",
        "coffee",
        "latte",
        "coupon",
    ]) {
        let coffee_pref = memory::domain_rules(state, "咖啡 拿铁 美式 少冰 无糖 coffee", 1)
            .into_iter()
            .next()
            .unwrap_or_else(|| {
                if en {
                    "Iced Coconut Latte (less ice, unsweetened)".into()
                } else {
                    "生椰拿铁（少冰不另外加糖）".into()
                }
            })
            .replace('"', "'");
        let program = if en {
            format!(
                r#"root = Card([head, cupsRow, chart, table, actions], "soft", 4, 5)
$cups = 1
$pickup = "Self-pickup"
cotti = @Round((8.8 + ($pickup == "Delivery" ? 3.5 : 0)) * $cups, 1)
luckin = @Round((9.9 + ($pickup == "Delivery" ? 4.0 : 0)) * $cups, 1)
groupbuy = @Round((9.5 + ($pickup == "Delivery" ? 3.0 : 0)) * $cups, 1)
head = Row([Col([Title("Coffee Net-Coupon Comparison", "md"), Caption("Matched to: {coffee_pref}")], 1), Spacer(), SegmentedControl($pickup, ["Self-pickup", "Delivery"])], 3, null, null, true)
cupsRow = Slider($cups, 1, 8, 1, "Cups", " cup")
chart = Chart("bar", [{{shop: "Cotti Coupon", price: cotti}}, {{shop: "Dianping Voucher", price: groupbuy}}, {{shop: "Luckin Voucher", price: luckin}}], "shop", ["price"])
table = Table(["Channel", "Net Total", "Notes"], [["Cotti App", "¥" + cotti, "Lowest single-cup voucher"], ["Meituan / Dianping", "¥" + groupbuy, "Stackable store voucher"], ["Luckin App", "¥" + luckin, "Weekly 9.9 pass"]])
actions = Row([Button("Copy best option", @CopyToClipboard("Best coffee deal (" + $pickup + " × " + $cups + "): ¥" + @Min([cotti, groupbuy, luckin])), "soft", null, "sm", "copy")], 2)"#
            )
        } else {
            format!(
                r#"root = Card([head, cupsRow, chart, table, actions], "soft", 4, 5)
$cups = 1
$mode = "到店自取"
cotti = @Round((8.8 + ($mode == "外卖送到手" ? 3.5 : 0)) * $cups, 1)
groupbuy = @Round((9.5 + ($mode == "外卖送到手" ? 3.0 : 0)) * $cups, 1)
luckin = @Round((9.9 + ($mode == "外卖送到手" ? 4.0 : 0)) * $cups, 1)
head = Row([Col([Title("咖啡券后到手价即时对比", "md"), Caption("已按你的偏好匹配：{coffee_pref}")], 1), Spacer(), SegmentedControl($mode, ["到店自取", "外卖送到手"])], 3, null, null, true)
cupsRow = Slider($cups, 1, 8, 1, "杯数测算", "杯")
chart = Chart("bar", [{{shop: "库迪券后", price: cotti}}, {{shop: "团购代金券", price: groupbuy}}, {{shop: "瑞幸店庆券", price: luckin}}], "shop", ["price"])
table = Table(["渠道", "到手总价", "省钱要点"], [["库迪小程序", "¥" + cotti, "全场券直减无需凑单"], ["美团 / 点评团购", "¥" + groupbuy, "可提前囤券随时退"], ["瑞幸小程序", "¥" + luckin, "门店密、出餐最快"]])
actions = Row([Button("复制最省方案", @CopyToClipboard("今日咖啡最低到手 ¥" + @Min([cotti, groupbuy, luckin]) + "（" + $mode + " " + $cups + "杯）"), "soft", null, "sm", "copy")], 2)"#
            )
        };
        return validate_program(&program)
            .ok()
            .map(|p| json!({"format": "openui-lang", "program": p}));
    }

    if has(&[
        "行程",
        "一日游",
        "路线",
        "攻略",
        "怎么逛",
        "itinerary",
        "day in ",
        "sightseeing",
        "route",
    ]) {
        let program = if en {
            r#"root = Card([head, map, timeline, actions], "soft", 4, 5)
$selected = "Morning Waterfront"
$pace = "Relaxed"
head = Row([Col([Title("Interactive Day Route", "md"), Caption("Tap a stop on the map or switch pace")], 1), Spacer(), SegmentedControl($pace, ["Relaxed", "Packed"])], 3, null, null, true)
map = Map([MapMarker("Morning Waterfront", 31.240, 121.490, "Morning", "1"), MapMarker("Old Quarter Lunch", 31.224, 121.448, "Noon", "2"), MapMarker("Riverside Sunset", 31.216, 121.458, "Evening", "3")], true, $selected, 200)
timeline = List([ListItem("Morning Waterfront", $pace == "Relaxed" ? "Slow river walk & specialty coffee before crowds arrive." : "Early architectural walk + gallery stop.", "09:30"), ListItem("Old Quarter Lunch", "Tree-lined lanes, local bistro lunch & independent bookshop.", "12:30"), ListItem("Riverside Sunset", "Golden-hour promenade & relaxed dinner view.", "17:30")], "none", true)
actions = Row([Button("Tailor stops", @ToAssistant("Customize this day route around " + $selected + " in a " + $pace + " pace"), "solid", "primary", "sm", "map-pin")], 2)"#
        } else {
            r#"root = Card([head, map, timeline, actions], "soft", 4, 5)
$selected = "江畔早咖漫步"
$pace = "松弛慢逛"
head = Row([Col([Title("一日路线与时间轴预览", "md"), Caption("点击站点查看动线，随时切换游玩节奏")], 1), Spacer(), SegmentedControl($pace, ["松弛慢逛", "充实打卡"])], 3, null, null, true)
map = Map([MapMarker("江畔早咖漫步", 31.240, 121.490, "上午", "1"), MapMarker("街区地道午饭", 31.224, 121.448, "中午", "2"), MapMarker("落日观景收尾", 31.216, 121.458, "傍晚", "3")], true, $selected, 200)
timeline = List([ListItem("江畔早咖漫步", $pace == "松弛慢逛" ? "避开人流喝杯手冲，顺着江风散步拍照。" : "早起打卡地标机位，顺路逛完旁边的美术馆。", "09:30"), ListItem("街区地道午饭", "梧桐树影下的口碑小馆，饭后逛独立小店歇脚。", "12:30"), ListItem("落日观景收尾", "傍晚看夕阳亮灯，不赶路吃一顿舒服晚餐。", "17:30")], "none", true)
actions = Row([Button("按当前节奏细化", @ToAssistant("请围绕「" + $selected + "」按" + $pace + "节奏帮我细化具体店铺与交通动线"), "solid", "primary", "sm", "map-pin")], 2)"#
        };
        return validate_program(program)
            .ok()
            .map(|p| json!({"format": "openui-lang", "program": p}));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_openui_programs_and_strips_raw_fences_from_answers() {
        let valid = r#"root = Card([Title("Quote", "md"), Slider($p, 10, 200, 5, "Price", "$")])
$p = 80"#;
        assert!(validate_program(valid).is_ok());
        assert!(validate_program("Title(\"No root\")").is_err());
        assert!(validate_program("root = Link(\"Bad\", \"javascript:alert(1)\")").is_err());
        assert!(validate_program("root = Card([Title(\"Unclosed\")").is_err());

        let reply = format!(
            "帮你把报价拉了一个即时测算器：\n\n```openui\n{valid}\n```\n\n你可以直接拖动单价看毛利。"
        );
        let (prose, ui) = extract_from_answer(&reply);
        assert!(!prose.contains("```"));
        assert!(!prose.contains("Slider("));
        assert!(prose.contains("即时测算器"));
        assert_eq!(ui.unwrap()["format"], "openui-lang");
    }
}
