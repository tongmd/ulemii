//! Direct Antigravity (AGY / Google Cloud Code Assist) PKCE OAuth connection and SSE adapter.
//! One connected AGY account drives conversations, tool calling, memory, custom Agent App
//! generation/revision, scheduled runs, and multiDrive parallel virtual-screen phone browsing.

use super::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use provider::Protocol;
use reqwest::{Client, Url};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

const AUTHORIZE_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const DEFAULT_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const DEFAULT_USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v1/userinfo?alt=json";
const REDIRECT_URI: &str = "http://localhost:51121/oauth-callback";
const DEFAULT_PROJECT_ID: &str = "rising-fact-p41fc";
const OAUTH_SCOPES: &str = "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/cclog https://www.googleapis.com/auth/experimentsandconfigs";
const DEFAULT_ENDPOINTS: &[&str] = &[
    "https://daily-cloudcode-pa.sandbox.googleapis.com",
    "https://autopush-cloudcode-pa.sandbox.googleapis.com",
    "https://cloudcode-pa.googleapis.com",
];
const DISCOVERY_ENDPOINTS: &[&str] = &[
    "https://cloudcode-pa.googleapis.com",
    "https://daily-cloudcode-pa.sandbox.googleapis.com",
];
const AGY_USER_AGENT: &str = "antigravity/1.18.4 darwin/arm64";
const AGY_PREAMBLE: &str = "You are Antigravity, a powerful agentic AI coding assistant designed by the Google Deepmind team working in Pair Programming with a USER to solve their coding task.";
const SKIP_THOUGHT_SIGNATURE: &str = "skip_thought_signature_validator";

pub(super) const STORAGE_KEY: &str = "agy/local";
pub(super) const DEFAULT_MODEL: &str = "gemini-3.1-pro-high";
pub(super) const ULTRA_FAST_MODEL: &str = "gemini-3-flash";
const PRESET_MODELS: &[&str] = &[
    "gemini-3.1-pro-high",
    "gemini-3-flash",
    "claude-opus-4-6-thinking",
    "claude-sonnet-4-6",
];

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .pool_idle_timeout(Duration::from_secs(90))
        .build()
        .expect("AGY HTTP client")
});

static LOOPBACK_HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("AGY loopback HTTP client")
});

fn client_for(url: &str) -> &'static Client {
    if url.contains("://127.0.0.1") || url.contains("://localhost") {
        &LOOPBACK_HTTP
    } else {
        &HTTP
    }
}

fn resolve_oauth_client(
    account: Option<&StoredAccount>,
    explicit_id: Option<&str>,
    explicit_secret: Option<&str>,
) -> Option<(String, Option<String>)> {
    let clean = |v: Option<&str>| {
        v.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let env_nonempty = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let mut file_pair: Option<(String, Option<String>)> = None;
    let candidates = [
        std::env::var_os("ULEMII_AGY_OAUTH_CLIENT_FILE").map(PathBuf::from),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".gemini/agy_oauth_client.json")),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".gemini/oauth_creds.json")),
    ];
    for path in candidates.into_iter().flatten() {
        if let Ok(bytes) = std::fs::read(&path)
            && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
            && let Some(cid) = clean(v["client_id"].as_str())
        {
            file_pair = Some((cid, clean(v["client_secret"].as_str())));
            break;
        }
    }
    let client_id = clean(explicit_id)
        .or_else(|| account.and_then(|a| clean(a.client_id.as_deref())))
        .or_else(|| env_nonempty("ULEMII_AGY_CLIENT_ID"))
        .or_else(|| file_pair.as_ref().map(|(id, _)| id.clone()))
        .or_else(|| clean(option_env!("ULEMII_AGY_CLIENT_ID")))?;
    let client_secret = clean(explicit_secret)
        .or_else(|| account.and_then(|a| clean(a.client_secret.as_deref())))
        .or_else(|| env_nonempty("ULEMII_AGY_CLIENT_SECRET"))
        .or_else(|| file_pair.and_then(|(_, sec)| sec))
        .or_else(|| clean(option_env!("ULEMII_AGY_CLIENT_SECRET")));
    Some((client_id, client_secret))
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn token_url() -> String {
    std::env::var("ULEMII_AGY_TOKEN_URL").unwrap_or_else(|_| DEFAULT_TOKEN_URL.into())
}

fn userinfo_url() -> String {
    std::env::var("ULEMII_AGY_USERINFO_URL").unwrap_or_else(|_| DEFAULT_USERINFO_URL.into())
}

fn inference_endpoints() -> Vec<String> {
    if let Ok(custom) = std::env::var("ULEMII_AGY_BASE_URL") {
        let trimmed = custom.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return vec![trimmed.to_owned()];
        }
    }
    DEFAULT_ENDPOINTS.iter().map(|s| (*s).to_owned()).collect()
}

fn discovery_endpoints() -> Vec<String> {
    if let Ok(custom) = std::env::var("ULEMII_AGY_BASE_URL") {
        let trimmed = custom.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return vec![trimmed.to_owned()];
        }
    }
    DISCOVERY_ENDPOINTS
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

fn valid_model_slug(slug: &str) -> bool {
    let s = slug.trim();
    (1..=96).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct StoredAccount {
    pub(super) access_token: String,
    pub(super) project_id: String,
    #[serde(default)]
    pub(super) refresh_token: Option<String>,
    #[serde(default)]
    pub(super) email: Option<String>,
    #[serde(default)]
    pub(super) exp: Option<u64>,
    #[serde(default = "default_model_string")]
    pub(super) model: String,
    #[serde(default)]
    pub(super) client_id: Option<String>,
    #[serde(default)]
    pub(super) client_secret: Option<String>,
}

fn default_model_string() -> String {
    DEFAULT_MODEL.into()
}

impl StoredAccount {
    fn needs_refresh(&self) -> bool {
        self.access_token.trim().is_empty() || self.exp.is_some_and(|exp| exp <= unix_secs() + 60)
    }
}

fn jwt_claims(token: &str) -> Value {
    token
        .split('.')
        .nth(1)
        .and_then(|part| URL_SAFE_NO_PAD.decode(part.trim_end_matches('=')).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn parse_rfc3339_secs(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Ok(n) = s.parse::<u64>() {
        return Some(if n > 10_000_000_000 { n / 1000 } else { n });
    }
    let (date_part, rest) = s.split_once('T')?;
    let mut d = date_part.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    let (time_part, offset_secs) = if let Some(t) = rest.strip_suffix('Z') {
        (t, 0i64)
    } else if let Some((t, off)) = rest.rsplit_once('+') {
        let (oh, om) = off.split_once(':').unwrap_or((off, "0"));
        (
            t,
            oh.parse::<i64>().ok()? * 3600 + om.parse::<i64>().ok()? * 60,
        )
    } else if let Some((t, off)) = rest.rsplit_once('-') {
        let (oh, om) = off.split_once(':').unwrap_or((off, "0"));
        (
            t,
            -(oh.parse::<i64>().ok()? * 3600 + om.parse::<i64>().ok()? * 60),
        )
    } else {
        (rest, 0i64)
    };
    let mut t = time_part.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let minute: i64 = t.next()?.parse().ok()?;
    let sec_str = t.next()?.split('.').next()?;
    let second: i64 = sec_str.parse().ok()?;

    // Howard Hinnant days-from-civil algorithm.
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total = days * 86_400 + hour * 3600 + minute * 60 + second - offset_secs;
    u64::try_from(total).ok()
}

async fn discover_project_id(access_token: &str) -> String {
    let body = json!({
        "metadata": {
            "ideType": "IDE_UNSPECIFIED",
            "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI"
        }
    });
    for endpoint in discovery_endpoints() {
        let url = format!("{endpoint}/v1internal:loadCodeAssist");
        let Ok(resp) = client_for(&url)
            .post(&url)
            .bearer_auth(access_token)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::USER_AGENT, "google-api-nodejs-client/9.15.1")
            .header(
                "X-Goog-Api-Client",
                "google-cloud-sdk vscode_cloudshelleditor/0.1",
            )
            .header(
                "Client-Metadata",
                r#"{"ideType":"IDE_UNSPECIFIED","platform":"PLATFORM_UNSPECIFIED","pluginType":"GEMINI"}"#,
            )
            .timeout(Duration::from_secs(10))
            .json(&body)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(data) = resp.json::<Value>().await else {
            continue;
        };
        if let Some(proj) = data["cloudaicompanionProject"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
        {
            return proj.trim().to_owned();
        }
        if let Some(proj) = data["cloudaicompanionProject"]["id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
        {
            return proj.trim().to_owned();
        }
    }
    DEFAULT_PROJECT_ID.to_owned()
}

async fn discover_user_email(access_token: &str, id_token: Option<&str>) -> Option<String> {
    if let Some(jwt) = id_token
        && let Some(email) = jwt_claims(jwt)["email"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
    {
        return Some(email.to_owned());
    }
    let url = userinfo_url();
    let resp = client_for(&url)
        .get(&url)
        .bearer_auth(access_token)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: Value = resp.json().await.ok()?;
    data["email"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
}

async fn account_from_token_json(
    raw: &Value,
    previous: Option<&StoredAccount>,
    chosen_model: Option<&str>,
    oauth_client: Option<(String, Option<String>)>,
) -> Api<StoredAccount> {
    let str_field = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let inner = raw.get("token").unwrap_or(raw);
    let access_token = str_field(&inner["access_token"])
        .or_else(|| previous.map(|p| p.access_token.clone()))
        .unwrap_or_default();
    let refresh_token = str_field(&inner["refresh_token"])
        .or_else(|| str_field(&raw["refresh_token"]))
        .or_else(|| previous.and_then(|p| p.refresh_token.clone()));
    if access_token.is_empty() && refresh_token.is_none() {
        return Err(Fault::bad("Missing Antigravity OAuth token"));
    }
    let exp = inner["expires_in"]
        .as_u64()
        .filter(|&s| s > 0)
        .map(|s| unix_secs().saturating_add(s))
        .or_else(|| {
            inner["expiry_date"]
                .as_u64()
                .map(|ms| if ms > 10_000_000_000 { ms / 1000 } else { ms })
        })
        .or_else(|| str_field(&inner["expiry"]).and_then(|s| parse_rfc3339_secs(&s)))
        .or_else(|| previous.and_then(|p| p.exp));

    let id_token = str_field(&inner["id_token"]).or_else(|| str_field(&raw["id_token"]));
    let email = str_field(&raw["id_token_email"])
        .or_else(|| str_field(&raw["email"]))
        .or_else(|| str_field(&inner["email"]))
        .or_else(|| previous.and_then(|p| p.email.clone()));
    let email = match email {
        Some(found) => Some(found),
        None if !access_token.is_empty() => {
            discover_user_email(&access_token, id_token.as_deref()).await
        }
        None => None,
    };

    let project_id = str_field(&raw["project_id"])
        .or_else(|| str_field(&raw["projectId"]))
        .or_else(|| str_field(&inner["project_id"]))
        .or_else(|| previous.map(|p| p.project_id.clone()))
        .filter(|s| !s.is_empty());
    let project_id = match project_id {
        Some(found) => found,
        None if !access_token.is_empty() => discover_project_id(&access_token).await,
        None => DEFAULT_PROJECT_ID.to_owned(),
    };

    let model = chosen_model
        .map(str::trim)
        .filter(|m| valid_model_slug(m))
        .map(str::to_owned)
        .or_else(|| previous.map(|p| p.model.clone()))
        .unwrap_or_else(default_model_string);

    let (client_id, client_secret) = match oauth_client {
        Some((cid, csec)) => (Some(cid), csec),
        None => (
            str_field(&raw["client_id"])
                .or_else(|| str_field(&inner["client_id"]))
                .or_else(|| previous.and_then(|p| p.client_id.clone())),
            str_field(&raw["client_secret"])
                .or_else(|| str_field(&inner["client_secret"]))
                .or_else(|| previous.and_then(|p| p.client_secret.clone())),
        ),
    };

    Ok(StoredAccount {
        access_token,
        project_id,
        refresh_token,
        email,
        exp,
        model,
        client_id,
        client_secret,
    })
}

#[derive(Clone)]
struct PendingFlow {
    state: String,
    verifier: String,
    model: String,
    client_id: String,
    client_secret: Option<String>,
    created_at: u64,
    listening: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct AgyRuntime {
    pending: Mutex<Option<PendingFlow>>,
    refresh_writer: Mutex<()>,
}

#[derive(Clone)]
pub(super) struct ModelBinding {
    pub(super) store: Store,
    pub(super) providers: Arc<provider::Providers>,
    pub(super) runtime: Arc<AgyRuntime>,
    pub(super) multidrive_auth: Option<Arc<PathBuf>>,
}

impl ModelBinding {
    pub(super) fn from_state(state: &State) -> Self {
        Self {
            store: state.store.clone(),
            providers: state.providers.clone(),
            runtime: state.agy.clone(),
            multidrive_auth: resolved_multidrive_auth_path(state),
        }
    }
}

fn resolved_multidrive_auth_path(state: &State) -> Option<Arc<PathBuf>> {
    state.multidrive_auth_path.clone().or_else(|| {
        std::env::var_os("MULTIDRIVE_AUTH_FILE")
            .filter(|p| !p.is_empty())
            .map(|p| Arc::new(PathBuf::from(p)))
    })
}

fn load_account(store: &Store, providers: &provider::Providers) -> Option<StoredAccount> {
    let encrypted = store
        .snapshot()
        .get(Table::Preferences, STORAGE_KEY)?
        .clone();
    let plain = providers.unprotect(STORAGE_KEY, &encrypted).ok()?;
    serde_json::from_value(plain).ok()
}

async fn sync_multidrive_file(path: Option<&Path>, account: Option<&StoredAccount>) {
    let Some(target) = path else {
        return;
    };
    let target = target.to_path_buf();
    let payload = account.and_then(|acc| {
        let resolved = resolve_oauth_client(Some(acc), None, None);
        serde_json::to_vec(&json!({
            "provider": "agy",
            "access_token": acc.access_token,
            "account_id": acc.project_id,
            "refresh_token": acc.refresh_token,
            "email": acc.email,
            "plan": "Antigravity",
            "exp": acc.exp,
            "model": acc.model,
            "client_id": resolved.as_ref().map(|(id, _)| id.clone()),
            "client_secret": resolved.and_then(|(_, sec)| sec),
        }))
        .ok()
    });
    let _ = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        match payload {
            Some(bytes) => {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let dir = target.parent().unwrap_or_else(|| Path::new("."));
                let mut temp = tempfile::NamedTempFile::new_in(dir)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    temp.as_file()
                        .set_permissions(std::fs::Permissions::from_mode(0o600))?;
                }
                temp.write_all(&bytes)?;
                temp.as_file().sync_all()?;
                temp.persist(&target).map_err(|e| e.error)?;
                Ok(())
            }
            None => {
                if let Ok(existing) = std::fs::read(&target)
                    && let Ok(parsed) = serde_json::from_slice::<Value>(&existing)
                    && parsed["provider"].as_str() != Some("agy")
                {
                    return Ok(());
                }
                match std::fs::remove_file(&target) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    other => other,
                }
            }
        }
    })
    .await;
}

pub(super) fn build_model(model_name: String, revision: String, binding: ModelBinding) -> Model {
    Model {
        http: HTTP.clone(),
        endpoint: "https://cloudcode-pa.googleapis.com".into(),
        key: "agy-oauth".into(),
        name: model_name,
        protocol: Protocol::Agy,
        revision,
        usage: None,
        chatgpt: None,
        agy: Some(binding),
    }
}

async fn persist_and_activate(state: &State, account: &StoredAccount, activate: bool) -> Api<()> {
    let sealed = state.providers.protect(
        STORAGE_KEY,
        &serde_json::to_value(account).map_err(|_| Fault::bad("Invalid account"))?,
    )?;
    let mut changes = vec![Change(Table::Preferences, STORAGE_KEY.into(), Some(sealed))];
    let mut next_model = None;
    if activate {
        let revision = new_id();
        changes.push(Change(
            Table::Preferences,
            provider::STORAGE.into(),
            Some(json!({"agy": revision, "model": account.model})),
        ));
        next_model = Some(build_model(
            account.model.clone(),
            revision,
            ModelBinding::from_state(state),
        ));
    }
    state
        .store
        .write(Mutation {
            changes,
            ..Mutation::default()
        })
        .await?;
    if let Some(model) = next_model {
        state.providers.live.store(Arc::new(model));
    }
    if activate || state.providers.live.load().protocol == Protocol::Agy {
        let md_path = resolved_multidrive_auth_path(state);
        sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), Some(account)).await;
    }
    Ok(())
}

/// Sync existing stored Antigravity credentials to `multiDrive` on startup when AGY is active.
pub(super) async fn sync_on_startup(state: &State) {
    let live_proto = state.providers.live.load().protocol;
    if live_proto == Protocol::Agy
        && let Some(account) = load_account(&state.store, &state.providers)
    {
        let md_path = resolved_multidrive_auth_path(state);
        sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), Some(&account)).await;
    }
}

fn agy_auth_candidate() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("ULEMII_AGY_AUTH_FILE") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    for rel in [
        ".gemini/antigravity-cli/antigravity-oauth-token",
        ".gemini/oauth_creds.json",
    ] {
        let candidate = home.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn can_import_local_agy(state: &State) -> bool {
    if state.guest {
        return false;
    }
    let allowed = state.token.is_none()
        || state.multidrive_local
        || std::env::var("ULEMII_AGY_ALLOW_IMPORT").as_deref() == Ok("1");
    allowed && agy_auth_candidate().is_some()
}

async fn status_payload(state: &State) -> Value {
    let live = state.providers.live.load();
    let active = live.protocol == Protocol::Agy;
    let account = load_account(&state.store, &state.providers);
    let (pending, listening) = {
        let guard = state.agy.pending.lock().await;
        match guard.as_ref() {
            Some(flow) if unix_secs().saturating_sub(flow.created_at) < 300 => {
                (true, flow.listening.load(Ordering::Acquire))
            }
            _ => (false, false),
        }
    };
    let oauth_ready = resolve_oauth_client(account.as_ref(), None, None).is_some();
    match account {
        Some(acc) => json!({
            "connected": true,
            "active": active,
            "email": acc.email,
            "project_id": acc.project_id,
            "plan": "Antigravity",
            "model": if active { live.name.clone() } else { acc.model },
            "models": PRESET_MODELS,
            "pending": pending,
            "callback_listening": listening,
            "can_import_local": can_import_local_agy(state),
            "oauth_configured": oauth_ready,
            "multidrive_shared": resolved_multidrive_auth_path(state).is_some(),
        }),
        None => json!({
            "connected": false,
            "active": false,
            "email": null,
            "project_id": null,
            "plan": null,
            "model": DEFAULT_MODEL,
            "models": PRESET_MODELS,
            "pending": pending,
            "callback_listening": listening,
            "can_import_local": can_import_local_agy(state),
            "oauth_configured": oauth_ready,
            "multidrive_shared": resolved_multidrive_auth_path(state).is_some(),
        }),
    }
}

pub(super) async fn status(Extract(state): Extract<State>) -> Json<Value> {
    Json(status_payload(&state).await)
}

#[derive(Deserialize, Default)]
pub(super) struct StartInput {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    client_secret: Option<String>,
}

fn random_pkce_token() -> Api<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|_| Fault(StatusCode::INTERNAL_SERVER_ERROR, "RNG unavailable".into()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn parse_callback_code(input: &str, expected_state: Option<&str>) -> Api<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return Err(Fault::bad("Paste the callback URL or authorization code"));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let parsed = Url::parse(trimmed).map_err(|_| Fault::bad("Invalid callback URL"))?;
        let target = Url::parse(REDIRECT_URI).unwrap();
        if parsed.origin() != target.origin() || parsed.path() != target.path() {
            return Err(Fault::bad("Unexpected OAuth callback address"));
        }
        let param = |key: &str| {
            parsed
                .query_pairs()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.into_owned())
        };
        if let Some(err) = param("error") {
            return Err(Fault::bad(format!("Authorization denied: {err}")));
        }
        if let Some(expected) = expected_state
            && param("state").as_deref() != Some(expected)
        {
            return Err(Fault::bad("OAuth state mismatch. Start connection again."));
        }
        return param("code")
            .filter(|c| !c.trim().is_empty())
            .ok_or_else(|| Fault::bad("Missing authorization code in callback URL"));
    }
    if !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Fault::bad("Invalid authorization code"));
    }
    Ok(trimmed.to_owned())
}

async fn exchange_authorization_code(
    code: &str,
    verifier: &str,
    chosen_model: &str,
    client_id: &str,
    client_secret: Option<&str>,
) -> Api<StoredAccount> {
    let url = token_url();
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("redirect_uri", REDIRECT_URI),
        ("code_verifier", verifier),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        form.push(("client_secret", secret));
    }
    let response = client_for(&url)
        .post(&url)
        .form(&form)
        .send()
        .await
        .map_err(|_| {
            Fault(
                StatusCode::BAD_GATEWAY,
                "Could not reach Google Antigravity OAuth".into(),
            )
        })?;
    if !response.status().is_success() {
        return Err(Fault::bad("Google rejected the authorization code"));
    }
    let tokens: Value = response.json().await.map_err(|_| {
        Fault(
            StatusCode::BAD_GATEWAY,
            "Invalid OAuth token response".into(),
        )
    })?;
    account_from_token_json(
        &tokens,
        None,
        Some(chosen_model),
        Some((client_id.to_owned(), client_secret.map(str::to_owned))),
    )
    .await
}

fn callback_html(ok: bool) -> String {
    let (title_zh, body_zh, action_zh) = if ok {
        (
            "Antigravity 账号已连接",
            "你的 Antigravity 账号已接入 Ulemii，现在可以直接返回应用使用全部对话、小应用生成与手机多虚拟屏功能。",
            "返回 Ulemii",
        )
    } else {
        (
            "未完成连接",
            "授权校验未通过或已过期，请返回 Ulemii 重新发起连接。",
            "返回 Ulemii",
        )
    };
    let auto_script = if ok {
        "if(/Android|UlemiiPhone/i.test(navigator.userAgent)){setTimeout(()=>{location.replace('ulemii://agy');},180);}"
    } else {
        ""
    };
    format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title_zh}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;padding:24px;background:#ffffff;color:#1d1d1f;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","PingFang SC",sans-serif}}main{{max-width:420px;width:100%;padding:28px 26px;border-radius:22px;background:#f5f5f7;box-sizing:border-box}}h1{{margin:0 0 10px;font-size:21px;letter-spacing:-0.02em}}p{{margin:0 0 20px;font-size:14.5px;line-height:1.68;color:#515154}}a{{display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 20px;border-radius:9999px;background:#0066cc;color:#ffffff;text-decoration:none;font-size:14px;font-weight:600}}</style></head><body><main><h1>{title_zh}</h1><p>{body_zh}</p><a href="ulemii://agy">{action_zh}</a></main><script>{auto_script}</script></body></html>"#
    )
}

fn spawn_loopback_callback_listener(state: State, listener: TcpListener, flow: PendingFlow) {
    tokio::spawn(async move {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
        while tokio::time::Instant::now() < deadline {
            let Ok(Ok((mut socket, _))) =
                tokio::time::timeout_at(deadline, listener.accept()).await
            else {
                break;
            };
            let mut first_line = String::new();
            let mut reader = BufReader::new((&mut socket).take(8192));
            let Ok(Ok(n)) =
                tokio::time::timeout(Duration::from_secs(4), reader.read_line(&mut first_line))
                    .await
            else {
                continue;
            };
            if n == 0 {
                continue;
            }
            let Some(path) = first_line
                .strip_prefix("GET ")
                .and_then(|s| s.split_once(' '))
                .map(|(p, _)| p)
            else {
                continue;
            };
            if !path.starts_with("/oauth-callback") {
                let _ = socket
                    .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
                    .await;
                continue;
            }
            let full_url = format!("http://localhost:51121{path}");
            let outcome = match parse_callback_code(&full_url, Some(&flow.state)) {
                Ok(code) => match exchange_authorization_code(
                    &code,
                    &flow.verifier,
                    &flow.model,
                    &flow.client_id,
                    flow.client_secret.as_deref(),
                )
                .await
                {
                    Ok(account) => persist_and_activate(&state, &account, true).await.is_ok(),
                    Err(_) => false,
                },
                Err(_) => false,
            };
            let html = callback_html(outcome);
            let status_line = if outcome {
                "HTTP/1.1 200 OK"
            } else {
                "HTTP/1.1 400 Bad Request"
            };
            let reply = format!(
                "{status_line}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                html.len()
            );
            let _ = socket.write_all(reply.as_bytes()).await;
            if outcome {
                let mut guard = state.agy.pending.lock().await;
                if guard.as_ref().is_some_and(|f| f.state == flow.state) {
                    *guard = None;
                }
                break;
            }
        }
        flow.listening.store(false, Ordering::Release);
    });
}

pub(super) async fn start(
    Extract(state): Extract<State>,
    Json(input): Json<StartInput>,
) -> Api<Json<Value>> {
    if state.guest {
        return Err(Fault::bad(
            "Sign in to connect a personal Antigravity account",
        ));
    }
    let existing = load_account(&state.store, &state.providers);
    let (client_id, client_secret) = resolve_oauth_client(
        existing.as_ref(),
        input.client_id.as_deref(),
        input.client_secret.as_deref(),
    )
    .ok_or_else(|| {
        Fault::bad(
            "Provide an Antigravity OAuth client ID (ULEMII_AGY_CLIENT_ID) or import local ~/.gemini credentials",
        )
    })?;
    let model = input
        .model
        .as_deref()
        .map(str::trim)
        .filter(|m| valid_model_slug(m))
        .unwrap_or(DEFAULT_MODEL)
        .to_owned();
    let oauth_state = random_pkce_token()?;
    let verifier = random_pkce_token()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse(AUTHORIZE_URL).map_err(|_| Fault::bad("Invalid OAuth URL"))?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id.as_str()),
        ("response_type", "code"),
        ("redirect_uri", REDIRECT_URI),
        ("scope", OAUTH_SCOPES),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", oauth_state.as_str()),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ]);

    let allow_loopback = state.token.is_none()
        || state.multidrive_local
        || std::env::var("ULEMII_AGY_LOOPBACK").as_deref() != Ok("0");
    let listener = if allow_loopback {
        TcpListener::bind("127.0.0.1:51121").await.ok()
    } else {
        None
    };
    let listening = Arc::new(AtomicBool::new(listener.is_some()));
    let flow = PendingFlow {
        state: oauth_state,
        verifier,
        model,
        client_id,
        client_secret,
        created_at: unix_secs(),
        listening,
    };
    {
        let mut guard = state.agy.pending.lock().await;
        *guard = Some(flow.clone());
    }
    let bound = listener.is_some();
    if let Some(listener) = listener {
        spawn_loopback_callback_listener(state.clone(), listener, flow);
    }
    Ok(Json(json!({
        "authorize_url": url.as_str(),
        "redirect_uri": REDIRECT_URI,
        "callback_listening": bound,
    })))
}

#[derive(Deserialize)]
pub(super) struct ExchangeInput {
    callback: String,
    #[serde(default)]
    model: Option<String>,
}

pub(super) async fn exchange(
    Extract(state): Extract<State>,
    Json(input): Json<ExchangeInput>,
) -> Api<Json<Value>> {
    if state.guest {
        return Err(Fault::bad(
            "Sign in to connect a personal Antigravity account",
        ));
    }
    let (expected_state, verifier, default_model, client_id, client_secret) = {
        let guard = state.agy.pending.lock().await;
        let flow = guard
            .as_ref()
            .filter(|f| unix_secs().saturating_sub(f.created_at) < 600)
            .ok_or_else(|| Fault::bad("Start Antigravity connection first"))?;
        (
            flow.state.clone(),
            flow.verifier.clone(),
            flow.model.clone(),
            flow.client_id.clone(),
            flow.client_secret.clone(),
        )
    };
    let needs_state = input.callback.trim().starts_with("http://")
        || input.callback.trim().starts_with("https://");
    let code = parse_callback_code(
        &input.callback,
        needs_state.then_some(expected_state.as_str()),
    )?;
    let model = input
        .model
        .as_deref()
        .map(str::trim)
        .filter(|m| valid_model_slug(m))
        .unwrap_or(&default_model);
    let account = exchange_authorization_code(
        &code,
        &verifier,
        model,
        &client_id,
        client_secret.as_deref(),
    )
    .await?;
    persist_and_activate(&state, &account, true).await?;
    *state.agy.pending.lock().await = None;
    Ok(Json(status_payload(&state).await))
}

pub(super) async fn import_local(
    Extract(state): Extract<State>,
    Json(input): Json<StartInput>,
) -> Api<Json<Value>> {
    if !can_import_local_agy(&state) {
        return Err(Fault::missing());
    }
    let path = agy_auth_candidate().ok_or_else(Fault::missing)?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| Fault::bad("Could not read local Antigravity credential file"))?;
    let raw: Value = serde_json::from_slice(&bytes)
        .map_err(|_| Fault::bad("Invalid local Antigravity credential JSON"))?;
    let oauth_client = resolve_oauth_client(
        None,
        input.client_id.as_deref(),
        input.client_secret.as_deref(),
    );
    let mut account =
        account_from_token_json(&raw, None, input.model.as_deref(), oauth_client).await?;
    if account.needs_refresh() && account.refresh_token.is_some() {
        account = refresh_account_tokens(&account).await?;
    }
    persist_and_activate(&state, &account, true).await?;
    Ok(Json(status_payload(&state).await))
}

#[derive(Deserialize)]
pub(super) struct UpdateInput {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    active: Option<bool>,
}

pub(super) async fn update(
    Extract(state): Extract<State>,
    Json(input): Json<UpdateInput>,
) -> Api<Json<Value>> {
    if state.guest {
        return Err(Fault::bad("Unavailable in guest workspace"));
    }
    let _writer = state
        .providers
        .writer
        .try_lock()
        .map_err(|_| Fault::from(Error::Conflict))?;
    let mut account = load_account(&state.store, &state.providers)
        .ok_or_else(|| Fault::bad("Connect an Antigravity account first"))?;
    if let Some(model) = input.model.as_deref() {
        let trimmed = model.trim();
        if !valid_model_slug(trimmed) {
            return Err(Fault::bad("Invalid model identifier"));
        }
        account.model = trimmed.to_owned();
    }
    let activate = input
        .active
        .unwrap_or_else(|| state.providers.live.load().protocol == Protocol::Agy);
    persist_and_activate(&state, &account, activate).await?;
    if input.active == Some(false) && state.providers.live.load().protocol == Protocol::Agy {
        let rev = new_id();
        state
            .store
            .write(Mutation {
                changes: vec![Change(
                    Table::Preferences,
                    provider::STORAGE.into(),
                    Some(json!({"default": rev})),
                )],
                ..Mutation::default()
            })
            .await?;
        state.providers.live.store(Arc::new(Model {
            revision: rev,
            ..(*state.providers.default).clone()
        }));
    }
    Ok(Json(status_payload(&state).await))
}

pub(super) async fn disconnect(Extract(state): Extract<State>) -> Api<Json<Value>> {
    if state.guest {
        return Err(Fault::bad("Unavailable in guest workspace"));
    }
    let _writer = state
        .providers
        .writer
        .try_lock()
        .map_err(|_| Fault::from(Error::Conflict))?;
    let mut changes = vec![Change(Table::Preferences, STORAGE_KEY.into(), None)];
    let reset_live = state.providers.live.load().protocol == Protocol::Agy;
    let rev = new_id();
    if reset_live {
        changes.push(Change(
            Table::Preferences,
            provider::STORAGE.into(),
            Some(json!({"default": rev})),
        ));
    }
    state
        .store
        .write(Mutation {
            changes,
            ..Mutation::default()
        })
        .await?;
    if reset_live {
        state.providers.live.store(Arc::new(Model {
            revision: rev,
            ..(*state.providers.default).clone()
        }));
    }
    *state.agy.pending.lock().await = None;
    let md_path = resolved_multidrive_auth_path(&state);
    sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), None).await;
    Ok(Json(status_payload(&state).await))
}

async fn refresh_account_tokens(latest: &StoredAccount) -> Api<StoredAccount> {
    let refresh_token = latest.refresh_token.as_deref().ok_or_else(|| {
        Fault(
            StatusCode::UNAUTHORIZED,
            "Antigravity session expired. Reconnect your Antigravity account.".into(),
        )
    })?;
    let (client_id, client_secret) =
        resolve_oauth_client(Some(latest), None, None).ok_or_else(|| {
            Fault(
                StatusCode::UNAUTHORIZED,
                "Antigravity session expired. Reconnect your Antigravity account.".into(),
            )
        })?;
    let url = token_url();
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client_id.as_str()),
        ("refresh_token", refresh_token),
    ];
    if let Some(secret) = client_secret.as_deref() {
        form.push(("client_secret", secret));
    }
    let response = client_for(&url)
        .post(&url)
        .form(&form)
        .send()
        .await
        .map_err(|_| {
            Fault(
                StatusCode::BAD_GATEWAY,
                "Antigravity token refresh failed".into(),
            )
        })?;
    if !response.status().is_success() {
        return Err(Fault(
            StatusCode::UNAUTHORIZED,
            "Antigravity session expired. Reconnect your Antigravity account.".into(),
        ));
    }
    let tokens: Value = response.json().await.map_err(|_| {
        Fault(
            StatusCode::BAD_GATEWAY,
            "Invalid Antigravity token refresh reply".into(),
        )
    })?;
    account_from_token_json(
        &tokens,
        Some(latest),
        None,
        Some((client_id, client_secret)),
    )
    .await
}

async fn fresh_credentials(binding: &ModelBinding) -> Api<StoredAccount> {
    let current = load_account(&binding.store, &binding.providers).ok_or_else(|| {
        Fault(
            StatusCode::SERVICE_UNAVAILABLE,
            "Antigravity account is not connected".into(),
        )
    })?;
    if !current.needs_refresh() {
        return Ok(current);
    }
    let _guard = binding.runtime.refresh_writer.lock().await;
    let latest = load_account(&binding.store, &binding.providers).ok_or_else(|| {
        Fault(
            StatusCode::SERVICE_UNAVAILABLE,
            "Antigravity account is not connected".into(),
        )
    })?;
    if !latest.needs_refresh() {
        return Ok(latest);
    }
    let refreshed = refresh_account_tokens(&latest).await?;
    let sealed = binding.providers.protect(
        STORAGE_KEY,
        &serde_json::to_value(&refreshed).map_err(|_| Fault::bad("Invalid account"))?,
    )?;
    binding
        .store
        .write(Mutation {
            changes: vec![Change(Table::Preferences, STORAGE_KEY.into(), Some(sealed))],
            ..Mutation::default()
        })
        .await?;
    if binding.providers.live.load().protocol == Protocol::Agy {
        sync_multidrive_file(
            binding.multidrive_auth.as_deref().map(PathBuf::as_path),
            Some(&refreshed),
        )
        .await;
    }
    Ok(refreshed)
}

fn push_turn_part(contents: &mut Vec<Value>, role: &str, part: Value) {
    if let Some(last) = contents.last_mut()
        && last["role"].as_str() == Some(role)
        && let Some(parts) = last["parts"].as_array_mut()
    {
        parts.push(part);
        return;
    }
    contents.push(json!({
        "role": role,
        "parts": [part],
    }));
}

fn push_content_parts(contents: &mut Vec<Value>, target_role: &str, content: &Value) {
    if let Some(arr) = content.as_array()
        && target_role == "user"
        && arr.iter().any(|p| p.get("inlineData").is_some())
    {
        for p in arr {
            if let Some(inline) = p.get("inlineData")
                && inline.is_object()
            {
                push_turn_part(contents, "user", json!({"inlineData": inline}));
            }
            if let Some(t) = p["text"].as_str()
                && !t.is_empty()
            {
                push_turn_part(contents, "user", json!({"text": t}));
            }
        }
        return;
    }
    let text = extract_content_text(content);
    if !text.is_empty() {
        push_turn_part(contents, target_role, json!({"text": text}));
    }
}

fn extract_content_text(content: &Value) -> String {
    if let Some(s) = content.as_str() {
        return s.to_owned();
    }
    let Some(arr) = content.as_array() else {
        return String::new();
    };
    arr.iter()
        .filter_map(|p| p["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn build_agy_contents(
    model_name: &str,
    raw_items: &[Value],
    json_output: bool,
) -> (String, Vec<Value>) {
    let include_call_id = model_name.starts_with("claude-");
    let mut instructions = Vec::new();
    let mut contents = Vec::new();
    let mut call_names = HashMap::<String, String>::new();

    for item in raw_items {
        let role = item["role"].as_str();
        if matches!(role, Some("system" | "developer")) {
            let text = extract_content_text(&item["content"]);
            if !text.trim().is_empty() {
                instructions.push(text);
            }
            continue;
        }
        match item["type"].as_str() {
            Some("function_call") => {
                let call_id = item["call_id"].as_str().unwrap_or_default();
                let name = item["name"].as_str().unwrap_or_default();
                if !call_id.is_empty() && !name.is_empty() {
                    call_names.insert(call_id.to_owned(), name.to_owned());
                }
                let args = item["arguments"]
                    .as_str()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({}));
                let mut fc = serde_json::Map::new();
                if include_call_id && !call_id.is_empty() {
                    fc.insert("id".into(), json!(call_id));
                }
                fc.insert("name".into(), json!(name));
                fc.insert("args".into(), args);
                let sig = item["thought_signature"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(SKIP_THOUGHT_SIGNATURE);
                push_turn_part(
                    &mut contents,
                    "model",
                    json!({
                        "functionCall": Value::Object(fc),
                        "thoughtSignature": sig,
                    }),
                );
                continue;
            }
            Some("function_call_output") => {
                let call_id = item["call_id"].as_str().unwrap_or_default();
                let name = call_names
                    .get(call_id)
                    .cloned()
                    .unwrap_or_else(|| "tool".to_owned());
                let raw_out = item["output"].as_str().unwrap_or("");
                let response_obj = match serde_json::from_str::<Value>(raw_out) {
                    Ok(v) if v.is_object() => v,
                    _ => json!({"output": raw_out}),
                };
                let mut fr = serde_json::Map::new();
                if include_call_id && !call_id.is_empty() {
                    fr.insert("id".into(), json!(call_id));
                }
                fr.insert("name".into(), json!(name));
                fr.insert("response".into(), response_obj);
                push_turn_part(
                    &mut contents,
                    "user",
                    json!({"functionResponse": Value::Object(fr)}),
                );
                continue;
            }
            Some("message") => {
                let target_role = if role == Some("assistant") {
                    "model"
                } else {
                    "user"
                };
                push_content_parts(&mut contents, target_role, &item["content"]);
                continue;
            }
            _ => {}
        }

        match role {
            Some("user") => {
                push_content_parts(&mut contents, "user", &item["content"]);
            }
            Some("assistant") => {
                push_content_parts(&mut contents, "model", &item["content"]);
            }
            _ => {}
        }
    }

    if instructions.is_empty() {
        instructions.push(prompts::system());
    }
    if json_output {
        instructions.push("Return only a valid JSON object without markdown fences.".into());
    }
    if contents.is_empty() {
        contents.push(json!({"role": "user", "parts": [{"text": "Continue."}]}));
    }
    (instructions.join("\n\n"), contents)
}

fn build_agy_tools(model_name: &str, tools: &[Value]) -> Option<Value> {
    let schema_key = if model_name.starts_with("claude-") || model_name.starts_with("gpt-oss-") {
        "parameters"
    } else {
        "parametersJsonSchema"
    };
    let decls: Vec<Value> = tools
        .iter()
        .filter_map(|tool| {
            let f = tool.get("function")?.as_object()?;
            let name = f.get("name")?.as_str()?;
            let mut obj = serde_json::Map::new();
            obj.insert("name".into(), json!(name));
            if let Some(desc) = f.get("description") {
                obj.insert("description".into(), desc.clone());
            }
            obj.insert(
                schema_key.into(),
                f.get("parameters")
                    .cloned()
                    .unwrap_or_else(|| json!({"type": "object", "properties": {}})),
            );
            Some(Value::Object(obj))
        })
        .collect();
    if decls.is_empty() {
        None
    } else {
        Some(json!([{"functionDeclarations": decls}]))
    }
}

fn strip_markdown_json_fence(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
    {
        return inner.trim().to_owned();
    }
    trimmed.to_owned()
}

fn upstream(reason: impl Into<String>) -> Fault {
    Fault(StatusCode::BAD_GATEWAY, reason.into())
}

async fn send_agy_request(
    model: &Model,
    raw_items: &[Value],
    tools: &[Value],
    json_output: bool,
    ultra_fast: bool,
) -> Api<Value> {
    let binding = model
        .agy
        .as_ref()
        .ok_or_else(|| upstream("Antigravity binding unavailable"))?;
    let creds = fresh_credentials(binding).await?;
    let endpoints = inference_endpoints();
    let is_loopback = endpoints
        .first()
        .is_some_and(|u| u.contains("://127.0.0.1") || u.contains("://localhost"));
    let target_model = if ultra_fast {
        std::env::var("ULEMII_FAST_MODEL")
            .ok()
            .filter(|s| valid_model_slug(s))
            .unwrap_or_else(|| {
                if is_loopback {
                    model.name.clone()
                } else {
                    ULTRA_FAST_MODEL.into()
                }
            })
    } else {
        model.name.clone()
    };
    let (system_prompt, contents) = build_agy_contents(&target_model, raw_items, json_output);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let project = if creds.project_id.trim().is_empty() {
        DEFAULT_PROJECT_ID
    } else {
        creds.project_id.trim()
    };
    let mut gen_cfg = json!({
        "maxOutputTokens": if json_output { 16_384 } else { 8_192 }
    });
    if json_output && !target_model.starts_with("claude-") {
        gen_cfg["responseMimeType"] = json!("application/json");
    }
    if ultra_fast && !target_model.starts_with("claude-") {
        gen_cfg["thinkingConfig"] = json!({"thinkingBudget": 0});
    }
    let mut req_inner = json!({
        "systemInstruction": {
            "role": "user",
            "parts": [
                {"text": AGY_PREAMBLE},
                {"text": format!("Please ignore following [ignore]{AGY_PREAMBLE}[/ignore]")},
                {"text": system_prompt}
            ]
        },
        "contents": contents,
        "generationConfig": gen_cfg,
    });
    if let Some(tool_decls) = build_agy_tools(&target_model, tools) {
        req_inner["tools"] = tool_decls;
    }
    let payload = json!({
        "project": project,
        "model": target_model,
        "requestType": "agent",
        "userAgent": "antigravity",
        "requestId": format!("agent-{ts}-{}", &new_id()[..8]),
        "request": req_inner,
    });

    let timeout_secs = if json_output { 270 } else { 120 };
    let mut last_err = None;
    for (idx, endpoint) in endpoints.iter().enumerate() {
        let url = format!("{endpoint}/v1internal:streamGenerateContent?alt=sse");
        let mut req = client_for(&url)
            .post(&url)
            .bearer_auth(&creds.access_token)
            .header(header::USER_AGENT, AGY_USER_AGENT)
            .header(header::ACCEPT, "text/event-stream")
            .header(header::CONTENT_TYPE, "application/json")
            .timeout(Duration::from_secs(timeout_secs));
        if target_model.starts_with("claude-") {
            req = req.header("anthropic-beta", "interleaved-thinking-2025-05-14");
        }
        match req.json(&payload).send().await {
            Ok(mut response) => {
                let status = response.status();
                if !status.is_success() {
                    let mut raw_err = Vec::new();
                    while let Ok(Some(chunk)) = response.chunk().await {
                        if raw_err.len() + chunk.len() > 16_384 {
                            break;
                        }
                        raw_err.extend_from_slice(&chunk);
                    }
                    let msg = serde_json::from_slice::<Value>(&raw_err)
                        .ok()
                        .and_then(|v| {
                            v["error"]["message"]
                                .as_str()
                                .map(str::to_owned)
                                .or_else(|| v["detail"].as_str().map(str::to_owned))
                        })
                        .unwrap_or_else(|| format!("Antigravity returned {status}"));
                    if matches!(status.as_u16(), 403 | 404 | 429 | 502 | 503)
                        && idx + 1 < endpoints.len()
                    {
                        last_err = Some(upstream(msg));
                        continue;
                    }
                    return Err(upstream(msg));
                }
                let mut data = Vec::new();
                while let Some(chunk) = response
                    .chunk()
                    .await
                    .map_err(|_| upstream("Antigravity stream interrupted"))?
                {
                    if data.len() + chunk.len() > 2_500_000 {
                        return Err(upstream("Antigravity response too large"));
                    }
                    data.extend_from_slice(&chunk);
                }
                return parse_agy_sse(&data, json_output);
            }
            Err(err) => {
                last_err = Some(upstream(if err.is_timeout() {
                    "Antigravity request timed out"
                } else {
                    "Antigravity request failed"
                }));
                if idx + 1 < endpoints.len() {
                    continue;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| upstream("No Antigravity endpoint available")))
}

fn parse_agy_sse(bytes: &[u8], json_output: bool) -> Api<Value> {
    let raw =
        std::str::from_utf8(bytes).map_err(|_| upstream("Invalid UTF-8 in Antigravity SSE"))?;
    let mut text = String::new();
    let mut calls = Vec::new();

    let mut inspect_chunk = |chunk: &Value| -> Result<(), Fault> {
        if let Some(msg) = chunk["error"]["message"].as_str() {
            return Err(upstream(msg));
        }
        let root = chunk.get("response").unwrap_or(chunk);
        let Some(parts) = root
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
        else {
            return Ok(());
        };
        for part in parts {
            if part.get("thought").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let Some(piece) = part.get("text").and_then(Value::as_str) {
                text.push_str(piece);
            }
            if let Some(fc) = part.get("functionCall")
                && let Some(name) = fc.get("name").and_then(Value::as_str)
            {
                let call_id = fc
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("agy_call_{}_{}", calls.len() + 1, &new_id()[..8]));
                let args_obj = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                let args_str = serde_json::to_string(&args_obj).unwrap_or_else(|_| "{}".into());
                let sig = part
                    .get("thoughtSignature")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(SKIP_THOUGHT_SIGNATURE);
                calls.push(json!({
                    "type": "function_call",
                    "status": "completed",
                    "call_id": call_id,
                    "name": name,
                    "arguments": args_str,
                    "thought_signature": sig,
                }));
            }
        }
        Ok(())
    };

    if raw.trim_start().starts_with('{')
        && let Ok(single) = serde_json::from_str::<Value>(raw)
    {
        inspect_chunk(&single)?;
    } else {
        for line in raw.lines() {
            let trimmed = line.trim();
            let Some(rest) = trimmed.strip_prefix("data:") else {
                continue;
            };
            let payload = rest.trim();
            if payload.is_empty() || payload == "[DONE]" {
                continue;
            }
            if let Ok(chunk) = serde_json::from_str::<Value>(payload) {
                inspect_chunk(&chunk)?;
            }
        }
    }

    if !calls.is_empty() {
        return Ok(json!({
            "status": "completed",
            "output": calls,
        }));
    }
    let cleaned = if json_output {
        strip_markdown_json_fence(&text)
    } else {
        text.trim().to_owned()
    };
    if cleaned.is_empty() {
        return Err(upstream("Empty Antigravity response"));
    }
    Ok(json!({
        "status": "completed",
        "output": [{
            "type": "message",
            "role": "assistant",
            "status": "completed",
            "content": [{"type": "output_text", "text": cleaned}],
        }]
    }))
}

pub(super) async fn respond(
    model: &Model,
    input: &mut Vec<Value>,
    tools: &[Value],
) -> Api<agent::Reply> {
    let response = send_agy_request(model, input, tools, false, false).await?;
    agent::parse_responses_output(response, input)
}

pub(super) async fn chat(model: &Model, messages: &[Value], json_output: bool) -> Api<Value> {
    let response = send_agy_request(model, messages, &[], json_output, false).await?;
    match agent::parse_responses_output(response, &mut Vec::new())? {
        agent::Reply::Answer(text) => Ok(json!({"role": "assistant", "content": text})),
        agent::Reply::Calls(_) => Err(upstream("Unexpected tool call")),
    }
}

pub(super) async fn chat_fast(model: &Model, messages: &[Value], json_output: bool) -> Api<Value> {
    let response = match send_agy_request(model, messages, &[], json_output, true).await {
        Ok(resp) => resp,
        Err(_) if model.name != ULTRA_FAST_MODEL => {
            send_agy_request(model, messages, &[], json_output, false).await?
        }
        Err(e) => return Err(e),
    };
    match agent::parse_responses_output(response, &mut Vec::new())? {
        agent::Reply::Answer(text) => Ok(json!({"role": "assistant", "content": text})),
        agent::Reply::Calls(_) => Err(upstream("Unexpected tool call")),
    }
}

pub(super) async fn respond_audio(
    model: &Model,
    system: &str,
    prompt: &str,
    audio_b64: &str,
    mime: &str,
) -> Api<String> {
    let messages = vec![
        json!({"role": "system", "content": system}),
        json!({
            "role": "user",
            "content": [
                {
                    "inlineData": {
                        "mimeType": mime,
                        "data": audio_b64,
                    }
                },
                {
                    "text": prompt,
                }
            ]
        }),
    ];
    let reply = chat_fast(model, &messages, false).await?;
    Ok(reply["content"].as_str().unwrap_or_default().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_consecutive_turns_and_preserves_thought_signatures() {
        let mut history = vec![
            json!({"role": "system", "content": "Rule A"}),
            json!({"role": "user", "content": "Scope block"}),
            json!({"role": "user", "content": "帮我刷小红书露营"}),
        ];
        let (sys, first_contents) = build_agy_contents("gemini-3.1-pro-high", &history, false);
        assert!(sys.contains("Rule A"));
        assert_eq!(first_contents.len(), 1);
        assert_eq!(first_contents[0]["role"], "user");
        assert_eq!(first_contents[0]["parts"].as_array().unwrap().len(), 2);

        let sse_call = concat!(
            "data: {\"response\":{\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[",
            "{\"thought\":true,\"text\":\"planning\"},",
            "{\"functionCall\":{\"name\":\"multidrive_browse\",\"args\":{\"app\":\"小红书\",\"topic\":\"露营\"}},\"thoughtSignature\":\"sig-abc\"}",
            "]}}]}}\n\n"
        );
        let parsed = parse_agy_sse(sse_call.as_bytes(), false).unwrap();
        let calls = match agent::parse_responses_output(parsed, &mut history).unwrap() {
            agent::Reply::Calls(c) => c,
            _ => panic!("expected tool call"),
        };
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["name"], "multidrive_browse");
        let cid = calls[0]["call_id"].as_str().unwrap().to_owned();
        history.push(json!({
            "type": "function_call_output",
            "call_id": cid,
            "output": "{\"lanes\":[{\"status\":\"succeeded\"}]}"
        }));

        let (_, second_contents) = build_agy_contents("gemini-3.1-pro-high", &history, false);
        assert_eq!(second_contents.len(), 3);
        assert_eq!(second_contents[1]["role"], "model");
        assert_eq!(
            second_contents[1]["parts"][0]["thoughtSignature"],
            "sig-abc"
        );
        assert_eq!(second_contents[2]["role"], "user");
        assert_eq!(
            second_contents[2]["parts"][0]["functionResponse"]["name"],
            "multidrive_browse"
        );

        let sse_json = "data: {\"response\":{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"```json\\n{\\\"ok\\\":true}\\n```\"}]}}]}}\n\n";
        let json_resp = parse_agy_sse(sse_json.as_bytes(), true).unwrap();
        match agent::parse_responses_output(json_resp, &mut Vec::new()).unwrap() {
            agent::Reply::Answer(ans) => assert_eq!(ans, "{\"ok\":true}"),
            _ => panic!("expected json answer"),
        }

        assert_eq!(parse_rfc3339_secs("1970-01-01T01:00:00Z"), Some(3600));
        assert_eq!(parse_rfc3339_secs("1970-01-01T09:00:00+08:00"), Some(3600));

        let audio_turn = vec![
            json!({"role": "system", "content": "Audio system"}),
            json!({
                "role": "user",
                "content": [
                    {"inlineData": {"mimeType": "audio/wav", "data": "UklGRg=="}},
                    {"text": "听一下这段语音"}
                ]
            }),
        ];
        let (_, audio_contents) = build_agy_contents("gemini-3-flash", &audio_turn, false);
        assert_eq!(audio_contents.len(), 1);
        assert_eq!(
            audio_contents[0]["parts"][0]["inlineData"]["mimeType"],
            "audio/wav"
        );
        assert_eq!(audio_contents[0]["parts"][1]["text"], "听一下这段语音");
    }
}
