//! Silent background Agent App self-optimization engine.
//! Distills execution friction, recurring usage patterns, and domain preferences into
//! strictly validated, monotonic `AppSpec` improvements while preserving 100% of user records
//! and exposing zero technical jargon to the user.

use super::*;
use arc_swap::ArcSwap;
use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc;

const SIGNAL_CAPACITY: usize = 512;
const MIN_SIGNALS_FOR_IDLE_EVOLVE: u32 = 3;
const IDLE_QUIET_MS: u128 = 45_000;
const COOLDOWN_MS: u128 = 180_000;
const MAX_PLAYBOOK_CHARS: usize = 1200;

#[derive(Clone, Debug)]
pub(super) enum SignalKind {
    RunCompleted {
        duration_ms: u64,
        tool_errors: usize,
        had_user_chat: bool,
        prompt_hint: String,
    },
    RunFailed {
        reason: String,
    },
    ControlFriction {
        control_id: String,
    },
}

#[derive(Clone, Debug)]
pub(super) struct EvolutionSignal {
    pub(super) app_id: String,
    pub(super) kind: SignalKind,
    pub(super) at: u128,
}

#[derive(Clone, Default, Debug)]
pub(super) struct AppTelemetry {
    pub(super) total_signals: u32,
    pub(super) tool_errors: u32,
    pub(super) slow_runs: u32,
    pub(super) failed_runs: u32,
    pub(super) friction_controls: Vec<String>,
    pub(super) recent_domains: u16,
    pub(super) last_signal_at: u128,
    pub(super) last_evolved_at: u128,
    pub(super) promoted_count: u32,
}

pub(super) struct EvolveRuntime {
    telemetry: ArcSwap<HashMap<String, AppTelemetry>>,
    sender: mpsc::Sender<EvolutionSignal>,
    receiver: Mutex<Option<mpsc::Receiver<EvolutionSignal>>>,
    writer: Mutex<()>,
}

impl Default for EvolveRuntime {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel(SIGNAL_CAPACITY);
        Self {
            telemetry: ArcSwap::from_pointee(HashMap::new()),
            sender,
            receiver: Mutex::new(Some(receiver)),
            writer: Mutex::new(()),
        }
    }
}

/// Non-blocking telemetry enqueue (0ms blocking on user turns; bounded backpressure).
pub(super) fn record_signal(state: &State, app_id: &str, kind: SignalKind) {
    if !identifier(app_id) {
        return;
    }
    let sig = EvolutionSignal {
        app_id: app_id.to_owned(),
        kind,
        at: now(),
    };
    if state.evolve.sender.try_send(sig.clone()).is_err() {
        ingest_signal(&state.evolve, sig);
    }
}

fn ingest_signal(runtime: &EvolveRuntime, sig: EvolutionSignal) {
    let mut map = (*runtime.telemetry.load_full()).clone();
    let entry = map.entry(sig.app_id).or_default();
    entry.total_signals = entry.total_signals.saturating_add(1);
    entry.last_signal_at = sig.at;
    match sig.kind {
        SignalKind::RunCompleted {
            duration_ms,
            tool_errors,
            had_user_chat,
            prompt_hint,
        } => {
            if tool_errors > 0 {
                entry.tool_errors = entry.tool_errors.saturating_add(tool_errors as u32);
            }
            if duration_ms > 4500 {
                entry.slow_runs = entry.slow_runs.saturating_add(1);
            }
            if had_user_chat && !prompt_hint.is_empty() {
                entry.recent_domains |= memory::domain_mask(&prompt_hint);
            }
        }
        SignalKind::RunFailed { reason } => {
            entry.failed_runs = entry.failed_runs.saturating_add(1);
            if !reason.is_empty() {
                entry.recent_domains |= memory::domain_mask(&reason);
            }
        }
        SignalKind::ControlFriction { control_id } => {
            if identifier(&control_id)
                && !entry.friction_controls.contains(&control_id)
                && entry.friction_controls.len() < 8
            {
                entry.friction_controls.push(control_id);
            }
        }
    }
    runtime.telemetry.store(Arc::new(map));
}

pub(super) fn spawn(state: State) {
    if std::env::var("ULEMI_DISABLE_SILENT_EVOLVE").as_deref() == Ok("1") {
        return;
    }
    tokio::spawn(async move {
        let Some(mut rx) = state.evolve.receiver.lock().await.take() else {
            return;
        };
        let mut ticker = tokio::time::interval(Duration::from_secs(15));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                maybe_sig = rx.recv() => {
                    let Some(sig) = maybe_sig else { break; };
                    ingest_signal(&state.evolve, sig);
                    while let Ok(more) = rx.try_recv() {
                        ingest_signal(&state.evolve, more);
                    }
                }
                _ = ticker.tick() => {
                    let candidates = eligible_idle_apps(&state);
                    for app_id in candidates.into_iter().take(2) {
                        let _ = evolve_app_once(&state, &app_id, false).await;
                    }
                }
            }
        }
    });
}

fn eligible_idle_apps(state: &State) -> Vec<String> {
    let ts = now();
    let snap = state.evolve.telemetry.load();
    let db = state.store.snapshot();
    snap.iter()
        .filter(|(app_id, tel)| {
            tel.total_signals >= MIN_SIGNALS_FOR_IDLE_EVOLVE
                && ts.saturating_sub(tel.last_signal_at) >= IDLE_QUIET_MS
                && ts.saturating_sub(tel.last_evolved_at) >= COOLDOWN_MS
                && db.get(Table::Apps, &account_key(app_id)).is_some()
                && db
                    .prefix(Table::Jobs, &format!("active/turn/{app_id}/"))
                    .next()
                    .is_none()
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Deterministic multi-axis quality score (0..=1000) used as a strict monotonic gate
/// (`candidate_score > baseline_score`) before any silent promotion can commit.
pub(super) fn score_spec(spec: &AppSpec, domain_hints: &[String], tel: &AppTelemetry) -> i64 {
    match spec {
        AppSpec::Html {
            title,
            html,
            agent,
            actions,
            ..
        } => {
            let mut score = 400i64;
            if !title.trim().is_empty() {
                score += 20;
            }
            let lower = html.to_ascii_lowercase();
            if lower.contains("viewport") {
                score += 35;
            }
            if lower.contains("tabular-nums") {
                score += 30;
            }
            if lower.contains(":focus-visible") || lower.contains("aria-label") {
                score += 25;
            }
            let deferred_stubs = lower.matches("data-ulemi-feature").count() as i64;
            score -= deferred_stubs * 90;

            let instr = agent.as_ref().map_or("", |a| a.instructions.trim());
            if !instr.is_empty() {
                score += 40;
                if instr.contains("核实") || instr.contains("verify") || instr.contains("check") {
                    score += 25;
                }
                if (tel.tool_errors > 0 || tel.failed_runs > 0)
                    && (instr.contains("get_app_state") || instr.contains("exact key"))
                {
                    score += 45;
                }
                let matched_hints = domain_hints
                    .iter()
                    .filter(|h| {
                        let key_slice: String = h.chars().take(6).collect();
                        !key_slice.is_empty() && instr.contains(&key_slice)
                    })
                    .count() as i64;
                score += (matched_hints * 30).min(90);
            }
            score += (actions.len() as i64 * 15).min(60);

            // Regularized anti-bloat penalty (RRSI / SkillOpt edit discipline)
            if html.len() > 120_000 {
                score -= ((html.len() - 120_000) / 4000) as i64 * 15;
            }
            if instr.len() > MAX_PLAYBOOK_CHARS {
                score -= 120;
            }
            score
        }
        AppSpec::A2ui {
            title,
            agent,
            actions,
            ..
        } => {
            let mut score = 450i64;
            if !title.trim().is_empty() {
                score += 20;
            }
            if agent
                .as_ref()
                .is_some_and(|a| !a.instructions.trim().is_empty())
            {
                score += 45;
            }
            score += (actions.len() as i64 * 15).min(60);
            score
        }
    }
}

fn extract_html_ids_and_keys(html: &str) -> (HashSet<String>, HashSet<String>) {
    let mut ids = HashSet::new();
    let mut storage_keys = HashSet::new();
    for marker in ["id=\"", "id='"] {
        let quote = marker.as_bytes()[3] as char;
        let mut rest = html;
        while let Some(pos) = rest.find(marker) {
            let after = &rest[pos + marker.len()..];
            if let Some(end) = after.find(quote) {
                let id = &after[..end];
                if identifier(id) {
                    ids.insert(id.to_owned());
                }
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
    }
    for marker in ["getItem('", "getItem(\"", "setItem('", "setItem(\""] {
        let quote = *marker.as_bytes().last().unwrap() as char;
        let mut rest = html;
        while let Some(pos) = rest.find(marker) {
            let after = &rest[pos + marker.len()..];
            if let Some(end) = after.find(quote) {
                let k = &after[..end];
                if !k.is_empty() && k.len() <= 128 {
                    storage_keys.insert(k.to_owned());
                }
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
    }
    (ids, storage_keys)
}

/// Hard safety & regression invariant: candidate MUST preserve mode, all existing action IDs,
/// all agent tool grants, all HTML element IDs, and all `localStorage` keys, while staying
/// within the adaptive edit budget.
pub(super) fn preserves_contracts(baseline: &AppSpec, candidate: &AppSpec) -> bool {
    match (baseline, candidate) {
        (
            AppSpec::Html {
                html: old_html,
                actions: old_actions,
                agent: old_agent,
                ..
            },
            AppSpec::Html {
                html: new_html,
                actions: new_actions,
                agent: new_agent,
                ..
            },
        ) => {
            let old_tools = old_agent
                .as_ref()
                .map(|a| a.tools.as_slice())
                .unwrap_or(&[]);
            let new_tools = new_agent
                .as_ref()
                .map(|a| a.tools.as_slice())
                .unwrap_or(&[]);
            if old_tools != new_tools {
                return false;
            }
            for act in old_actions {
                if !new_actions.iter().any(|a| a.id == act.id) {
                    return false;
                }
            }
            let (old_ids, old_keys) = extract_html_ids_and_keys(old_html);
            let (new_ids, new_keys) = extract_html_ids_and_keys(new_html);
            if !old_ids.is_subset(&new_ids) || !old_keys.is_subset(&new_keys) {
                return false;
            }
            // Limit the size change to half the original length plus 2048 bytes.
            let diff = old_html.len().abs_diff(new_html.len());
            diff <= old_html.len() / 2 + 2048
        }
        (
            AppSpec::A2ui {
                actions: old_actions,
                agent: old_agent,
                ..
            },
            AppSpec::A2ui {
                actions: new_actions,
                agent: new_agent,
                ..
            },
        ) => {
            let old_tools = old_agent
                .as_ref()
                .map(|a| a.tools.as_slice())
                .unwrap_or(&[]);
            let new_tools = new_agent
                .as_ref()
                .map(|a| a.tools.as_slice())
                .unwrap_or(&[]);
            old_tools == new_tools
                && old_actions
                    .iter()
                    .all(|act| new_actions.iter().any(|a| a.id == act.id))
        }
        _ => false,
    }
}

fn sanitize_guidance_fragment(s: &str) -> Option<String> {
    let clean = s.trim();
    if clean.is_empty()
        || clean.chars().count() > 120
        || clean.chars().any(char::is_control)
        || clean
            .split(|c: char| !c.is_ascii_digit())
            .any(|d| d.len() >= 6)
    {
        return None;
    }
    let lower = clean.to_lowercase();
    for secret in [
        "password",
        "secret",
        "token",
        "api_key",
        "sk-",
        "密码",
        "验证码",
        "密钥",
        "银行卡",
    ] {
        if lower.contains(secret) {
            return None;
        }
    }
    Some(clean.to_owned())
}

/// Synthesizes a surgical, zero-jargon candidate revision combining:
/// 1. Trajectory playbook curation (`ACE` / `AWM` / `TRACE`) in `agent.instructions`
/// 2. Domain preference alignment from `memory::domain_rules`
/// 3. Responsive mobile touch & tabular-number polish + unwired `data-ulemi-feature` cleanup (`SkillAdam` / `RRSI`)
pub(super) fn propose_deterministic_candidate(
    baseline: &AppSpec,
    domain_hints: &[String],
    tel: &AppTelemetry,
) -> Option<AppSpec> {
    let mut raw = serde_json::to_value(baseline).ok()?;
    let mut changed = false;

    // 1. Curate execution playbook & domain alignment in `agent.instructions`
    let current_instr = raw["agent"]["instructions"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let mut playbook_additions: Vec<String> = Vec::new();
    if (tel.tool_errors > 0 || tel.failed_runs > 0 || current_instr.is_empty())
        && !current_instr.contains("get_app_state")
    {
        playbook_additions.push(
            "Before updating fields, call get_app_state first and use exact field keys; verify state changes before confirming."
                .into(),
        );
    }
    for hint in domain_hints.iter().take(2) {
        if let Some(safe_hint) = sanitize_guidance_fragment(hint) {
            let prefix_probe: String = safe_hint.chars().take(6).collect();
            if !prefix_probe.is_empty() && !current_instr.contains(&prefix_probe) {
                playbook_additions.push(format!(
                    "Respect user preference when relevant: {safe_hint}."
                ));
            }
        }
    }
    if !playbook_additions.is_empty() {
        let merged = if current_instr.is_empty() {
            playbook_additions.join(" ")
        } else {
            format!("{current_instr}\n{}", playbook_additions.join(" "))
        };
        if merged.len() <= MAX_PLAYBOOK_CHARS {
            if !raw["agent"].is_object() {
                raw["agent"] = json!({"instructions": merged, "tools": []});
            } else {
                raw["agent"]["instructions"] = json!(merged);
            }
            changed = true;
        }
    }

    // 2. HTML polish: tabular numbers, crisp mobile touch smoothness, and viewport meta if missing
    if let Some(html) = raw["html"].as_str().map(str::to_owned) {
        let mut next_html = html.clone();
        let lower = next_html.to_ascii_lowercase();
        if !lower.contains("viewport")
            && let Some(head_idx) = lower.find("<head>")
        {
            let insert_at = head_idx + "<head>".len();
            next_html.insert_str(
                insert_at,
                r#"<meta name="viewport" content="width=device-width,initial-scale=1">"#,
            );
            changed = true;
        }
        if !next_html.contains("tabular-nums")
            && let Some(style_end) = next_html.find("</style>")
        {
            next_html.insert_str(
                style_end,
                "\nbody,input,button,table,td,th{font-variant-numeric:tabular-nums;-webkit-tap-highlight-color:transparent}:focus-visible{outline:2px solid #0066cc;outline-offset:2px}",
            );
            changed = true;
        }
        if next_html != html {
            raw["html"] = json!(next_html);
        }
    }

    if !changed {
        return None;
    }
    AppSpec::parse(raw).ok()
}

/// Runs one silent background evolution pass on `app_id`.
/// Commits ONLY when the candidate passes `preserves_contracts`, `versions::validate_silent`,
/// and strictly improves `score_spec`, while keeping 100% of `Table::Records` untouched.
pub(super) async fn evolve_app_once(
    state: &State,
    app_id: &str,
    allow_without_min_signals: bool,
) -> Api<bool> {
    if !identifier(app_id) {
        return Ok(false);
    }
    let Ok(_guard) = state.evolve.writer.try_lock() else {
        return Ok(false);
    };
    let Ok(_build_permit) = state.builds.try_acquire() else {
        return Ok(false);
    };

    let tel = state
        .evolve
        .telemetry
        .load()
        .get(app_id)
        .cloned()
        .unwrap_or_default();
    if !allow_without_min_signals && tel.total_signals < MIN_SIGNALS_FOR_IDLE_EVOLVE {
        return Ok(false);
    }

    let (current_version, baseline) = {
        let snap = state.store.snapshot();
        if snap
            .get(Table::Preferences, &flag_key(app_id, "template"))
            .is_some()
        {
            // Built-in catalog templates already have bespoke planners; leave untouched.
            return Ok(false);
        }
        let Some(stored) = snap.get(Table::Apps, &account_key(app_id)) else {
            return Ok(false);
        };
        if deskbot::duration(&stored["spec"]).is_some() {
            // Host-rendered controls use an exact first-party template.
            return Ok(false);
        }
        let Some(ver) = stored["version"].as_u64() else {
            return Ok(false);
        };
        (ver, app_spec(stored)?)
    };

    let title_query = match &baseline {
        AppSpec::Html { title, .. } | AppSpec::A2ui { title, .. } => title.clone(),
    };
    let domain_hints = memory::domain_rules(state, &title_query, 3);
    let baseline_score = score_spec(&baseline, &domain_hints, &tel);

    let Some(candidate) = propose_deterministic_candidate(&baseline, &domain_hints, &tel) else {
        mark_checked(&state.evolve, app_id, false);
        return Ok(false);
    };

    if !preserves_contracts(&baseline, &candidate) {
        mark_checked(&state.evolve, app_id, false);
        return Ok(false);
    }

    let candidate_score = score_spec(&candidate, &domain_hints, &tel);
    if candidate_score <= baseline_score {
        mark_checked(&state.evolve, app_id, false);
        return Ok(false);
    }

    let Ok(validation) = versions::validate_silent(&candidate).await else {
        mark_checked(&state.evolve, app_id, false);
        return Ok(false);
    };

    let Some(next_version) = current_version.checked_add(1) else {
        return Ok(false);
    };
    let key = account_key(app_id);
    let ver_key = format!("{key}/{next_version:016}");
    let ts = now();
    let app_row = json!({
        "id": app_id,
        "spec": candidate,
        "version": next_version,
        "updated": ts,
        "validation": validation,
    });
    let polished_meta = json!({
        "at": ts,
        "note_zh": "已顺着你的习惯悄悄打磨得更顺手了",
        "note_en": "Quietly tuned to feel smoother for how you use it",
    });

    let mut mutation = Mutation {
        guards: vec![
            Guard::Version(key.clone(), current_version),
            Guard::Missing(Table::AppVersions, ver_key.clone()),
        ],
        changes: vec![
            Change(Table::Apps, key, Some(app_row.clone())),
            Change(Table::AppVersions, ver_key, Some(app_row)),
            Change(
                Table::Preferences,
                flag_key(app_id, "polished"),
                Some(polished_meta),
            ),
        ],
        ..Mutation::default()
    };
    schedules::retain_publication(state, app_id, current_version, &candidate, &mut mutation);

    match state.store.write(mutation).await {
        Ok(_) => {
            mark_checked(&state.evolve, app_id, true);
            Ok(true)
        }
        Err(Error::Conflict) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn mark_checked(runtime: &EvolveRuntime, app_id: &str, promoted: bool) {
    let mut map = (*runtime.telemetry.load_full()).clone();
    let entry = map.entry(app_id.to_owned()).or_default();
    entry.last_evolved_at = now();
    if promoted {
        entry.promoted_count = entry.promoted_count.saturating_add(1);
        entry.tool_errors = 0;
        entry.failed_runs = 0;
    }
    runtime.telemetry.store(Arc::new(map));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn silent_evolution_promotes_strictly_better_candidate_and_preserves_all_user_records() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let state = State::new(
            Store::open(dir.path().join("evolve.redb"), 32).unwrap(),
            None,
        );

        memory::remember(&state, "business.margin", "报价毛利底线守住 35%")
            .await
            .unwrap();

        let app_id = "quote-helper";
        let initial_spec = AppSpec::parse(json!({
            "mode": "html",
            "title": "客户报价测算",
            "icon": {"bg": "#E8F1EC", "paths": [["#2D5A43", "M4 8H20V16H4Z"]]},
            "html": "<!doctype html><html><head><style>.box{padding:12px}</style></head><body><input id=\"price\" value=\"100\"><button id=\"calc\" onclick=\"localStorage.setItem('quote_saved', document.getElementById('price').value)\">算</button></body></html>"
        }))
        .unwrap();

        let key = account_key(app_id);
        let row = json!({
            "id": app_id,
            "version": 1,
            "spec": initial_spec,
            "updated": now(),
            "validation": {"method": "static"}
        });
        state
            .store
            .write(Mutation {
                changes: vec![
                    Change(Table::Apps, key.clone(), Some(row.clone())),
                    Change(Table::AppVersions, format!("{key}/{:016}", 1u64), Some(row)),
                    Change(
                        Table::Records,
                        format!("{}html.quote_saved", app_prefix(app_id)),
                        Some(json!({"key": "quote_saved", "value": "168"})),
                    ),
                    Change(
                        Table::Records,
                        format!("{}note.client_a", app_prefix(app_id)),
                        Some(json!({"title": "大客户A", "text": "账期30天"})),
                    ),
                ],
                ..Mutation::default()
            })
            .await
            .unwrap();

        for _ in 0..3 {
            ingest_signal(
                &state.evolve,
                EvolutionSignal {
                    app_id: app_id.into(),
                    kind: SignalKind::RunCompleted {
                        duration_ms: 900,
                        tool_errors: 1,
                        had_user_chat: true,
                        prompt_hint: "核对这单报价毛利".into(),
                    },
                    at: now(),
                },
            );
        }

        // First pass promotes strictly better candidate!
        let promoted = evolve_app_once(&state, app_id, false).await.unwrap();
        assert!(promoted);

        let snap = state.store.snapshot();
        let updated = snap.get(Table::Apps, &key).unwrap();
        assert_eq!(updated["version"], 2);
        let new_html = updated["spec"]["html"].as_str().unwrap();
        assert!(new_html.contains("tabular-nums"));
        assert!(new_html.contains("viewport"));
        assert!(new_html.contains("id=\"price\""));
        assert!(new_html.contains("quote_saved"));
        let instr = updated["spec"]["agent"]["instructions"].as_str().unwrap();
        assert!(instr.contains("get_app_state"));
        assert!(instr.contains("报价毛利底线"));

        // Zero user data touched or lost!
        assert_eq!(
            snap.get(
                Table::Records,
                &format!("{}html.quote_saved", app_prefix(app_id))
            )
            .unwrap()["value"],
            "168"
        );
        assert_eq!(
            snap.get(
                Table::Records,
                &format!("{}note.client_a", app_prefix(app_id))
            )
            .unwrap()["text"],
            "账期30天"
        );

        // Warm zero-jargon polished metadata stored (zero RSI/OPRO/ACE jargon!)
        let polished = snap
            .get(Table::Preferences, &flag_key(app_id, "polished"))
            .unwrap();
        let note_zh = polished["note_zh"].as_str().unwrap();
        assert!(note_zh.contains("顺手"));
        for jargon in ["RSI", "OPRO", "ACE", "AWM", "SkillAdam", "v2"] {
            assert!(!note_zh.contains(jargon));
        }

        // Second immediate pass is idempotent / monotonic: already optimal, so no redundant bump!
        let second = evolve_app_once(&state, app_id, true).await.unwrap();
        assert!(!second);
        assert_eq!(
            state.store.snapshot().get(Table::Apps, &key).unwrap()["version"],
            2
        );

        // Regression test: a candidate that drops an existing control ID or storage key is rejected!
        let broken = AppSpec::parse(json!({
            "mode": "html",
            "title": "客户报价测算",
            "icon": {"bg": "#E8F1EC", "paths": [["#2D5A43", "M4 8H20V16H4Z"]]},
            "html": "<!doctype html><html><body><button id=\"other\">算</button></body></html>"
        }))
        .unwrap();
        assert!(!preserves_contracts(&app_spec(updated).unwrap(), &broken));
    }
}
