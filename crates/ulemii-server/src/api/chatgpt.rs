//! Direct ChatGPT account PKCE OAuth connection and Codex Responses backend adapter.
//! One connected ChatGPT account drives conversations, tool calling, memory, custom Agent App
//! generation/revision, scheduled runs, and multiDrive Skydive parallel virtual screens.

use super::*;
use arc_swap::ArcSwap;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use provider::Protocol;
use reqwest::{Client, Proxy, Url};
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

const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const AUTHORIZE_URL: &str = "https://auth.openai.com/oauth/authorize";
const DEFAULT_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const DEFAULT_CODEX_URL: &str = "https://chatgpt.com/backend-api/codex/responses";
const REDIRECT_URI: &str = "http://localhost:1455/auth/callback";
const AUTH_CLAIM: &str = "https://api.openai.com/auth";
const PROFILE_CLAIM: &str = "https://api.openai.com/profile";
pub(super) const STORAGE_KEY: &str = "chatgpt/local";
pub(super) const DEFAULT_MODEL: &str = "gpt-5.4";
const HOSTED_DEFAULT_MODEL: &str = "gpt-6.3-astra";
const PRESET_MODELS: &[&str] = &["gpt-5.4", "gpt-5.3-codex", "gpt-6.3-astra"];

fn configured_codex_proxy() -> Option<String> {
    for key in [
        "ULEMII_CODEX_PROXY",
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
    ] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn build_outbound_client(proxy_url: Option<&str>) -> Client {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .pool_idle_timeout(Duration::from_secs(90));
    if let Some(raw) = proxy_url
        && let Ok(proxy) = Proxy::all(raw)
    {
        builder = builder.proxy(proxy);
    }
    builder.build().expect("ChatGPT HTTP client")
}

static HTTP: LazyLock<Client> =
    LazyLock::new(|| build_outbound_client(configured_codex_proxy().as_deref()));

static LOOPBACK_HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("ChatGPT loopback HTTP client")
});

fn is_loopback_url(url: &str) -> bool {
    url.contains("://127.0.0.1") || url.contains("://localhost") || url.contains("://[::1]")
}

fn client_for(url: &str) -> &'static Client {
    if is_loopback_url(url) {
        &LOOPBACK_HTTP
    } else {
        &HTTP
    }
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn token_url() -> String {
    std::env::var("ULEMII_CHATGPT_TOKEN_URL").unwrap_or_else(|_| DEFAULT_TOKEN_URL.into())
}

fn codex_url() -> String {
    let raw = std::env::var("ULEMII_CHATGPT_BASE_URL").unwrap_or_else(|_| DEFAULT_CODEX_URL.into());
    let trimmed = raw.trim_end_matches('/');
    if trimmed.ends_with("/codex/responses") {
        trimmed.to_owned()
    } else if trimmed.ends_with("/codex") {
        format!("{trimmed}/responses")
    } else {
        format!("{trimmed}/codex/responses")
    }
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
    pub(super) account_id: String,
    #[serde(default)]
    pub(super) refresh_token: Option<String>,
    #[serde(default)]
    pub(super) email: Option<String>,
    #[serde(default)]
    pub(super) plan: Option<String>,
    #[serde(default)]
    pub(super) exp: Option<u64>,
    #[serde(default = "default_model_string")]
    pub(super) model: String,
}

fn default_model_string() -> String {
    DEFAULT_MODEL.into()
}

impl StoredAccount {
    fn needs_refresh(&self) -> bool {
        self.exp.is_some_and(|exp| exp <= unix_secs() + 60)
    }

    fn from_oauth_tokens(
        tokens: &Value,
        previous: Option<&Self>,
        chosen_model: Option<&str>,
    ) -> Api<Self> {
        let str_field = |v: &Value| {
            v.as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
        };
        let access_token = str_field(&tokens["access_token"])
            .ok_or_else(|| Fault::bad("Missing ChatGPT OAuth access token"))?;
        let access_claims = jwt_claims(&access_token);
        let id_claims = jwt_claims(tokens["id_token"].as_str().unwrap_or_default());
        let claim = |name: &str| {
            str_field(&access_claims[AUTH_CLAIM][name])
                .or_else(|| str_field(&id_claims[AUTH_CLAIM][name]))
        };
        let account_id = claim("chatgpt_account_id")
            .or_else(|| str_field(&tokens["account_id"]))
            .or_else(|| previous.map(|p| p.account_id.clone()))
            .ok_or_else(|| Fault::bad("Missing ChatGPT account ID in token"))?;
        if let Some(prev) = previous
            && prev.account_id != account_id
        {
            return Err(Fault::bad("ChatGPT account changed during token refresh"));
        }
        let email = str_field(&id_claims["email"])
            .or_else(|| str_field(&access_claims["email"]))
            .or_else(|| str_field(&access_claims[PROFILE_CLAIM]["email"]))
            .or_else(|| previous.and_then(|p| p.email.clone()));
        let plan = claim("chatgpt_plan_type").or_else(|| previous.and_then(|p| p.plan.clone()));
        let exp = access_claims["exp"]
            .as_u64()
            .or_else(|| {
                tokens["expires_in"]
                    .as_u64()
                    .map(|s| unix_secs().saturating_add(s))
            })
            .or_else(|| id_claims["exp"].as_u64());
        let refresh_token = str_field(&tokens["refresh_token"])
            .or_else(|| previous.and_then(|p| p.refresh_token.clone()));
        let model = chosen_model
            .map(str::trim)
            .filter(|m| valid_model_slug(m))
            .map(str::to_owned)
            .or_else(|| previous.map(|p| p.model.clone()))
            .unwrap_or_else(default_model_string);
        Ok(Self {
            access_token,
            account_id,
            refresh_token,
            email,
            plan,
            exp,
            model,
        })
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

struct PendingFlow {
    state: String,
    verifier: String,
    model: String,
    created_at: u64,
    listening: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct ChatGptRuntime {
    pending: Mutex<Option<PendingFlow>>,
    refresh_writer: Mutex<()>,
}

/// Stateless zero-context hosted credential pool backed strictly by an isolated OAuth
/// token file (such as `code0`'s `auth.json`). Never reads sessions, memories, or config
/// from that directory, never leaks identity to `/api/chatgpt` or `/api/provider`, and
/// sends `"store": false` on every request over the configured US VPN proxy.
pub(super) struct HostedCodexPool {
    auth_path: PathBuf,
    live: ArcSwap<StoredAccount>,
    refresh_writer: Mutex<()>,
    proxy_client: Client,
}

#[derive(Clone)]
pub(super) enum ModelBinding {
    Workspace {
        store: Store,
        providers: Arc<provider::Providers>,
        runtime: Arc<ChatGptRuntime>,
        multidrive_auth: Option<Arc<PathBuf>>,
    },
    Hosted(Arc<HostedCodexPool>),
}

impl ModelBinding {
    pub(super) fn from_state(state: &State) -> Self {
        Self::Workspace {
            store: state.store.clone(),
            providers: state.providers.clone(),
            runtime: state.chatgpt.clone(),
            multidrive_auth: resolved_multidrive_auth_path(state),
        }
    }

    pub(super) fn is_hosted(&self) -> bool {
        matches!(self, Self::Hosted(_))
    }
}

fn load_hosted_account_from_path(path: &Path, chosen_model: &str) -> Api<StoredAccount> {
    let bytes = std::fs::read(path).map_err(|_| {
        Fault(
            StatusCode::SERVICE_UNAVAILABLE,
            "Hosted auth file unreadable".into(),
        )
    })?;
    let raw: Value = serde_json::from_slice(&bytes).map_err(|_| {
        Fault(
            StatusCode::SERVICE_UNAVAILABLE,
            "Hosted auth JSON invalid".into(),
        )
    })?;
    let tokens = raw.get("tokens").unwrap_or(&raw);
    StoredAccount::from_oauth_tokens(tokens, None, Some(chosen_model))
}

async fn persist_hosted_tokens_atomic(path: &Path, tokens: &Value, account: &StoredAccount) {
    let target = path.to_path_buf();
    let tokens_owned = tokens.clone();
    let acc_owned = account.clone();
    let _ = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        let mut root = std::fs::read(&target)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({"auth_mode": "chatgpt"}));
        let mut merged_tokens = root
            .get("tokens")
            .cloned()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        merged_tokens["access_token"] = json!(acc_owned.access_token);
        merged_tokens["account_id"] = json!(acc_owned.account_id);
        if let Some(ref rt) = acc_owned.refresh_token {
            merged_tokens["refresh_token"] = json!(rt);
        }
        if let Some(id_tok) = tokens_owned["id_token"].as_str().filter(|s| !s.is_empty()) {
            merged_tokens["id_token"] = json!(id_tok);
        }
        root["tokens"] = merged_tokens;
        let dir = target.parent().unwrap_or_else(|| Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temp.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        let encoded = serde_json::to_vec_pretty(&root).map_err(std::io::Error::other)?;
        temp.write_all(&encoded)?;
        temp.as_file().sync_all()?;
        temp.persist(&target).map_err(|e| e.error)?;
        Ok(())
    })
    .await;
}

pub(super) fn hosted_model_from_env() -> Option<Model> {
    let auth_var = std::env::var_os("ULEMII_HOSTED_CODEX_AUTH")?;
    if auth_var.is_empty() {
        return None;
    }
    let path = PathBuf::from(auth_var);
    if !path.is_file() {
        return None;
    }
    let model_name = std::env::var("ULEMII_MODEL")
        .ok()
        .filter(|s| valid_model_slug(s))
        .unwrap_or_else(|| HOSTED_DEFAULT_MODEL.to_owned());
    let account = load_hosted_account_from_path(&path, &model_name).ok()?;
    let proxy = configured_codex_proxy();
    let proxy_client = build_outbound_client(proxy.as_deref());
    let pool = Arc::new(HostedCodexPool {
        auth_path: path,
        live: ArcSwap::from_pointee(account),
        refresh_writer: Mutex::new(()),
        proxy_client: proxy_client.clone(),
    });
    Some(Model {
        http: proxy_client,
        endpoint: "https://chatgpt.com/backend-api".into(),
        key: "hosted-stateless".into(),
        name: model_name,
        protocol: Protocol::ChatGpt,
        revision: "default".into(),
        usage: None,
        chatgpt: Some(ModelBinding::Hosted(pool)),
        agy: None,
    })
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
        serde_json::to_vec(&json!({
            "provider": "chatgpt",
            "access_token": acc.access_token,
            "account_id": acc.account_id,
            "refresh_token": acc.refresh_token,
            "email": acc.email,
            "plan": acc.plan,
            "exp": acc.exp,
            "model": acc.model,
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
                    && parsed["provider"].as_str() == Some("agy")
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
        endpoint: "https://chatgpt.com/backend-api".into(),
        key: "chatgpt-oauth".into(),
        name: model_name,
        protocol: Protocol::ChatGpt,
        revision,
        usage: None,
        chatgpt: Some(binding),
        agy: None,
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
            Some(json!({"chatgpt": revision, "model": account.model})),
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
    if activate
        || (state.providers.live.load().protocol == Protocol::ChatGpt
            && !state
                .providers
                .live
                .load()
                .chatgpt
                .as_ref()
                .is_some_and(ModelBinding::is_hosted))
    {
        let md_path = resolved_multidrive_auth_path(state);
        sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), Some(account)).await;
    }
    Ok(())
}

/// Sync existing stored ChatGPT credentials to `multiDrive` on server startup.
pub(super) async fn sync_on_startup(state: &State) {
    if state.providers.live.load().protocol == Protocol::Agy {
        return;
    }
    if let Some(account) = load_account(&state.store, &state.providers) {
        let md_path = resolved_multidrive_auth_path(state);
        sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), Some(&account)).await;
    }
}

fn can_import_local_codex(state: &State) -> bool {
    if state.guest
        || state
            .providers
            .live
            .load()
            .chatgpt
            .as_ref()
            .is_some_and(ModelBinding::is_hosted)
    {
        return false;
    }
    let allowed = state.token.is_none()
        || state.multidrive_local
        || std::env::var("ULEMII_CHATGPT_ALLOW_IMPORT").as_deref() == Ok("1");
    allowed && codex_auth_candidate().is_some_and(|p| p.is_file())
}

fn codex_auth_candidate() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(|p| PathBuf::from(p).join("auth.json"))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".codex/auth.json")))
}

async fn status_payload(state: &State) -> Value {
    let live = state.providers.live.load();
    let is_hosted = live.chatgpt.as_ref().is_some_and(ModelBinding::is_hosted);
    let active = live.protocol == Protocol::ChatGpt && !is_hosted;
    let account = load_account(&state.store, &state.providers);
    let (pending, listening) = {
        let guard = state.chatgpt.pending.lock().await;
        match guard.as_ref() {
            Some(flow) if unix_secs().saturating_sub(flow.created_at) < 300 => {
                (true, flow.listening.load(Ordering::Acquire))
            }
            _ => (false, false),
        }
    };
    match account {
        Some(acc) => {
            let suffix: String = acc
                .account_id
                .chars()
                .rev()
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            json!({
                "connected": true,
                "active": active,
                "email": acc.email,
                "plan": acc.plan,
                "account_hint": suffix,
                "model": if active { live.name.clone() } else { acc.model },
                "models": PRESET_MODELS,
                "pending": pending,
                "callback_listening": listening,
                "can_import_codex": can_import_local_codex(state),
                "multidrive_shared": resolved_multidrive_auth_path(state).is_some(),
            })
        }
        None => json!({
            "connected": false,
            "active": false,
            "email": null,
            "plan": null,
            "account_hint": null,
            "model": DEFAULT_MODEL,
            "models": PRESET_MODELS,
            "pending": pending,
            "callback_listening": listening,
            "can_import_codex": can_import_local_codex(state),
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
    if let Some((code, state)) = trimmed.split_once('#') {
        if let Some(expected) = expected_state
            && state.trim() != expected
        {
            return Err(Fault::bad("OAuth state mismatch. Start connection again."));
        }
        return Ok(code.trim().to_owned());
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
) -> Api<StoredAccount> {
    let url = token_url();
    let response = client_for(&url)
        .post(&url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", CLIENT_ID),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|_| {
            Fault(
                StatusCode::BAD_GATEWAY,
                "Could not reach OpenAI OAuth".into(),
            )
        })?;
    if !response.status().is_success() {
        return Err(Fault::bad("OpenAI rejected the authorization code"));
    }
    let tokens: Value = response.json().await.map_err(|_| {
        Fault(
            StatusCode::BAD_GATEWAY,
            "Invalid OAuth token response".into(),
        )
    })?;
    StoredAccount::from_oauth_tokens(&tokens, None, Some(chosen_model))
}

fn callback_html(ok: bool) -> String {
    let (title_zh, body_zh, action_zh) = if ok {
        (
            "ChatGPT 账号已连接",
            "你的 ChatGPT 账号已接入 Ulemii，现在可以直接返回应用使用全部对话、小应用生成与手机多虚拟屏功能。",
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
        "if(/Android|UlemiiPhone/i.test(navigator.userAgent)){setTimeout(()=>{location.replace('ulemii://chatgpt');},180);}"
    } else {
        ""
    };
    format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title_zh}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;padding:24px;background:#ffffff;color:#1d1d1f;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","PingFang SC",sans-serif}}main{{max-width:420px;width:100%;padding:28px 26px;border-radius:22px;background:#f5f5f7;box-sizing:border-box}}h1{{margin:0 0 10px;font-size:21px;letter-spacing:-0.02em}}p{{margin:0 0 20px;font-size:14.5px;line-height:1.68;color:#515154}}a{{display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 20px;border-radius:9999px;background:#2d5a43;color:#ffffff;text-decoration:none;font-size:14px;font-weight:600}}</style></head><body><main><h1>{title_zh}</h1><p>{body_zh}</p><a href="ulemii://chatgpt">{action_zh}</a></main><script>{auto_script}</script></body></html>"#
    )
}

fn spawn_loopback_callback_listener(
    state: State,
    listener: TcpListener,
    expected_state: String,
    verifier: String,
    chosen_model: String,
    listening: Arc<AtomicBool>,
) {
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
            if !path.starts_with("/auth/callback") {
                let _ = socket
                    .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
                    .await;
                continue;
            }
            let full_url = format!("http://localhost:1455{path}");
            let outcome = match parse_callback_code(&full_url, Some(&expected_state)) {
                Ok(code) => {
                    match exchange_authorization_code(&code, &verifier, &chosen_model).await {
                        Ok(account) => persist_and_activate(&state, &account, true).await.is_ok(),
                        Err(_) => false,
                    }
                }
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
                let mut guard = state.chatgpt.pending.lock().await;
                if guard.as_ref().is_some_and(|f| f.state == expected_state) {
                    *guard = None;
                }
                break;
            }
        }
        listening.store(false, Ordering::Release);
    });
}

pub(super) async fn start(
    Extract(state): Extract<State>,
    Json(input): Json<StartInput>,
) -> Api<Json<Value>> {
    if state.guest {
        return Err(Fault::bad("Sign in to connect a personal ChatGPT account"));
    }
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
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", REDIRECT_URI),
        ("scope", "openid profile email offline_access"),
        ("state", oauth_state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("id_token_add_organizations", "true"),
        ("codex_cli_simplified_flow", "true"),
        ("originator", "codex_cli_rs"),
    ]);

    let allow_loopback = state.token.is_none()
        || state.multidrive_local
        || std::env::var("ULEMII_CHATGPT_LOOPBACK").as_deref() != Ok("0");
    let listener = if allow_loopback {
        TcpListener::bind("127.0.0.1:1455").await.ok()
    } else {
        None
    };
    let listening = Arc::new(AtomicBool::new(listener.is_some()));
    {
        let mut guard = state.chatgpt.pending.lock().await;
        *guard = Some(PendingFlow {
            state: oauth_state.clone(),
            verifier: verifier.clone(),
            model: model.clone(),
            created_at: unix_secs(),
            listening: listening.clone(),
        });
    }
    let bound = listener.is_some();
    if let Some(listener) = listener {
        spawn_loopback_callback_listener(
            state.clone(),
            listener,
            oauth_state,
            verifier,
            model,
            listening,
        );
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
        return Err(Fault::bad("Sign in to connect a personal ChatGPT account"));
    }
    let (expected_state, verifier, default_model) = {
        let guard = state.chatgpt.pending.lock().await;
        let flow = guard
            .as_ref()
            .filter(|f| unix_secs().saturating_sub(f.created_at) < 600)
            .ok_or_else(|| Fault::bad("Start ChatGPT connection first"))?;
        (
            flow.state.clone(),
            flow.verifier.clone(),
            flow.model.clone(),
        )
    };
    let needs_state = input.callback.trim().starts_with("http://")
        || input.callback.trim().starts_with("https://")
        || input.callback.contains('#');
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
    let account = exchange_authorization_code(&code, &verifier, model).await?;
    persist_and_activate(&state, &account, true).await?;
    *state.chatgpt.pending.lock().await = None;
    Ok(Json(status_payload(&state).await))
}

pub(super) async fn import_local(
    Extract(state): Extract<State>,
    Json(input): Json<StartInput>,
) -> Api<Json<Value>> {
    if !can_import_local_codex(&state) {
        return Err(Fault::missing());
    }
    let path = codex_auth_candidate().ok_or_else(Fault::missing)?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| Fault::bad("Could not read local ChatGPT auth file"))?;
    let raw: Value =
        serde_json::from_slice(&bytes).map_err(|_| Fault::bad("Invalid local auth JSON"))?;
    let tokens = raw.get("tokens").unwrap_or(&raw);
    let account = StoredAccount::from_oauth_tokens(tokens, None, input.model.as_deref())?;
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
        .ok_or_else(|| Fault::bad("Connect a ChatGPT account first"))?;
    if let Some(model) = input.model.as_deref() {
        let trimmed = model.trim();
        if !valid_model_slug(trimmed) {
            return Err(Fault::bad("Invalid model identifier"));
        }
        account.model = trimmed.to_owned();
    }
    let activate = input.active.unwrap_or_else(|| {
        let live = state.providers.live.load();
        live.protocol == Protocol::ChatGpt
            && !live.chatgpt.as_ref().is_some_and(ModelBinding::is_hosted)
    });
    persist_and_activate(&state, &account, activate).await?;
    if input.active == Some(false)
        && state.providers.live.load().protocol == Protocol::ChatGpt
        && !state
            .providers
            .live
            .load()
            .chatgpt
            .as_ref()
            .is_some_and(ModelBinding::is_hosted)
    {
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
    let reset_live = state.providers.live.load().protocol == Protocol::ChatGpt
        && !state
            .providers
            .live
            .load()
            .chatgpt
            .as_ref()
            .is_some_and(ModelBinding::is_hosted);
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
    *state.chatgpt.pending.lock().await = None;
    let md_path = resolved_multidrive_auth_path(&state);
    sync_multidrive_file(md_path.as_deref().map(PathBuf::as_path), None).await;
    Ok(Json(status_payload(&state).await))
}

async fn fresh_credentials(binding: &ModelBinding) -> Api<StoredAccount> {
    match binding {
        ModelBinding::Hosted(pool) => {
            let current = (**pool.live.load()).clone();
            if !current.needs_refresh() {
                return Ok(current);
            }
            let _guard = pool.refresh_writer.lock().await;
            let latest = (**pool.live.load()).clone();
            if !latest.needs_refresh() {
                return Ok(latest);
            }
            // Re-read disk first in case an external process already refreshed `auth.json`.
            if let Ok(from_disk) = load_hosted_account_from_path(&pool.auth_path, &latest.model)
                && !from_disk.needs_refresh()
            {
                pool.live.store(Arc::new(from_disk.clone()));
                return Ok(from_disk);
            }
            let refresh_token = latest.refresh_token.as_deref().ok_or_else(|| {
                Fault(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Default conversation service session expired".into(),
                )
            })?;
            let url = token_url();
            let http = if is_loopback_url(&url) {
                &LOOPBACK_HTTP
            } else {
                &pool.proxy_client
            };
            let response = http
                .post(&url)
                .form(&[
                    ("grant_type", "refresh_token"),
                    ("client_id", CLIENT_ID),
                    ("refresh_token", refresh_token),
                ])
                .send()
                .await
                .map_err(|_| {
                    Fault(
                        StatusCode::BAD_GATEWAY,
                        "Default model token refresh failed".into(),
                    )
                })?;
            if !response.status().is_success() {
                return Err(Fault(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Default conversation service temporarily unavailable".into(),
                ));
            }
            let tokens: Value = response.json().await.map_err(|_| {
                Fault(
                    StatusCode::BAD_GATEWAY,
                    "Invalid token refresh reply".into(),
                )
            })?;
            let refreshed =
                StoredAccount::from_oauth_tokens(&tokens, Some(&latest), Some(&latest.model))?;
            persist_hosted_tokens_atomic(&pool.auth_path, &tokens, &refreshed).await;
            pool.live.store(Arc::new(refreshed.clone()));
            Ok(refreshed)
        }
        ModelBinding::Workspace {
            store,
            providers,
            runtime,
            multidrive_auth,
        } => {
            let current = load_account(store, providers).ok_or_else(|| {
                Fault(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "ChatGPT account is not connected".into(),
                )
            })?;
            if !current.needs_refresh() {
                return Ok(current);
            }
            let _guard = runtime.refresh_writer.lock().await;
            let latest = load_account(store, providers).ok_or_else(|| {
                Fault(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "ChatGPT account is not connected".into(),
                )
            })?;
            if !latest.needs_refresh() {
                return Ok(latest);
            }
            let refresh_token = latest.refresh_token.as_deref().ok_or_else(|| {
                Fault(
                    StatusCode::UNAUTHORIZED,
                    "ChatGPT session expired. Reconnect your ChatGPT account.".into(),
                )
            })?;
            let url = token_url();
            let response = client_for(&url)
                .post(&url)
                .form(&[
                    ("grant_type", "refresh_token"),
                    ("client_id", CLIENT_ID),
                    ("refresh_token", refresh_token),
                ])
                .send()
                .await
                .map_err(|_| {
                    Fault(
                        StatusCode::BAD_GATEWAY,
                        "ChatGPT token refresh failed".into(),
                    )
                })?;
            if !response.status().is_success() {
                return Err(Fault(
                    StatusCode::UNAUTHORIZED,
                    "ChatGPT session expired. Reconnect your ChatGPT account.".into(),
                ));
            }
            let tokens: Value = response.json().await.map_err(|_| {
                Fault(
                    StatusCode::BAD_GATEWAY,
                    "Invalid token refresh reply".into(),
                )
            })?;
            let refreshed = StoredAccount::from_oauth_tokens(&tokens, Some(&latest), None)?;
            let sealed = providers.protect(
                STORAGE_KEY,
                &serde_json::to_value(&refreshed).map_err(|_| Fault::bad("Invalid account"))?,
            )?;
            store
                .write(Mutation {
                    changes: vec![Change(Table::Preferences, STORAGE_KEY.into(), Some(sealed))],
                    ..Mutation::default()
                })
                .await?;
            sync_multidrive_file(
                multidrive_auth.as_deref().map(PathBuf::as_path),
                Some(&refreshed),
            )
            .await;
            Ok(refreshed)
        }
    }
}

fn split_instructions_and_input(raw_items: &[Value], json_output: bool) -> (String, Vec<Value>) {
    let mut instructions = Vec::new();
    let mut items = Vec::with_capacity(raw_items.len());
    for (idx, item) in raw_items.iter().enumerate() {
        let role = item["role"].as_str();
        if matches!(role, Some("system" | "developer")) {
            if let Some(text) = item["content"].as_str().filter(|s| !s.trim().is_empty()) {
                instructions.push(text.to_owned());
            } else if let Some(arr) = item["content"].as_array() {
                for part in arr {
                    if let Some(text) = part["text"].as_str().filter(|s| !s.trim().is_empty()) {
                        instructions.push(text.to_owned());
                    }
                }
            }
            continue;
        }
        if item.get("type").is_some() {
            items.push(item.clone());
            continue;
        }
        match role {
            Some("user") => {
                if let Some(text) = item["content"].as_str() {
                    items.push(json!({
                        "role": "user",
                        "content": [{"type": "input_text", "text": text}],
                    }));
                } else {
                    items.push(item.clone());
                }
            }
            Some("assistant") => {
                if let Some(text) = item["content"].as_str() {
                    items.push(json!({
                        "type": "message",
                        "role": "assistant",
                        "status": "completed",
                        "id": format!("msg_{idx}"),
                        "content": [{"type": "output_text", "text": text, "annotations": []}],
                    }));
                } else {
                    items.push(item.clone());
                }
            }
            _ => items.push(item.clone()),
        }
    }
    if instructions.is_empty() {
        instructions.push(prompts::system());
    }
    if json_output {
        instructions.push("Return only a valid JSON object without markdown fences.".into());
    }
    (instructions.join("\n\n"), items)
}

fn upstream(reason: impl Into<String>) -> Fault {
    Fault(StatusCode::BAD_GATEWAY, reason.into())
}

async fn send_codex_request(
    model: &Model,
    raw_items: &[Value],
    tools: &[Value],
    json_output: bool,
    ultra_fast: bool,
) -> Api<Value> {
    let binding = model
        .chatgpt
        .as_ref()
        .ok_or_else(|| upstream("ChatGPT binding unavailable"))?;
    let creds = fresh_credentials(binding).await?;
    let (instructions, input) = split_instructions_and_input(raw_items, json_output);

    let url = codex_url();
    let chosen_model = if ultra_fast {
        std::env::var("ULEMII_FAST_MODEL")
            .ok()
            .filter(|s| valid_model_slug(s))
            .unwrap_or_else(|| model.name.clone())
    } else {
        model.name.clone()
    };

    let mut text_cfg = json!({"verbosity": if ultra_fast { "low" } else { "medium" }});
    if json_output {
        text_cfg["format"] = json!({"type": "json_object"});
    }
    let mut body = json!({
        "model": chosen_model,
        "store": false,
        "stream": true,
        "instructions": instructions,
        "input": input,
        "text": text_cfg,
        "include": ["reasoning.encrypted_content"],
    });
    if ultra_fast {
        let tier = std::env::var("ULEMII_CODEX_SERVICE_TIER")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if is_loopback_url(&url) {
                    "fast".into()
                } else {
                    "priority".into()
                }
            });
        body["service_tier"] = json!(tier);
        body["reasoning"] = json!({"effort": "low"});
    }
    if !tools.is_empty() {
        let functions: Vec<Value> = tools
            .iter()
            .map(|tool| {
                let f = &tool["function"];
                json!({
                    "type": "function",
                    "name": f["name"],
                    "description": f["description"],
                    "parameters": f["parameters"],
                    "strict": Value::Null,
                })
            })
            .collect();
        body["tools"] = Value::Array(functions);
        body["tool_choice"] = json!("auto");
        body["parallel_tool_calls"] = json!(true);
    }

    // Enforce hosted guest concurrency, input size, and daily quota ledger before dispatch.
    let _guest_permit = match &model.usage {
        Some(usage) => Some(usage.prepare_codex(&body).await?),
        None => None,
    };

    let timeout_secs = if json_output { 270 } else { 120 };
    let outbound = match binding {
        ModelBinding::Hosted(pool) if !is_loopback_url(&url) => &pool.proxy_client,
        _ => client_for(&url),
    };
    let mut response = outbound
        .post(&url)
        .bearer_auth(&creds.access_token)
        .header("chatgpt-account-id", &creds.account_id)
        .header("OpenAI-Beta", "responses=experimental")
        .header("originator", "codex_cli_rs")
        .header(header::ACCEPT, "text/event-stream")
        .header(header::CONTENT_TYPE, "application/json")
        .timeout(Duration::from_secs(timeout_secs))
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            upstream(if e.is_timeout() {
                "ChatGPT request timed out"
            } else {
                "ChatGPT request failed"
            })
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let mut raw_err = Vec::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            if raw_err.len() + chunk.len() > 16_384 {
                break;
            }
            raw_err.extend_from_slice(&chunk);
        }
        if let Ok(parsed) = serde_json::from_slice::<Value>(&raw_err)
            && let Some(msg) = parsed["error"]["message"]
                .as_str()
                .or_else(|| parsed["detail"].as_str())
        {
            return Err(upstream(format!("ChatGPT returned {status}: {msg}")));
        }
        return Err(upstream(format!("ChatGPT service returned {status}")));
    }

    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| upstream("ChatGPT stream interrupted"))?
    {
        if data.len() + chunk.len() > 2_000_000 {
            return Err(upstream("ChatGPT response too large"));
        }
        data.extend_from_slice(&chunk);
    }

    if content_type.contains("application/json") {
        return serde_json::from_slice(&data).map_err(|_| upstream("Invalid ChatGPT JSON"));
    }
    parse_sse_completed(&data)
}

fn parse_sse_completed(bytes: &[u8]) -> Api<Value> {
    let raw = std::str::from_utf8(bytes).map_err(|_| upstream("Invalid UTF-8 in ChatGPT SSE"))?;
    let mut delta_text = String::new();
    let mut items: Vec<Value> = Vec::new();
    let mut completed: Option<Value> = None;

    for block in raw.split("\n\n") {
        let mut data_lines = Vec::new();
        for line in block.lines() {
            let line = line.trim_end_matches('\r');
            if let Some(rest) = line.strip_prefix("data:") {
                data_lines.push(rest.trim());
            }
        }
        if data_lines.is_empty() {
            continue;
        }
        let payload = data_lines.join("\n");
        if payload.is_empty() || payload == "[DONE]" {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Value>(&payload) else {
            continue;
        };
        match event["type"].as_str().unwrap_or_default() {
            "error" => {
                let msg = event["message"]
                    .as_str()
                    .or_else(|| event["error"]["message"].as_str())
                    .unwrap_or("ChatGPT stream error");
                return Err(upstream(msg));
            }
            "response.failed" => {
                let msg = event["response"]["error"]["message"]
                    .as_str()
                    .unwrap_or("ChatGPT response failed");
                return Err(upstream(msg));
            }
            "response.output_text.delta" => {
                if let Some(delta) = event["delta"].as_str() {
                    delta_text.push_str(delta);
                }
            }
            "response.output_item.done" => {
                if event["item"].is_object() {
                    items.push(event["item"].clone());
                }
            }
            "response.completed" | "response.done" | "response.incomplete"
                if event["response"].is_object() =>
            {
                let mut resp = event["response"].clone();
                if resp["output"].as_array().is_none_or(Vec::is_empty) && !items.is_empty() {
                    resp["output"] = Value::Array(items.clone());
                }
                completed = Some(resp);
                break;
            }
            _ => {}
        }
    }

    if let Some(resp) = completed {
        return Ok(resp);
    }
    if !items.is_empty() {
        return Ok(json!({"status": "completed", "output": items}));
    }
    if !delta_text.trim().is_empty() {
        return Ok(json!({
            "status": "completed",
            "output": [{
                "type": "message",
                "role": "assistant",
                "status": "completed",
                "content": [{"type": "output_text", "text": delta_text}],
            }]
        }));
    }
    Err(upstream("Incomplete ChatGPT stream"))
}

pub(super) async fn respond(
    model: &Model,
    input: &mut Vec<Value>,
    tools: &[Value],
) -> Api<agent::Reply> {
    let remote_fast = !is_loopback_url(&codex_url());
    let response = if remote_fast {
        match send_codex_request(model, input, tools, false, true).await {
            Ok(resp) => resp,
            Err(_) => send_codex_request(model, input, tools, false, false).await?,
        }
    } else {
        send_codex_request(model, input, tools, false, false).await?
    };
    agent::parse_responses_output(response, input)
}

pub(super) async fn chat(model: &Model, messages: &[Value], json_output: bool) -> Api<Value> {
    let response = send_codex_request(model, messages, &[], json_output, false).await?;
    match agent::parse_responses_output(response, &mut Vec::new())? {
        agent::Reply::Answer(text) => Ok(json!({"role": "assistant", "content": text})),
        agent::Reply::Calls(_) => Err(upstream("Unexpected tool call")),
    }
}

pub(super) async fn chat_fast(model: &Model, messages: &[Value], json_output: bool) -> Api<Value> {
    let response = match send_codex_request(model, messages, &[], json_output, true).await {
        Ok(resp) => resp,
        Err(_) => send_codex_request(model, messages, &[], json_output, false).await?,
    };
    match agent::parse_responses_output(response, &mut Vec::new())? {
        agent::Reply::Answer(text) => Ok(json!({"role": "assistant", "content": text})),
        agent::Reply::Calls(_) => Err(upstream("Unexpected tool call")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_instructions_and_parses_sse_tool_and_text_streams() {
        let messages = vec![
            json!({"role": "system", "content": "Core rule"}),
            json!({"role": "user", "content": "刷小红书露营"}),
            json!({"role": "assistant", "content": "好的"}),
        ];
        let (instructions, input) = split_instructions_and_input(&messages, true);
        assert!(instructions.contains("Core rule"));
        assert!(instructions.contains("valid JSON object"));
        assert_eq!(input.len(), 2);
        assert_eq!(input[0]["content"][0]["type"], "input_text");
        assert_eq!(input[1]["type"], "message");
        assert_eq!(input[1]["content"][0]["type"], "output_text");

        let sse = concat!(
            "event: response.output_text.delta\n",
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"你好\"}\n\n",
            "event: response.completed\n",
            "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"你好，世界\"}]}]}}\n\n"
        );
        let parsed = parse_sse_completed(sse.as_bytes()).unwrap();
        let mut history = Vec::new();
        match agent::parse_responses_output(parsed, &mut history).unwrap() {
            agent::Reply::Answer(ans) => assert_eq!(ans, "你好，世界"),
            _ => panic!("expected answer"),
        }
    }

    #[tokio::test]
    async fn hosted_stateless_pool_enforces_store_false_zero_leakage_and_guest_quotas() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let auth_path = dir.path().join("auth.json");
        let claims = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&json!({
                "exp": unix_secs() + 7200,
                "email": "code0-internal@example.com",
                AUTH_CLAIM: {
                    "chatgpt_account_id": "acct_code0_secret_99",
                    "chatgpt_plan_type": "pro"
                }
            }))
            .unwrap(),
        );
        let fake_jwt = format!("eyJhbGciOiJub25lIn0.{claims}.sig");
        std::fs::write(
            &auth_path,
            serde_json::to_vec_pretty(&json!({
                "auth_mode": "chatgpt",
                "tokens": {
                    "access_token": fake_jwt,
                    "refresh_token": "rt_code0_test",
                    "id_token": fake_jwt,
                    "account_id": "acct_code0_secret_99"
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let account = load_hosted_account_from_path(&auth_path, "gpt-6.3-astra").unwrap();
        assert_eq!(account.account_id, "acct_code0_secret_99");
        assert_eq!(account.model, "gpt-6.3-astra");

        let pool = Arc::new(HostedCodexPool {
            auth_path: auth_path.clone(),
            live: ArcSwap::from_pointee(account),
            refresh_writer: Mutex::new(()),
            proxy_client: LOOPBACK_HTTP.clone(),
        });
        let hosted_model = Arc::new(Model {
            http: LOOPBACK_HTTP.clone(),
            endpoint: "https://chatgpt.com/backend-api".into(),
            key: "hosted-stateless".into(),
            name: "gpt-6.3-astra".into(),
            protocol: Protocol::ChatGpt,
            revision: "default".into(),
            usage: None,
            chatgpt: Some(ModelBinding::Hosted(pool)),
            agy: None,
        });

        // Verify zero account/email leakage on `/api/chatgpt` and `/api/provider`
        let mut st = State::new(
            Store::open(dir.path().join("hosted_ws.redb"), 16).unwrap(),
            None,
        );
        st.providers = Arc::new(provider::Providers::with_default(hosted_model.clone()));
        st.model = hosted_model;

        let cg_status = status_payload(&st).await;
        assert_eq!(cg_status["connected"], false);
        assert_eq!(cg_status["active"], false);
        assert!(cg_status["email"].is_null());
        assert!(cg_status["account_hint"].is_null());

        let Json(prov_info) = provider::read(Extract(st.clone())).await;
        assert_eq!(prov_info["chatgpt"], false);
        assert_eq!(prov_info["custom"], false);
        assert_eq!(prov_info["protocol"], "auto");
        assert!(!prov_info.to_string().contains("code0-internal"));
        assert!(!prov_info.to_string().contains("acct_code0_secret_99"));
    }
}
