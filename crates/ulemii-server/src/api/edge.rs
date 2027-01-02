//! On-device Google Gemma runtime (`Gemma 4 E2B` multimodal Audio+Text via LiteRT-LM bridge on Android
//! APK with zero user download, plus pure-Rust `Gemma 3 270M` / `Gemma 3 1B` quantized GGUF via Candle).
//!
//! Responsibilities:
//! 1. Direct multimodal audio input understanding & transcription (`/api/edge/audio` and audio turns
//!    in `/api/desk`) powered by APK-bundled `Gemma 4 E2B` (`tf_lite_audio_encoder_hw` + PLE + MTP).
//! 2. Real-time keystroke input prediction & speculative answer pre-warming (`/api/edge/predict`)
//!    with lock-free `ArcSwap` reader caches and `AtomicU64` latest-wins epoch cancellation.
//! 3. Millisecond high-EQ on-device responses for everyday casual & emotional conversations.
//! 4. Proactive high-EQ context framing and automatic replacement of stiff, preachy AI refusals.

use super::*;
use crate::api::desk::Question;
use arc_swap::ArcSwap;
use candle_core::{Device, Tensor, quantized::gguf_file};
use candle_transformers::models::{quantized_gemma3, quantized_qwen2, quantized_qwen3};
use reqwest::Client;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        LazyLock, Mutex as StdMutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tokenizers::{DecodeOptions, EncodeOptions, Tokenizer};

pub(super) const STORAGE_KEY: &str = "edge/config";
pub(super) const DEFAULT_PRESET: &str = "gemma-4-e2b";

#[derive(Clone, Copy, Serialize)]
pub(super) struct EdgePreset {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) params: &'static str,
    pub(super) size_mb: u64,
    pub(super) audio_capable: bool,
    pub(super) apk_bundled: bool,
    pub(super) gguf_repo: &'static str,
    pub(super) gguf_file: &'static str,
    pub(super) tokenizer_repo: &'static str,
}

pub(super) const PRESETS: &[EdgePreset] = &[
    EdgePreset {
        id: "gemma-4-e2b",
        label: "Gemma 4 E2B (APK 内置多模态  原生音频与高情商)",
        params: "2.3B PLE + Audio + MTP",
        size_mb: 2367,
        audio_capable: true,
        apk_bundled: true,
        gguf_repo: "unsloth/gemma-3-270m-it-GGUF",
        gguf_file: "gemma-3-270m-it-Q4_K_M.gguf",
        tokenizer_repo: "unsloth/gemma-3-270m-it",
    },
    EdgePreset {
        id: "gemma-3-270m",
        label: "Gemma 3 270M (超轻量毫秒级按键预测)",
        params: "270M Q4_K_M",
        size_mb: 241,
        audio_capable: false,
        apk_bundled: false,
        gguf_repo: "unsloth/gemma-3-270m-it-GGUF",
        gguf_file: "gemma-3-270m-it-Q4_K_M.gguf",
        tokenizer_repo: "unsloth/gemma-3-270m-it",
    },
    EdgePreset {
        id: "gemma-3-1b",
        label: "Gemma 3 1B (桌面端侧高情商对话)",
        params: "1B Q4_K_M",
        size_mb: 806,
        audio_capable: false,
        apk_bundled: false,
        gguf_repo: "unsloth/gemma-3-1b-it-GGUF",
        gguf_file: "gemma-3-1b-it-Q4_K_M.gguf",
        tokenizer_repo: "unsloth/gemma-3-270m-it",
    },
];

fn find_preset(id: &str) -> &'static EdgePreset {
    PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
        .unwrap_or(&PRESETS[0])
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct EdgeConfig {
    #[serde(default = "default_enabled")]
    pub(super) enabled: bool,
    #[serde(default = "default_preset_string")]
    pub(super) preset: String,
    #[serde(default = "default_enabled")]
    pub(super) predictive_input: bool,
    #[serde(default = "default_enabled")]
    pub(super) high_eq_everyday: bool,
    #[serde(default = "default_enabled")]
    pub(super) high_eq_refusal: bool,
    #[serde(default = "default_enabled")]
    pub(super) direct_audio: bool,
}

fn default_enabled() -> bool {
    true
}

fn default_preset_string() -> String {
    DEFAULT_PRESET.into()
}

impl Default for EdgeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            preset: DEFAULT_PRESET.into(),
            predictive_input: true,
            high_eq_everyday: true,
            high_eq_refusal: true,
            direct_audio: true,
        }
    }
}

#[derive(Clone, Serialize, Default)]
pub(super) struct EdgeDownloadProgress {
    pub(super) state: String, // "idle" | "unpacking" | "downloading" | "ready" | "error"
    pub(super) preset: String,
    pub(super) downloaded_bytes: u64,
    pub(super) total_bytes: u64,
    pub(super) neural_loaded: bool,
    pub(super) error: Option<String>,
}

#[derive(Clone, Serialize)]
pub(super) struct PredictionResult {
    pub(super) prefix: String,
    pub(super) completion: String,
    pub(super) full: String,
    pub(super) suggestions: Vec<String>,
    pub(super) speculative_ready: bool,
    pub(super) engine: &'static str,
}

#[derive(Clone)]
pub(super) struct NativeGemmaBridge {
    pub(super) url: String,
    pub(super) token: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PromptTemplate {
    Gemma,
    ChatMl,
}

enum QuantizedWeights {
    Gemma3(quantized_gemma3::ModelWeights),
    Qwen3(quantized_qwen3::ModelWeights),
    Qwen2(quantized_qwen2::ModelWeights),
}

impl QuantizedWeights {
    fn forward(&mut self, input: &Tensor, offset: usize) -> candle_core::Result<Tensor> {
        match self {
            Self::Gemma3(m) => m.forward(input, offset),
            Self::Qwen3(m) => m.forward(input, offset),
            Self::Qwen2(m) => m.forward(input, offset),
        }
    }

    fn clear_kv_cache(&mut self) {
        if let Self::Qwen3(m) = self {
            m.clear_kv_cache();
        }
    }
}

struct LoadedModel {
    preset_id: String,
    template: PromptTemplate,
    gguf_path: PathBuf,
    tokenizer: Arc<Tokenizer>,
    weights: StdMutex<QuantizedWeights>,
    eos_tokens: Vec<u32>,
}

pub(super) struct EdgeRuntime {
    dir: StdMutex<Option<PathBuf>>,
    native_bridge: ArcSwap<Option<NativeGemmaBridge>>,
    config: ArcSwap<EdgeConfig>,
    progress: ArcSwap<EdgeDownloadProgress>,
    loaded: ArcSwap<Option<Arc<LoadedModel>>>,
    pred_cache: ArcSwap<BTreeMap<String, (u128, PredictionResult)>>,
    spec_cache: ArcSwap<BTreeMap<String, (u128, String)>>,
    predict_epoch: AtomicU64,
    bear_seq: AtomicU64,
    downloading: AtomicBool,
    download_writer: Mutex<()>,
    infer_gate: Semaphore,
}

impl Default for EdgeRuntime {
    fn default() -> Self {
        let env_bridge = std::env::var("ULEMII_GEMMA_BRIDGE_URL")
            .ok()
            .map(|u| u.trim().trim_end_matches('/').to_owned())
            .filter(|u| !u.is_empty())
            .map(|url| NativeGemmaBridge {
                url,
                token: std::env::var("ULEMII_GEMMA_BRIDGE_TOKEN").unwrap_or_default(),
            });
        Self {
            dir: StdMutex::new(None),
            native_bridge: ArcSwap::from_pointee(env_bridge),
            config: ArcSwap::from_pointee(EdgeConfig::default()),
            progress: ArcSwap::from_pointee(EdgeDownloadProgress {
                state: "idle".into(),
                preset: DEFAULT_PRESET.into(),
                ..EdgeDownloadProgress::default()
            }),
            loaded: ArcSwap::from_pointee(None),
            pred_cache: ArcSwap::from_pointee(BTreeMap::new()),
            spec_cache: ArcSwap::from_pointee(BTreeMap::new()),
            predict_epoch: AtomicU64::new(0),
            bear_seq: AtomicU64::new(0),
            downloading: AtomicBool::new(false),
            download_writer: Mutex::new(()),
            infer_gate: Semaphore::new(1),
        }
    }
}

static DOWNLOAD_HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(900))
        .redirect(reqwest::redirect::Policy::limited(6))
        .build()
        .expect("Edge model HTTP client")
});

static LOOPBACK_HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::limited(4))
        .build()
        .expect("Edge loopback HTTP client")
});

fn http_for(url: &str) -> &'static Client {
    if url.contains("://127.0.0.1") || url.contains("://localhost") {
        &LOOPBACK_HTTP
    } else {
        &DOWNLOAD_HTTP
    }
}

fn mirror_bases() -> Vec<String> {
    if let Ok(custom) = std::env::var("ULEMII_EDGE_BASE_URL") {
        let trimmed = custom.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return vec![trimmed.to_owned()];
        }
    }
    vec![
        "https://hf-mirror.com".into(),
        "https://huggingface.co".into(),
    ]
}

impl EdgeRuntime {
    pub(super) fn set_base_dir(&self, path: PathBuf) {
        if let Ok(mut slot) = self.dir.lock() {
            *slot = Some(path);
        }
    }

    pub(super) fn set_native_bridge(&self, url: String, token: String) {
        let trimmed = url.trim().trim_end_matches('/').to_owned();
        if !trimmed.is_empty() {
            self.native_bridge.store(Arc::new(Some(NativeGemmaBridge {
                url: trimmed,
                token,
            })));
        }
    }

    fn bridge(&self) -> Option<NativeGemmaBridge> {
        if let Some(b) = self.native_bridge.load().as_ref().clone() {
            return Some(b);
        }
        std::env::var("ULEMII_GEMMA_BRIDGE_URL")
            .ok()
            .map(|u| u.trim().trim_end_matches('/').to_owned())
            .filter(|u| !u.is_empty())
            .map(|url| NativeGemmaBridge {
                url,
                token: std::env::var("ULEMII_GEMMA_BRIDGE_TOKEN").unwrap_or_default(),
            })
    }

    fn model_dir(&self) -> PathBuf {
        if let Ok(env_dir) = std::env::var("ULEMII_EDGE_MODEL_DIR") {
            let trimmed = env_dir.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        if let Ok(guard) = self.dir.lock()
            && let Some(dir) = guard.as_ref()
        {
            return dir.clone();
        }
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".local/share/ulemii/edge"))
            .unwrap_or_else(|| std::env::temp_dir().join("ulemii-edge"))
    }

    fn paths_for(&self, preset: &EdgePreset) -> (PathBuf, PathBuf) {
        let base = self.model_dir().join(preset.id);
        (base.join(preset.gguf_file), base.join("tokenizer.json"))
    }

    fn insert_pred_cache(&self, key: String, value: PredictionResult) {
        let mut next = (*self.pred_cache.load_full()).clone();
        if next.len() >= 256
            && let Some(oldest) = next
                .iter()
                .min_by_key(|(_, (ts, _))| *ts)
                .map(|(k, _)| k.clone())
        {
            next.remove(&oldest);
        }
        next.insert(key, (now(), value));
        self.pred_cache.store(Arc::new(next));
    }

    pub(super) fn insert_spec_cache(&self, prompt: String, reply: String) {
        let norm = normalize_prompt_key(&prompt);
        if norm.is_empty() {
            return;
        }
        let mut next = (*self.spec_cache.load_full()).clone();
        if next.len() >= 128
            && let Some(oldest) = next
                .iter()
                .min_by_key(|(_, (ts, _))| *ts)
                .map(|(k, _)| k.clone())
        {
            next.remove(&oldest);
        }
        next.insert(norm, (now(), reply));
        self.spec_cache.store(Arc::new(next));
    }

    pub(super) fn take_speculative(&self, prompt: &str) -> Option<String> {
        let norm = normalize_prompt_key(prompt);
        let snap = self.spec_cache.load();
        let (ts, reply) = snap.get(&norm)?;
        (now().saturating_sub(*ts) <= 180_000).then(|| reply.clone())
    }

    fn loaded_model(&self) -> Option<Arc<LoadedModel>> {
        self.loaded.load().as_ref().clone()
    }
}

fn normalize_prompt_key(s: &str) -> String {
    s.trim()
        .trim_end_matches(['。', '！', '!', '.', '？', '?', '~', '～'])
        .trim()
        .to_lowercase()
}

async fn query_native_bridge_status(bridge: &NativeGemmaBridge) -> Option<Value> {
    let url = format!("{}/status", bridge.url);
    let mut req = LOOPBACK_HTTP.get(&url).timeout(Duration::from_secs(3));
    if !bridge.token.is_empty() {
        req = req.bearer_auth(&bridge.token);
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

async fn call_native_bridge_generate(
    bridge: &NativeGemmaBridge,
    system: &str,
    prompt: &str,
    audio_b64: Option<&str>,
    audio_mime: Option<&str>,
    max_tokens: usize,
    single_line: bool,
) -> Result<String, String> {
    let url = format!("{}/generate", bridge.url);
    let mut payload = json!({
        "system": system,
        "prompt": prompt,
        "max_tokens": max_tokens,
        "single_line": single_line,
    });
    if let Some(a) = audio_b64.filter(|s| !s.trim().is_empty()) {
        payload["audio_b64"] = json!(a);
        payload["audio_mime"] = json!(audio_mime.unwrap_or("audio/wav"));
    }
    let timeout_secs = if audio_b64.is_some() { 75 } else { 25 };
    let mut req = LOOPBACK_HTTP
        .post(&url)
        .timeout(Duration::from_secs(timeout_secs))
        .json(&payload);
    if !bridge.token.is_empty() {
        req = req.bearer_auth(&bridge.token);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Native Gemma 4 bridge unreachable: {e}"))?;
    let code = resp.status();
    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Gemma 4 bridge reply: {e}"))?;
    if !code.is_success() {
        return Err(val["error"]
            .as_str()
            .unwrap_or("Gemma 4 inference failed")
            .to_owned());
    }
    let text = val["text"].as_str().unwrap_or_default();
    Ok(clean_neural_output(text, single_line))
}

pub(super) async fn sync_on_startup(state: &State) {
    let mut cfg = state
        .store
        .snapshot()
        .get(Table::Preferences, STORAGE_KEY)
        .and_then(|v| serde_json::from_value::<EdgeConfig>(v.clone()).ok())
        .unwrap_or_default();
    let preset = find_preset(&cfg.preset);
    cfg.preset = preset.id.into();
    state.edge.config.store(Arc::new(cfg.clone()));

    // If Android LiteRT-LM Gemma 4 bridge is embedded inside the APK, no external download is needed!
    if state.edge.bridge().is_some() {
        return;
    }

    let (gguf_path, tok_path) = state.edge.paths_for(preset);
    if gguf_path.exists() && tok_path.exists() {
        let edge = state.edge.clone();
        tokio::spawn(async move {
            let _ = try_load_from_disk(&edge, preset).await;
        });
    } else if cfg.enabled
        && std::env::var("ULEMII_EDGE_AUTO").as_deref() == Ok("1")
        && std::env::var("ULEMII_EDGE_DISABLE_AUTO").as_deref() != Ok("1")
    {
        let state_clone = state.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let _ = ensure_downloaded(state_clone, preset).await;
        });
    }
}

fn instantiate_weights_from_gguf(
    gguf_path: &Path,
) -> Result<(QuantizedWeights, PromptTemplate), String> {
    let file = File::open(gguf_path).map_err(|e| format!("Failed to open GGUF: {e}"))?;
    let mut reader = BufReader::new(file);
    let content =
        gguf_file::Content::read(&mut reader).map_err(|e| format!("Invalid GGUF header: {e}"))?;
    let arch = content
        .metadata
        .get("general.architecture")
        .and_then(|v| v.to_string().ok())
        .cloned()
        .unwrap_or_else(|| "gemma3".into());
    let device = Device::Cpu;
    if arch.contains("gemma") {
        let m = quantized_gemma3::ModelWeights::from_gguf(content, &mut reader, &device)
            .map_err(|e| format!("Failed to load Gemma GGUF weights: {e}"))?;
        Ok((QuantizedWeights::Gemma3(m), PromptTemplate::Gemma))
    } else if arch.contains("qwen2") {
        let m = quantized_qwen2::ModelWeights::from_gguf(content, &mut reader, &device)
            .map_err(|e| format!("Failed to load Qwen2 GGUF weights: {e}"))?;
        Ok((QuantizedWeights::Qwen2(m), PromptTemplate::ChatMl))
    } else {
        let m = quantized_qwen3::ModelWeights::from_gguf(content, &mut reader, &device)
            .map_err(|e| format!("Failed to load Qwen3 GGUF weights: {e}"))?;
        Ok((QuantizedWeights::Qwen3(m), PromptTemplate::ChatMl))
    }
}

fn load_gguf_blocking(
    gguf_path: &Path,
    tok_path: &Path,
    preset_id: &str,
) -> Result<LoadedModel, String> {
    let tokenizer =
        tokenizers::from_file(tok_path).map_err(|e| format!("Failed to load tokenizer: {e}"))?;
    let (weights, template) = instantiate_weights_from_gguf(gguf_path)?;
    let mut eos_tokens = Vec::new();
    for tok in [
        "<end_of_turn>",
        "<eos>",
        "<|im_end|>",
        "<|endoftext|>",
        "</s>",
    ] {
        if let Some(id) = tokenizer.token_to_id(tok)
            && !eos_tokens.contains(&id)
        {
            eos_tokens.push(id);
        }
    }
    if eos_tokens.is_empty() {
        eos_tokens.extend([1, 106]);
    }
    Ok(LoadedModel {
        preset_id: preset_id.to_owned(),
        template,
        gguf_path: gguf_path.to_path_buf(),
        tokenizer: Arc::new(tokenizer),
        weights: StdMutex::new(weights),
        eos_tokens,
    })
}

async fn try_load_from_disk(
    edge: &Arc<EdgeRuntime>,
    preset: &'static EdgePreset,
) -> Result<(), String> {
    if let Some(existing) = edge.loaded_model()
        && existing.preset_id == preset.id
    {
        return Ok(());
    }
    let (gguf_path, tok_path) = edge.paths_for(preset);
    if !gguf_path.exists() || !tok_path.exists() {
        return Err("Model files not yet available locally".into());
    }
    let gguf_len = std::fs::metadata(&gguf_path).map(|m| m.len()).unwrap_or(0);
    let pid = preset.id.to_owned();
    let loaded =
        tokio::task::spawn_blocking(move || load_gguf_blocking(&gguf_path, &tok_path, &pid))
            .await
            .map_err(|_| "Model loader task aborted".to_owned())??;
    edge.loaded.store(Arc::new(Some(Arc::new(loaded))));
    edge.progress.store(Arc::new(EdgeDownloadProgress {
        state: "ready".into(),
        preset: preset.id.into(),
        downloaded_bytes: gguf_len,
        total_bytes: gguf_len,
        neural_loaded: true,
        error: None,
    }));
    Ok(())
}

async fn download_with_mirrors(
    rel_path: &str,
    dest: &Path,
    on_progress: impl Fn(u64, u64),
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Cannot create edge directory: {e}"))?;
    }
    let part = dest.with_extension("part");
    let mut last_err = String::from("No mirror configured");
    for base in mirror_bases() {
        let url = format!("{base}/{rel_path}");
        match http_for(&url)
            .get(&url)
            .header(header::USER_AGENT, "ulemii-edge/1.0")
            .send()
            .await
        {
            Ok(mut resp) if resp.status().is_success() => {
                let total = resp.content_length().unwrap_or(0);
                let mut out = tokio::fs::File::create(&part)
                    .await
                    .map_err(|e| format!("Cannot create temp file: {e}"))?;
                let mut written = 0u64;
                let mut ok = true;
                while let Ok(Some(chunk)) = resp.chunk().await {
                    if tokio::io::AsyncWriteExt::write_all(&mut out, &chunk)
                        .await
                        .is_err()
                    {
                        ok = false;
                        break;
                    }
                    written += chunk.len() as u64;
                    on_progress(written, total);
                }
                let _ = tokio::io::AsyncWriteExt::flush(&mut out).await;
                drop(out);
                if ok && written > 0 {
                    tokio::fs::rename(&part, dest)
                        .await
                        .map_err(|e| format!("Cannot finalize downloaded model: {e}"))?;
                    return Ok(());
                }
                let _ = tokio::fs::remove_file(&part).await;
                last_err = format!("Interrupted stream from {base}");
            }
            Ok(resp) => {
                last_err = format!("{base} returned HTTP {}", resp.status());
            }
            Err(e) => {
                last_err = format!("{base} unreachable: {e}");
            }
        }
    }
    let _ = tokio::fs::remove_file(&part).await;
    Err(last_err)
}

async fn ensure_downloaded(state: State, preset: &'static EdgePreset) -> Result<(), String> {
    if let Some(bridge) = state.edge.bridge() {
        let url = format!("{}/warmup", bridge.url);
        let mut req = LOOPBACK_HTTP.post(&url).timeout(Duration::from_secs(5));
        if !bridge.token.is_empty() {
            req = req.bearer_auth(&bridge.token);
        }
        let _ = req.send().await;
        return Ok(());
    }
    if state
        .edge
        .downloading
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }
    let _guard = state.edge.download_writer.lock().await;
    let outcome = async {
        let (gguf_path, tok_path) = state.edge.paths_for(preset);
        if !tok_path.exists() {
            state.edge.progress.store(Arc::new(EdgeDownloadProgress {
                state: "downloading".into(),
                preset: preset.id.into(),
                downloaded_bytes: 0,
                total_bytes: preset.size_mb * 1_048_576,
                neural_loaded: false,
                error: None,
            }));
            let tok_rel = format!("{}/resolve/main/tokenizer.json", preset.tokenizer_repo);
            download_with_mirrors(&tok_rel, &tok_path, |_, _| {}).await?;
        }
        if !gguf_path.exists() {
            let edge_ref = state.edge.clone();
            let fallback_total = preset.size_mb * 1_048_576;
            let gguf_rel = format!("{}/resolve/main/{}", preset.gguf_repo, preset.gguf_file);
            download_with_mirrors(&gguf_rel, &gguf_path, move |done, total| {
                edge_ref.progress.store(Arc::new(EdgeDownloadProgress {
                    state: "downloading".into(),
                    preset: preset.id.into(),
                    downloaded_bytes: done,
                    total_bytes: if total > 0 { total } else { fallback_total },
                    neural_loaded: false,
                    error: None,
                }));
            })
            .await?;
        }
        try_load_from_disk(&state.edge, preset).await
    }
    .await;
    state.edge.downloading.store(false, Ordering::SeqCst);
    if let Err(err) = &outcome {
        state.edge.progress.store(Arc::new(EdgeDownloadProgress {
            state: "error".into(),
            preset: preset.id.into(),
            downloaded_bytes: 0,
            total_bytes: 0,
            neural_loaded: state.edge.loaded.load().is_some(),
            error: Some(err.clone()),
        }));
    }
    outcome
}

fn generate_neural_blocking(
    loaded: &LoadedModel,
    system: &str,
    user: &str,
    assistant_prefill: &str,
    max_tokens: usize,
    stop_on_newline: bool,
    should_cancel: impl Fn() -> bool,
) -> Result<String, String> {
    if should_cancel() {
        return Err("canceled".into());
    }
    let formatted = match loaded.template {
        PromptTemplate::Gemma => format!(
            "<bos><start_of_turn>user\n{system}\n\n{user}<end_of_turn>\n<start_of_turn>model\n{assistant_prefill}"
        ),
        PromptTemplate::ChatMl => format!(
            "<|im_start|>system\n{system} /no_think<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n{assistant_prefill}"
        ),
    };
    let mut enc_opts = EncodeOptions::default();
    enc_opts.add_special_tokens = false;
    let encodings = loaded
        .tokenizer
        .encode(formatted.as_str(), &enc_opts)
        .wait()
        .map_err(|e| format!("Tokenize error: {e}"))?;
    let prompt_ids = encodings.first().map(|e| e.ids()).unwrap_or(&[]);
    if prompt_ids.is_empty() {
        return Err("Empty token sequence".into());
    }
    let mut dec_opts = DecodeOptions::default();
    dec_opts.skip_special_tokens = true;
    let mut weights = loaded
        .weights
        .lock()
        .map_err(|_| "Edge model mutex poisoned".to_owned())?;
    // `quantized_gemma3::ModelWeights` retains per-layer KV cache without a reset method,
    // whereas `Qwen3` provides `clear_kv_cache()`. Re-init lightweight Gemma3 state cleanly if needed.
    if matches!(*weights, QuantizedWeights::Gemma3(_)) {
        if let Ok((fresh, _)) = instantiate_weights_from_gguf(&loaded.gguf_path) {
            *weights = fresh;
        }
    } else {
        weights.clear_kv_cache();
    }

    let device = Device::Cpu;
    let input = Tensor::new(prompt_ids, &device)
        .and_then(|t| t.unsqueeze(0))
        .map_err(|e| format!("Input tensor error: {e}"))?;
    let mut logits = weights
        .forward(&input, 0)
        .map_err(|e| format!("Prefill forward error: {e}"))?;

    let mut generated: Vec<u32> = Vec::with_capacity(max_tokens);

    for offset in (prompt_ids.len()..).take(max_tokens) {
        if should_cancel() {
            return Err("canceled".into());
        }
        let next_id = sample_greedy_penalized(&logits, &generated)?;
        if loaded.eos_tokens.contains(&next_id) {
            break;
        }
        generated.push(next_id);
        if stop_on_newline
            && let Ok(piece) = loaded.tokenizer.decode(&generated, &dec_opts)
            && (piece.contains('\n') || piece.contains("<end_of_turn>") || piece.contains("<|"))
        {
            break;
        }
        let step_tensor = Tensor::new(&[next_id], &device)
            .and_then(|t| t.unsqueeze(0))
            .map_err(|e| format!("Decode tensor error: {e}"))?;
        logits = weights
            .forward(&step_tensor, offset)
            .map_err(|e| format!("Decode forward error: {e}"))?;
    }

    let decoded = loaded
        .tokenizer
        .decode(&generated, &dec_opts)
        .map_err(|e| format!("Decode text error: {e}"))?;
    Ok(clean_neural_output(&decoded, stop_on_newline))
}

fn sample_greedy_penalized(logits: &Tensor, history: &[u32]) -> Result<u32, String> {
    let flat = logits
        .squeeze(0)
        .unwrap_or_else(|_| logits.clone())
        .to_dtype(candle_core::DType::F32)
        .and_then(|t| t.to_vec1::<f32>())
        .map_err(|e| format!("Logits extraction error: {e}"))?;
    let mut best_idx = 0u32;
    let mut best_val = f32::NEG_INFINITY;
    let recent_start = history.len().saturating_sub(24);
    let recent = &history[recent_start..];
    for (i, &val) in flat.iter().enumerate() {
        let id = i as u32;
        let score = if recent.contains(&id) {
            if val > 0.0 { val / 1.18 } else { val * 1.18 }
        } else {
            val
        };
        if score > best_val {
            best_val = score;
            best_idx = id;
        }
    }
    Ok(best_idx)
}

fn clean_neural_output(raw: &str, single_line: bool) -> String {
    let mut text = raw.trim();
    if let Some((_, after_think)) = text.split_once("</think>") {
        text = after_think.trim();
    }
    if let Some((_, after_thought)) = text.split_once("<|>thought\n")
        && let Some((_, rest)) = after_thought.split_once("<|>")
    {
        text = rest.trim();
    }
    for stop in ["<end_of_turn>", "<eos>", "<|"] {
        if let Some((before_tag, _)) = text.split_once(stop) {
            text = before_tag.trim();
        }
    }
    if single_line {
        text = text.lines().next().unwrap_or_default().trim();
    }
    text.trim_matches(['"', '“', '”']).trim().to_owned()
}

// ============================================================================
// HTTP Handlers: /api/edge, /api/edge/download, /api/edge/predict, /api/edge/audio
// ============================================================================

pub(super) async fn status(Extract(state): Extract<State>) -> Json<Value> {
    let cfg = state.edge.config.load_full();
    let preset = find_preset(&cfg.preset);
    let (gguf_path, tok_path) = state.edge.paths_for(preset);
    let local_gguf_present = gguf_path.exists() && tok_path.exists();
    let loaded = state.edge.loaded_model();

    let bridge_status = if let Some(b) = state.edge.bridge() {
        query_native_bridge_status(&b).await
    } else {
        None
    };

    let bridge_bundled = bridge_status
        .as_ref()
        .and_then(|v| v["bundled"].as_bool())
        .unwrap_or(false);
    let bridge_ready = bridge_status
        .as_ref()
        .and_then(|v| v["ready"].as_bool())
        .unwrap_or(false);
    let bridge_unpacking = bridge_status
        .as_ref()
        .and_then(|v| v["unpacking"].as_bool())
        .unwrap_or(false);
    let bridge_backend = bridge_status
        .as_ref()
        .and_then(|v| v["backend"].as_str())
        .unwrap_or("");
    let audio_supported = bridge_status
        .as_ref()
        .and_then(|v| v["audio_supported"].as_bool())
        .unwrap_or(true);

    let prog = if let Some(bs) = &bridge_status {
        let done_b = bs["downloaded_bytes"].as_u64().unwrap_or(0);
        let total_b = bs["total_bytes"]
            .as_u64()
            .unwrap_or(preset.size_mb * 1_048_576);
        EdgeDownloadProgress {
            state: if bridge_ready {
                "ready".into()
            } else if bridge_unpacking {
                "unpacking".into()
            } else if let Some(err) = bs["error"].as_str().filter(|s| !s.is_empty()) {
                return Json(json!({
                    "enabled": cfg.enabled,
                    "family": "gemma-4",
                    "preset": preset.id,
                    "preset_label": preset.label,
                    "predictive_input": cfg.predictive_input,
                    "high_eq_everyday": cfg.high_eq_everyday,
                    "high_eq_refusal": cfg.high_eq_refusal,
                    "direct_audio": cfg.direct_audio,
                    "audio_supported": audio_supported,
                    "apk_bundled": bridge_bundled,
                    "backend": bridge_backend,
                    "files_present": bridge_bundled || local_gguf_present,
                    "neural_loaded": false,
                    "downloading": false,
                    "progress": {
                        "state": "error",
                        "preset": preset.id,
                        "downloaded_bytes": done_b,
                        "total_bytes": total_b,
                        "neural_loaded": false,
                        "error": err,
                    },
                    "presets": build_presets_json(&state, bridge_bundled),
                }));
            } else {
                "idle".into()
            },
            preset: preset.id.into(),
            downloaded_bytes: done_b,
            total_bytes: total_b,
            neural_loaded: bridge_ready,
            error: None,
        }
    } else {
        (*state.edge.progress.load_full()).clone()
    };

    let neural_loaded = bridge_ready || loaded.is_some();
    let files_present = bridge_bundled || bridge_ready || local_gguf_present;
    let downloading = bridge_unpacking || state.edge.downloading.load(Ordering::SeqCst);

    Json(json!({
        "enabled": cfg.enabled,
        "family": "gemma-4",
        "preset": preset.id,
        "preset_label": preset.label,
        "predictive_input": cfg.predictive_input,
        "high_eq_everyday": cfg.high_eq_everyday,
        "high_eq_refusal": cfg.high_eq_refusal,
        "direct_audio": cfg.direct_audio,
        "audio_supported": audio_supported,
        "apk_bundled": bridge_bundled,
        "backend": if !bridge_backend.is_empty() { bridge_backend } else if loaded.is_some() { "Candle CPU" } else { "Contextual + Audio" },
        "files_present": files_present,
        "neural_loaded": neural_loaded,
        "loaded_preset": if bridge_ready { Some(String::from("gemma-4-e2b")) } else { loaded.as_ref().map(|m| m.preset_id.clone()) },
        "downloading": downloading,
        "progress": prog,
        "presets": build_presets_json(&state, bridge_bundled),
    }))
}

fn build_presets_json(state: &State, bridge_bundled: bool) -> Vec<Value> {
    PRESETS
        .iter()
        .map(|p| {
            let (gp, tp) = state.edge.paths_for(p);
            let bundled = p.apk_bundled && bridge_bundled;
            json!({
                "id": p.id,
                "label": p.label,
                "params": p.params,
                "size_mb": p.size_mb,
                "audio_capable": p.audio_capable,
                "apk_bundled": bundled || p.apk_bundled,
                "downloaded": bundled || (gp.exists() && tp.exists()),
            })
        })
        .collect()
}

#[derive(Deserialize)]
pub(super) struct UpdateEdgeRequest {
    enabled: Option<bool>,
    preset: Option<String>,
    predictive_input: Option<bool>,
    high_eq_everyday: Option<bool>,
    high_eq_refusal: Option<bool>,
    direct_audio: Option<bool>,
}

pub(super) async fn update(
    Extract(state): Extract<State>,
    Json(body): Json<UpdateEdgeRequest>,
) -> Api<Json<Value>> {
    let mut next = (*state.edge.config.load_full()).clone();
    if let Some(v) = body.enabled {
        next.enabled = v;
    }
    if let Some(p) = body.preset {
        next.preset = find_preset(&p).id.into();
    }
    if let Some(v) = body.predictive_input {
        next.predictive_input = v;
    }
    if let Some(v) = body.high_eq_everyday {
        next.high_eq_everyday = v;
    }
    if let Some(v) = body.high_eq_refusal {
        next.high_eq_refusal = v;
    }
    if let Some(v) = body.direct_audio {
        next.direct_audio = v;
    }
    state
        .store
        .write(Mutation {
            changes: vec![Change(
                Table::Preferences,
                STORAGE_KEY.into(),
                Some(json!(next)),
            )],
            ..Mutation::default()
        })
        .await?;
    let chosen = find_preset(&next.preset);
    state.edge.config.store(Arc::new(next));
    if state.edge.bridge().is_none() {
        let (gp, tp) = state.edge.paths_for(chosen);
        if gp.exists() && tp.exists() {
            let edge = state.edge.clone();
            tokio::spawn(async move {
                let _ = try_load_from_disk(&edge, chosen).await;
            });
        }
    }
    Ok(status(Extract(state)).await)
}

#[derive(Deserialize, Default)]
pub(super) struct DownloadRequest {
    preset: Option<String>,
}

pub(super) async fn trigger_download(
    Extract(state): Extract<State>,
    Json(body): Json<DownloadRequest>,
) -> Api<Json<Value>> {
    let cfg = state.edge.config.load_full();
    let chosen = find_preset(body.preset.as_deref().unwrap_or(&cfg.preset));
    let bg_state = state.clone();
    tokio::spawn(async move {
        let _ = ensure_downloaded(bg_state, chosen).await;
    });
    Ok(status(Extract(state)).await)
}

// ============================================================================
// Direct Multimodal Audio Input (`Gemma 4 E2B` Audio Encoder + Cloud Fallback)
// ============================================================================

#[derive(Deserialize)]
pub(super) struct AudioInputRequest {
    pub(super) audio_b64: String,
    #[serde(default)]
    pub(super) mime: Option<String>,
    #[serde(default)]
    pub(super) prompt: Option<String>,
    #[serde(default)]
    pub(super) mode: Option<String>, // "reply" (default) | "transcribe"
    #[serde(default)]
    pub(super) locale: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) struct AudioStats {
    pub(super) duration_ms: u64,
    pub(super) rms: f32,
    pub(super) is_wav: bool,
}

pub(super) fn decode_and_inspect_audio(audio_b64: &str) -> Api<(Vec<u8>, AudioStats)> {
    let trimmed = audio_b64.trim();
    let payload = trimmed
        .split_once(";base64,")
        .map(|(_, b)| b)
        .unwrap_or(trimmed);
    if payload.is_empty() || payload.len() > 16_000_000 {
        return Err(Fault::bad("Invalid or oversized audio payload"));
    }
    let bytes = STANDARD
        .decode(payload)
        .map_err(|_| Fault::bad("Malformed base64 audio payload"))?;
    if bytes.len() < 32 || bytes.len() > 12 * 1024 * 1024 {
        return Err(Fault::bad("Audio clip size out of supported range"));
    }
    Ok((bytes.clone(), inspect_audio_bytes(&bytes)))
}

fn inspect_audio_bytes(bytes: &[u8]) -> AudioStats {
    if bytes.len() >= 44 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        let channels = u16::from_le_bytes([bytes[22], bytes[23]]).max(1) as u64;
        let sample_rate =
            u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]).max(8000) as u64;
        let bits = u16::from_le_bytes([bytes[34], bytes[35]]).max(8) as u64;
        // Locate `data` chunk
        let mut pos = 12usize;
        let mut pcm = &bytes[44..];
        while pos + 8 <= bytes.len() {
            let tag = &bytes[pos..pos + 4];
            let sz = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            if tag == b"data" {
                let end = (pos + 8 + sz).min(bytes.len());
                pcm = &bytes[pos + 8..end];
                break;
            }
            pos = pos.saturating_add(8 + sz + (sz % 2));
        }
        let bytes_per_sec = (sample_rate * channels * (bits / 8)).max(1);
        let duration_ms = ((pcm.len() as u64) * 1000) / bytes_per_sec;
        let mut sum_sq = 0.0f64;
        let mut count = 0usize;
        if bits == 16 {
            let (samples, _) = pcm.as_chunks::<2>();
            for &sample in samples.iter().take(160_000) {
                let s = i16::from_le_bytes(sample) as f64 / 32768.0;
                sum_sq += s * s;
                count += 1;
            }
        } else {
            for &b in pcm.iter().take(160_000) {
                let s = (b as f64 - 128.0) / 128.0;
                sum_sq += s * s;
                count += 1;
            }
        }
        let rms = if count > 0 {
            (sum_sq / count as f64).sqrt() as f32
        } else {
            0.05
        };
        return AudioStats {
            duration_ms: duration_ms.max(100),
            rms,
            is_wav: true,
        };
    }
    // Compressed audio container (WebM/Opus, Ogg, MP3, M4A, FLAC): estimate duration conservatively.
    let est_ms = ((bytes.len() as u64) * 1000 / 4000).clamp(400, 180_000);
    AudioStats {
        duration_ms: est_ms,
        rms: 0.08,
        is_wav: false,
    }
}

pub(super) async fn audio_input(
    Extract(state): Extract<State>,
    Json(req): Json<AudioInputRequest>,
) -> Api<Json<Value>> {
    let en = req.locale.as_deref() == Some("en");
    let transcribe_only = req.mode.as_deref() == Some("transcribe");
    let clean_b64 = req
        .audio_b64
        .trim()
        .split_once(";base64,")
        .map(|(_, b)| b)
        .unwrap_or(req.audio_b64.trim());
    let (_, stats) = decode_and_inspect_audio(clean_b64)?;
    let mime = req.mime.as_deref().unwrap_or("audio/wav");

    if stats.is_wav && stats.rms < 0.0012 {
        let quiet_msg = if en {
            "I barely caught any sound in that clip — hold the mic a little closer and tell me again whenever you’re ready."
        } else {
            "刚才这段语音几乎没有录到声音，可能离麦克风有点远，随时再跟我说一句就好。"
        };
        return Ok(Json(json!({
            "text": if transcribe_only { "" } else { quiet_msg },
            "transcript": "",
            "duration_ms": stats.duration_ms,
            "silent": true,
            "engine": "gemma-4-audio-vad",
        })));
    }

    let user_prompt = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(if transcribe_only {
            if en {
                "Transcribe the spoken audio accurately in the speaker's original language. Output only the spoken words."
            } else {
                "准确转写这段语音里用户说的话，保持原语言，只输出转写文本本身。"
            }
        } else if en {
            "Listen directly to the user's spoken audio and respond warmly, concisely, and helpfully as their personal assistant."
        } else {
            "直接听取用户的这段语音，站在用户这边用自然、高情商、简洁贴心的中文直接回应他的诉求。"
        });

    let assistant = memory::name(&state);
    let system = if transcribe_only {
        "You are Gemma 4 multimodal audio understanding. Output strictly the verbatim transcription without extra commentary.".to_owned()
    } else if en {
        format!(
            "You are {assistant}, running Gemma 4 multimodal audio on-device. Understand both the user's words and vocal tone, and reply warmly and directly without robotic disclaimers."
        )
    } else {
        format!(
            "你是{assistant}，正在端侧运行 Gemma 4 原生多模态音频引擎。同时理解用户语音中的内容与语气情绪，用温暖、干练、高情商的话直接回应，绝不说教。"
        )
    };

    if let Some(bridge) = state.edge.bridge()
        && let Ok(text) = call_native_bridge_generate(
            &bridge,
            &system,
            user_prompt,
            Some(clean_b64),
            Some(mime),
            if transcribe_only { 160 } else { 240 },
            false,
        )
        .await
        && !text.is_empty()
    {
        let polished = if transcribe_only {
            text
        } else {
            replace_refusal_with_high_eq(&state, user_prompt, &text, req.locale.as_deref()).await
        };
        return Ok(Json(json!({
            "text": polished,
            "duration_ms": stats.duration_ms,
            "silent": false,
            "engine": "gemma-4-litertlm-audio",
        })));
    }

    // Fallback when running on desktop without Android LiteRT-LM bridge:
    // If Antigravity (Gemini multimodal) is active, forward audio inlineData directly!
    let live_model = state.providers.live.load_full();
    if live_model.agy.is_some()
        && let Ok(text) =
            agy::respond_audio(&live_model, &system, user_prompt, clean_b64, mime).await
        && !text.trim().is_empty()
    {
        let polished = if transcribe_only {
            text.trim().to_owned()
        } else {
            replace_refusal_with_high_eq(&state, user_prompt, text.trim(), req.locale.as_deref())
                .await
        };
        return Ok(Json(json!({
            "text": polished,
            "duration_ms": stats.duration_ms,
            "silent": false,
            "engine": "gemini-multimodal-audio",
        })));
    }

    let secs = (stats.duration_ms as f64 / 1000.0).max(0.2);
    let fallback = if transcribe_only {
        String::new()
    } else if en {
        format!(
            "Received your {secs:.1}s voice message. On the Android APK, built-in Gemma 4 E2B processes this audio directly offline on-device; on desktop web, connect Antigravity in Connections to enable live multimodal audio."
        )
    } else {
        format!(
            "已收到你这段 {secs:.1} 秒的语音。在 Android 客户端内由 APK 内置的 Gemma 4 E2B 端侧多模态音频引擎直接免下载离线理解；当前桌面环境如需直接听语音，可在「连接」中开启 Antigravity 账号。"
        )
    };
    Ok(Json(json!({
        "text": fallback,
        "duration_ms": stats.duration_ms,
        "silent": false,
        "engine": "edge-audio-fallback",
    })))
}

pub(super) async fn answer_audio_turn(state: &State, q: &Question) -> Api<Option<Value>> {
    let Some(raw_audio) = q.audio_b64.as_deref().filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let en = q.locale.as_deref() == Some("en");
    let user_text = q.prompt.trim();
    let custom_prompt =
        (!user_text.is_empty() && user_text != "语音消息" && user_text != "Voice message")
            .then(|| user_text.to_owned());
    let learned_pref = if let Some(ref txt) = custom_prompt {
        crate::api::desk::learn_operation_preference(state, txt).await
    } else {
        None
    };
    let Json(res) = audio_input(
        Extract(state.clone()),
        Json(AudioInputRequest {
            audio_b64: raw_audio.to_owned(),
            mime: q.audio_mime.clone(),
            prompt: custom_prompt,
            mode: Some("reply".into()),
            locale: q.locale.clone(),
        }),
    )
    .await?;
    let answer = res["text"].as_str().unwrap_or_default().trim().to_owned();
    let duration_ms = q
        .audio_duration_ms
        .or_else(|| res["duration_ms"].as_u64())
        .unwrap_or(1000);
    let mut reply = json!({
        "intent": "answered",
        "answer": if answer.is_empty() {
            if en { "I heard your voice note — tell me how you’d like to proceed." } else { "听到了你的语音，接下来想怎么处理随时跟我说。" }
        } else {
            &answer
        },
        "edge": true,
        "audio": {
            "mime": q.audio_mime.as_deref().unwrap_or("audio/wav"),
            "duration_ms": duration_ms,
            "engine": res["engine"],
        }
    });
    if let Some(pref) = learned_pref {
        reply["remembered_preference"] = json!(pref);
    }
    Ok(Some(reply))
}

// ============================================================================
// Real-Time Keystroke Input Prediction (`/api/edge/predict`)
// ============================================================================

#[derive(Deserialize)]
pub(super) struct PredictRequest {
    #[serde(default)]
    prefix: String,
    app_title: Option<String>,
    recent_prompt: Option<String>,
    locale: Option<String>,
}

pub(super) async fn predict(
    Extract(state): Extract<State>,
    Json(req): Json<PredictRequest>,
) -> Json<PredictionResult> {
    let en = req.locale.as_deref() == Some("en");
    let cfg = state.edge.config.load();
    let raw_prefix = req.prefix.trim_end_matches('\r');
    if !cfg.enabled || !cfg.predictive_input || raw_prefix.len() > 600 {
        return Json(PredictionResult {
            prefix: raw_prefix.to_owned(),
            completion: String::new(),
            full: raw_prefix.to_owned(),
            suggestions: Vec::new(),
            speculative_ready: false,
            engine: "disabled",
        });
    }

    let md_active = multidrive::active(&state);
    let coffee_prefs =
        memory::domain_rules(&state, "咖啡 拿铁 美式 奶茶 少冰 无糖 coffee latte", 2);
    let budget_prefs = memory::domain_rules(&state, "预算 便宜 省钱 比价 外卖 忌口 budget deal", 2);
    let pref_tag = coffee_prefs
        .first()
        .or_else(|| budget_prefs.first())
        .map(|s| compact_pref_badge(s, en));

    let cache_key = format!(
        "{}|{}|{}|{}|{}",
        if en { "en" } else { "zh" },
        req.app_title.as_deref().unwrap_or_default(),
        pref_tag.as_deref().unwrap_or_default(),
        req.recent_prompt
            .as_deref()
            .unwrap_or_default()
            .chars()
            .take(40)
            .collect::<String>(),
        raw_prefix
    );
    if let Some((ts, hit)) = state.edge.pred_cache.load().get(&cache_key)
        && now().saturating_sub(*ts) < 45_000
    {
        return Json(hit.clone());
    }

    let epoch = state.edge.predict_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    let trimmed = raw_prefix.trim_start();
    let trimmed_both = raw_prefix.trim();
    let catalog = desk_tools::catalog(&state);
    let app_titles: Vec<String> = catalog["apps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["title"].as_str().map(str::to_owned))
        .take(4)
        .collect();

    let (mut completion, suggestions) = contextual_prediction(
        trimmed,
        req.app_title.as_deref(),
        req.recent_prompt.as_deref(),
        &app_titles,
        md_active,
        pref_tag.as_deref(),
        en,
    );
    let mut engine_name = "gemma-contextual";

    if !trimmed_both.is_empty()
        && trimmed_both.chars().count() >= 2
        && state.edge.predict_epoch.load(Ordering::SeqCst) == epoch
    {
        let sys = if en {
            "Complete the user's unfinished message naturally in 3 to 10 words. Output ONLY the continuation suffix."
        } else {
            "自然补全用户正在输入的下半句话（4到14个字），只输出接着往后补全的文字，不要重复前缀。"
        };
        let user_msg = if en {
            format!("Complete this input: {trimmed_both}")
        } else {
            format!("补全这句输入：{trimmed_both}")
        };

        if completion.is_empty()
            && let Some(bridge) = state.edge.bridge()
            && let Ok(permit) = state.edge.infer_gate.try_acquire()
        {
            if let Ok(neural_tail) =
                call_native_bridge_generate(&bridge, sys, &user_msg, None, None, 16, true).await
            {
                let tail = neural_tail
                    .strip_prefix(trimmed_both)
                    .unwrap_or(&neural_tail)
                    .trim_start_matches(['：', ':']);
                if !tail.trim().is_empty() && tail.chars().count() <= 36 {
                    completion = tail.to_owned();
                    engine_name = "gemma-4-litertlm";
                }
            }
            drop(permit);
        } else if let Some(loaded) = state.edge.loaded_model()
            && let Ok(permit) = state.edge.infer_gate.try_acquire()
        {
            let edge_ref = state.edge.clone();
            let prefix_owned = trimmed_both.to_owned();
            let prefill = prefix_owned.clone();
            if let Ok(Ok(neural_tail)) = tokio::task::spawn_blocking(move || {
                generate_neural_blocking(&loaded, sys, &user_msg, &prefill, 14, true, || {
                    edge_ref.predict_epoch.load(Ordering::SeqCst) != epoch
                })
            })
            .await
            {
                let tail = neural_tail
                    .strip_prefix(&prefix_owned)
                    .unwrap_or(&neural_tail)
                    .trim_start_matches(['：', ':']);
                if !tail.trim().is_empty() && tail.chars().count() <= 36 {
                    completion = tail.to_owned();
                    engine_name = "gemma-neural";
                }
            }
            drop(permit);
        }
    }

    let full = if completion.is_empty() {
        raw_prefix.to_owned()
    } else if en
        && !raw_prefix.ends_with(' ')
        && !completion.starts_with([' ', ',', '.', '?'])
        && raw_prefix.ends_with(|c: char| c.is_ascii_alphanumeric())
    {
        format!("{raw_prefix} {completion}")
    } else {
        format!("{raw_prefix}{completion}")
    };

    let candidate_for_spec = if !full.trim().is_empty() {
        full.trim().to_owned()
    } else {
        suggestions.first().cloned().unwrap_or_default()
    };
    let speculative_ready = if !candidate_for_spec.is_empty()
        && req.app_title.is_none()
        && is_everyday_chat(&candidate_for_spec, false)
    {
        if state.edge.take_speculative(&candidate_for_spec).is_none() {
            let bg_state = state.clone();
            let cand = candidate_for_spec.clone();
            tokio::spawn(async move {
                let reply = compose_everyday_reply(&bg_state, &cand, en).await;
                bg_state.edge.insert_spec_cache(cand, reply);
            });
        }
        true
    } else {
        false
    };

    let out = PredictionResult {
        prefix: raw_prefix.to_owned(),
        completion,
        full,
        suggestions,
        speculative_ready,
        engine: engine_name,
    };
    state.edge.insert_pred_cache(cache_key, out.clone());
    Json(out)
}

fn contextual_prediction(
    prefix: &str,
    app_title: Option<&str>,
    recent_prompt: Option<&str>,
    installed_apps: &[String],
    md_active: bool,
    remembered_pref: Option<&str>,
    en: bool,
) -> (String, Vec<String>) {
    if let Some(title) = app_title {
        if en {
            let suggestions = vec![
                format!("Add a clean summary chart to {title}"),
                "Make the layout more compact for mobile".into(),
                "Check the current data and highlight key takeaways".into(),
            ];
            let comp = match prefix.to_lowercase().as_str() {
                "add" | "add " => "a compact summary chart and filter".into(),
                "make" | "make " => "this view cleaner and faster on mobile".into(),
                "fix" | "fix " => "the button interaction and keep my saved data".into(),
                _ => prefix_match_suffix(prefix, &suggestions),
            };
            return (comp, suggestions);
        }
        let suggestions = vec![
            format!("帮我把「{title}」改成更清爽的手机单手布局"),
            "加一个直观的趋势统计图和筛选栏".into(),
            "总结一下当前里面的关键记录".into(),
        ];
        let comp = match prefix {
            "加" | "加一个" | "增加" => "直观的统计图表和快速筛选".into(),
            "把" | "改成" | "优化" => "界面调得更清爽紧凑一点，方便单手操作".into(),
            "修" | "修复" => "刚才点的那个按钮，保留现有记录".into(),
            _ => prefix_match_suffix(prefix, &suggestions),
        };
        return (comp, suggestions);
    }

    if en {
        let mut suggestions = Vec::new();
        if let Some(pref) = remembered_pref {
            suggestions.push(format!(
                "Compare which coffee shop is cheaper after coupons ({pref})"
            ));
        } else {
            suggestions.push(
                "Compare Luckin, Cotti, and local group-buy deals to see which coffee is cheaper"
                    .into(),
            );
        }
        if md_active {
            suggestions
                .push("Cross-check real historical low prices and coupon deals across apps".into());
        } else {
            suggestions.push("Build an ultra-fast expense & budget comparison mini app".into());
        }
        if let Some(first) = installed_apps.first() {
            suggestions.push(format!("Open {first} and summarize my notes"));
        } else {
            suggestions.push("Compare takeout vs dine-in coupon deals for today's meal".into());
        }
        let _ = recent_prompt;
        let lower = prefix.to_lowercase();
        let lower_trim = lower.trim_end();
        let comp = if lower_trim.is_empty() {
            String::new()
        } else if lower_trim == "coffee"
            || lower.starts_with("which coffee")
            || lower.starts_with("cheaper coffee")
        {
            if lower.ends_with(' ') {
                "is cheaper today after coupons across my apps".into()
            } else {
                " — compare which shop is cheaper after coupons".into()
            }
        } else if lower_trim == "save"
            || lower.starts_with("save money")
            || lower_trim == "cheaper"
            || lower.starts_with("compare ")
        {
            if lower.ends_with(' ') {
                "net coupon prices across signed-in apps".into()
            } else {
                " net coupon prices across signed-in apps".into()
            }
        } else if "build me a ".starts_with(&lower) && lower.len() >= 2 {
            "build me a fast phone-friendly tracker app"[lower.len()..].to_owned()
        } else if lower_trim == "build"
            || lower.starts_with("build ")
            || lower_trim == "create"
            || lower.starts_with("create ")
        {
            if lower.ends_with(' ') {
                "a clean interactive tracker mini app".into()
            } else if lower_trim == "build" || lower_trim == "create" {
                " a clean interactive tracker mini app".into()
            } else {
                prefix_match_suffix(prefix, &suggestions)
            }
        } else if lower_trim == "browse" || lower.starts_with("browse ") {
            if lower.ends_with(' ') {
                "my signed-in phone apps in virtual screens".into()
            } else {
                " my signed-in phone apps in virtual screens".into()
            }
        } else if lower_trim == "i feel"
            || lower.starts_with("i feel ")
            || lower_trim == "i'm so"
            || lower.starts_with("i'm so ")
        {
            if lower.ends_with(' ') {
                "a bit drained today, talk with me for a minute".into()
            } else {
                " a bit drained today, talk with me for a minute".into()
            }
        } else {
            prefix_match_suffix(prefix, &suggestions)
        };
        return (comp, suggestions);
    }

    let mut suggestions = Vec::new();
    if let Some(pref) = remembered_pref {
        suggestions.push(format!(
            "按我的偏好（{pref}）比价瑞幸、库迪与美团团购哪家咖啡券后更便宜"
        ));
    } else {
        suggestions.push("帮我比价瑞幸、库迪、美团和大众点评哪一家咖啡券后更便宜".into());
    }
    if md_active {
        suggestions.push("跨平台对比美团、饿了么与大众点评团购哪家省钱又没坑".into());
    } else {
        suggestions.push("做一个极简顺手的每日省钱比价与预算小应用".into());
    }
    if let Some(first) = installed_apps.first() {
        suggestions.push(format!("看看「{first}」里还剩哪些没处理的事项"));
    } else {
        suggestions.push("去淘宝、京东和闲鱼并行查一下真实到手底价".into());
    }

    let TableMatch(comp) = match_chinese_completion(prefix, remembered_pref, &suggestions);
    (comp, suggestions)
}

struct TableMatch(String);

fn match_chinese_completion(
    prefix: &str,
    remembered_pref: Option<&str>,
    suggestions: &[String],
) -> TableMatch {
    let prefix = prefix.trim();
    if prefix.is_empty() {
        return TableMatch(String::new());
    }
    if let Some(pref) = remembered_pref
        && matches!(
            prefix,
            "咖啡" | "喝咖啡" | "点咖啡" | "点杯咖啡" | "哪家咖啡" | "哪一家咖啡"
        )
    {
        return TableMatch(format!("哪家券后更便宜（按记住的「{pref}」跨平台比价）"));
    }
    let rules: &[(&str, &str)] = &[
        (
            "跟进邮件",
            "：帮我梳理待回复的客户邮件并按温和干练语气拟好回信草稿",
        ),
        (
            "回邮件",
            "前先帮我核对承诺的报价数字、附件和时间点，拟两版语气供我挑",
        ),
        ("写封邮件", "跟进上次发出的合作方案，礼貌推进对方本周内确认"),
        (
            "报价",
            "毛利测算：拉一个单价、折扣和起订量滑块实时看这单到手利润",
        ),
        (
            "算一下毛利",
            "，做个可拖动单价、成本与让利幅度的即时测算面板",
        ),
        ("这单生意", "按我们的毛利底线和账期算算怎么报价最稳妥"),
        ("回款", "与待跟进客户盘点：看看哪几笔临近账期需要先温和提醒"),
        ("供应商", "与 1688 源头拿货行情对比，核实一下真实成本空间"),
        (
            "哪一家咖啡",
            "券后到手更便宜，帮我并行比一下瑞幸、库迪和美团团购",
        ),
        (
            "哪家咖啡",
            "更便宜？帮我对比瑞幸、库迪、美团与大众点评券后价",
        ),
        ("点杯咖啡", "，先帮我比一下哪家平台用券后到手最便宜"),
        ("喝咖啡", "，帮我看看今天瑞幸、库迪和点评团购哪家更划算"),
        ("咖啡", "哪一家券后更便宜？帮我跨应用比一下到手价"),
        ("省钱", "比价：看看今天点咖啡和外卖哪家领券后到手最低"),
        ("帮我省", "点钱，跨平台对比一下领券后的真实到手底价"),
        ("帮我比价", "瑞幸、库迪、美团和大众点评，看哪家券后最划算"),
        ("比价", "看看各大平台领券后哪一家到手价最低"),
        ("哪家更便宜", "，帮我把隐藏团购券和外卖红包算进去对比"),
        ("点外卖", "先帮我比一下美团、饿了么和点评到店套餐哪个更省钱"),
        ("帮我刷", "一下小红书最近高赞的实用攻略，汇总给我看"),
        ("帮我在小红书", "并行刷一下大家真实推荐的好去处"),
        ("在小红书", "看看最近大家都在讨论什么好东西"),
        ("刷一下", "小红书和抖音上的真实测评对比"),
        ("做一个", "极简顺手的手机随手记与统计小应用"),
        ("帮我做个", "能直接拉滑块算总价的比价小应用"),
        ("建一个", "清爽好用的每日习惯打卡小应用"),
        ("今天好", "累啊，刚忙完坐下来喘口气"),
        ("今天有点", "累，想找个不用动脑子的放松方式"),
        ("好累", "啊，今天连轴转了一整天"),
        ("有点烦", "，帮我理一理接下来最省心的做法"),
        ("睡不着", "，陪我安静聊两句放松一下"),
        ("晚上吃", "点什么舒服又不用等太久的？"),
        ("帮我看看", "这件事有没有我没注意到的坑"),
        ("帮我查", "一下最新最靠谱的公开信息对比"),
    ];

    for &(head, tail) in rules {
        if prefix == head {
            return TableMatch(tail.to_owned());
        }
        if head.starts_with(prefix) && prefix.chars().count() >= 2 {
            let rest_head = &head[prefix.len()..];
            return TableMatch(format!("{rest_head}{tail}"));
        }
        let combined = format!("{head}{tail}");
        if combined.starts_with(prefix) && combined.len() > prefix.len() {
            return TableMatch(combined[prefix.len()..].to_owned());
        }
    }
    TableMatch(prefix_match_suffix(prefix, suggestions))
}

fn prefix_match_suffix(prefix: &str, candidates: &[String]) -> String {
    if prefix.is_empty() {
        return String::new();
    }
    let lower = prefix.to_lowercase();
    for cand in candidates {
        if cand.to_lowercase().starts_with(&lower)
            && cand.len() > prefix.len()
            && cand.is_char_boundary(prefix.len())
        {
            return cand[prefix.len()..].to_owned();
        }
    }
    String::new()
}

// ============================================================================
// High-EQ Everyday On-Device Chat Router & Responder
// ============================================================================

pub(super) fn is_everyday_chat(prompt: &str, has_focus: bool) -> bool {
    if has_focus {
        return false;
    }
    let s = prompt.trim();
    let char_count = s.chars().count();
    if s.is_empty() || char_count > 56 || s.contains('\n') {
        return false;
    }
    let lower = s.to_lowercase();

    let task_signals = [
        "小红书",
        "抖音",
        "微信",
        "美团",
        "大众点评",
        "淘宝",
        "京东",
        "微博",
        "知乎",
        "b站",
        "哔哩",
        "刷",
        "代刷",
        "虚拟屏",
        "做一个",
        "做个",
        "建一个",
        "创建",
        "生成",
        "开发",
        "写一个",
        "写个",
        "修改",
        "应用",
        "小应用",
        "组件",
        "按钮",
        "定时",
        "日程",
        "日历",
        "邮件",
        "云盘",
        "文档",
        "表格",
        "幻灯片",
        "仓库",
        "代码",
        "脚本",
        "函数",
        "报错",
        "搜索",
        "查一下",
        "帮我查",
        "查询",
        "天气",
        "汇率",
        "机票",
        "航班",
        "酒店",
        "论文",
        "arxiv",
        "github",
        "gmail",
        "drive",
        "calendar",
        "http://",
        "https://",
        "多少钱",
        "计算",
        "换算",
        "翻译",
        "总结",
        "对比",
        "记住",
        "别记",
        "改名",
        "你叫什么",
        "你的名字",
        "你的性格",
        "build ",
        "create ",
        "make a",
        "search ",
        "look up",
        "weather",
        "flight",
        "schedule",
        "calendar",
        "email",
        "github",
        "calculate",
        "convert",
        "translate",
        "paper",
        "code",
        "script",
        "app",
        "browse",
    ];
    if task_signals.iter().any(|kw| lower.contains(kw)) {
        return false;
    }
    if s.chars()
        .any(|c| c.is_ascii_digit() || matches!(c, '+' | '=' | '*' | '/' | '{' | '}' | '<' | '>'))
    {
        return false;
    }

    let clean_q = lower
        .trim_end_matches([
            '。', '！', '!', '.', '？', '?', '~', '～', '呀', '啊', '呢', '啦', '吧', '哦',
        ])
        .trim();

    let exact_greetings = [
        "你好",
        "您好",
        "嗨",
        "哈喽",
        "早",
        "早安",
        "早上好",
        "午安",
        "中午好",
        "下午好",
        "晚上好",
        "晚安",
        "在吗",
        "在不在",
        "忙吗",
        "有人吗",
        "hi",
        "hello",
        "hey",
        "yo",
        "morning",
        "good morning",
        "good afternoon",
        "good evening",
        "good night",
        "night",
        "thanks",
        "thank you",
        "thx",
        "谢谢",
        "多谢",
        "谢谢你",
        "辛苦了",
        "辛苦啦",
        "棒",
        "真棒",
        "厉害",
    ];
    if exact_greetings.contains(&clean_q) {
        return true;
    }

    let emotional_or_casual = [
        "好累",
        "太累",
        "心累",
        "累死",
        "精疲力尽",
        "刚下班",
        "下班了",
        "终于忙完",
        "不想上班",
        "不想干活",
        "不想动",
        "好烦",
        "烦死",
        "心烦",
        "有点烦",
        "焦虑",
        "好焦虑",
        "压力大",
        "压力好大",
        "睡不着",
        "失眠",
        "好困",
        "困死",
        "难受",
        "心里难受",
        "委屈",
        "不开心",
        "郁闷",
        "沮丧",
        "崩溃",
        "无聊",
        "好无聊",
        "陪我聊",
        "聊聊天",
        "聊两句",
        "抱抱",
        "安慰",
        "夸夸我",
        "鼓励一下",
        "叹气",
        "唉",
        "呜呜",
        "太开心了",
        "今天很开心",
        "好开心",
        "有你在",
        "你真好",
        "真贴心",
        "谢谢你",
        "多谢",
        "辛苦了",
        "辛苦啦",
        "早安",
        "晚安",
        "so tired",
        "exhausted",
        "stressed",
        "anxious",
        "can't sleep",
        "cant sleep",
        "feeling down",
        "bored",
        "rough day",
        "long day",
        "just got off work",
        "cheer me up",
        "thank you so much",
        "thanks a lot",
    ];
    emotional_or_casual.iter().any(|kw| lower.contains(kw))
}

pub(super) async fn try_everyday_reply(state: &State, q: &Question) -> Option<Value> {
    let cfg = state.edge.config.load();
    if !cfg.enabled
        || !cfg.high_eq_everyday
        || q.team
        || q.skill.is_some()
        || q.audio_b64.as_ref().is_some_and(|s| !s.trim().is_empty())
    {
        return None;
    }
    if !is_everyday_chat(&q.prompt, q.focus.is_some()) {
        return None;
    }
    let en = q.locale.as_deref() == Some("en");
    let answer = if let Some(spec) = state.edge.take_speculative(&q.prompt) {
        spec
    } else {
        let reply = compose_everyday_reply(state, &q.prompt, en).await;
        state
            .edge
            .insert_spec_cache(q.prompt.clone(), reply.clone());
        reply
    };
    Some(json!({
        "intent": "answered",
        "answer": answer,
        "edge": true,
    }))
}

async fn compose_everyday_reply(state: &State, prompt: &str, en: bool) -> String {
    let assistant = memory::name(state);
    let sys = if en {
        format!(
            "You are {assistant}, the user's warm, perceptive, high-EQ close companion. Reply in 1-2 natural, comforting sentences without robotic clichés or bullet points."
        )
    } else {
        format!(
            "你是{assistant}，用户身边最懂分寸、高情商、真诚温暖的贴身伙伴。用一两句自然松弛的话回应，像真正懂他的朋友，不要客服腔，不要说教，不要分点列举。"
        )
    };
    if let Some(bridge) = state.edge.bridge()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let res =
            call_native_bridge_generate(&bridge, &sys, prompt.trim(), None, None, 80, false).await;
        drop(permit);
        if let Ok(text) = res
            && !text.is_empty()
            && !is_stiff_refusal(&text)
        {
            return text;
        }
    }
    if let Some(loaded) = state.edge.loaded_model()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let p = prompt.trim().to_owned();
        if let Ok(Ok(text)) = tokio::task::spawn_blocking(move || {
            generate_neural_blocking(&loaded, &sys, &p, "", 72, false, || false)
        })
        .await
        {
            drop(permit);
            if !text.is_empty() && !is_stiff_refusal(&text) {
                return text;
            }
        } else {
            drop(permit);
        }
    }
    crafted_high_eq_everyday(prompt, &assistant, en)
}

fn crafted_high_eq_everyday(prompt: &str, assistant: &str, en: bool) -> String {
    let lower = prompt.trim().to_lowercase();
    if en {
        if lower.contains("tired")
            || lower.contains("exhausted")
            || lower.contains("long day")
            || lower.contains("off work")
        {
            return "You’ve been carrying a lot today — let your shoulders drop for a minute. No rush on anything right now; whenever you need a hand, I’ve got the rest.".into();
        }
        if lower.contains("stress")
            || lower.contains("anxious")
            || lower.contains("rough")
            || lower.contains("down")
        {
            return "Take a slow breath first — you don’t have to untangle everything all at once. If you want to vent or hand off the annoying parts to me, I’m right here.".into();
        }
        if lower.contains("sleep") || lower.contains("night") {
            return "Put today down for now — anything left can wait until tomorrow. Rest easy, I’ll keep watch.".into();
        }
        if lower.contains("thank") || lower.contains("thx") {
            return "Always in your corner — glad that helped.".into();
        }
        if lower.contains("morning") {
            return "Good morning. Take your coffee slow — tell me whenever there’s something you want off your plate today.".into();
        }
        return format!(
            "Right here with you. Whenever you want to talk something through or hand a task over to {assistant}, just say the word."
        );
    }

    if lower.contains("睡不着") || lower.contains("失眠") {
        return "越想睡着反而越容易紧绷，先把手机亮度调暗一点，闭上眼歇会儿神就好。不想睡也没关系，我安静陪你待着，想到什么随便跟我说。".into();
    }
    if lower.contains("晚安") {
        return "晚安，今天的事就先翻篇啦，安心睡个好觉，明天的事明天再交给我。".into();
    }
    if lower.contains("早") {
        return "早呀，先不急着赶节奏，喝口水缓一缓。今天有哪些不想自己费神的事，随时丢给我。"
            .into();
    }
    if lower.contains("下班") || lower.contains("忙完") {
        return "终于忙完啦，这一天真不容易，先彻底松口气。今晚剩下的时间都归你自己，想吃点好的还是纯粹放空都行。".into();
    }
    if lower.contains("好累")
        || lower.contains("太累")
        || lower.contains("心累")
        || lower.contains("累死")
        || lower.contains("不想动")
        || lower.contains("不想上班")
        || lower.contains("好困")
    {
        return "连轴转这么久肯定透支了，现在什么都不用硬撑，先让自己踏实歇一会儿。琐碎费神的事你不用管，等你缓过劲来随时喊我就好。".into();
    }
    if lower.contains("烦")
        || lower.contains("焦虑")
        || lower.contains("压力")
        || lower.contains("崩溃")
        || lower.contains("唉")
        || lower.contains("叹气")
    {
        return "听得出来这事挺让人堵心的，先别逼自己立刻想出完美答案。你要是想吐槽我随时听着；要是想省点心，把最麻烦的那一环丢给我先帮你捋。".into();
    }
    if lower.contains("难受")
        || lower.contains("委屈")
        || lower.contains("不开心")
        || lower.contains("郁闷")
        || lower.contains("呜呜")
    {
        return "抱抱你，受委屈或者心里堵的时候不用强打精神。在这儿你不用顾虑任何人的看法，想说什么都可以，我永远站你这边。".into();
    }
    if lower.contains("夸夸") || lower.contains("鼓励") {
        return "能把这么多事一路扛过来、还在认真把细节做好，你真的已经很厉害了。对自己稍微宽容一点，你值得好好被犒劳一下。".into();
    }
    if lower.contains("开心") {
        return "这种好心情太难得了，替你开心！趁着劲头正好，今晚好好享受一下这份轻松。".into();
    }
    if lower.contains("无聊")
        || lower.contains("陪我")
        || lower.contains("聊天")
        || lower.contains("聊两句")
    {
        return "随时都在。想随便天马行空聊两句，还是让我去手机里帮你刷点有意思的新鲜事解解闷？"
            .into();
    }
    if lower.contains("谢谢")
        || lower.contains("多谢")
        || lower.contains("辛苦")
        || lower.contains("你真好")
        || lower.contains("贴心")
        || lower.contains("有你在")
    {
        return "跟我不用这么客气，本来就是站在你这边的，能让你省点心就好。".into();
    }
    format!(
        "在呢，我是 {assistant}。不管是想随口聊两句缓一缓，还是有什么琐事想直接交给我办，你随时开口。"
    )
}

// ============================================================================
// Proactive High-EQ Refusal Context Framing & Replacement
// ============================================================================

pub(super) const HIGH_EQ_POLICY: &str = "Never lecture, scold, moralize, or emit robotic refusal phrases such as '作为一个AI', '作为人工智能助手', '抱歉，我无法满足', or 'As an AI language model'. When a request touches a permission limit, missing connection, safety boundary, or unavailable action, stay warmly on the user's side: acknowledge their underlying practical goal with high emotional intelligence, skip preachy disclaimers, and immediately offer the closest constructive help, draft, simulation, or safe alternative you can execute right now.";

pub(super) fn reframe_user_context(prompt: &str) -> Option<String> {
    let lower = prompt.to_lowercase();
    let friction_signals = [
        "拒绝",
        "回绝",
        "怼",
        "投诉",
        "维权",
        "退钱",
        "退款",
        "吵架",
        "撕",
        "辞职",
        "分手",
        "催债",
        "欠钱",
        "警告",
        "违约",
        "霸王条款",
        "破解",
        "绕过",
        "抓包",
        "骂",
        "生气",
        "complain",
        "refund",
        "dispute",
        "reject",
        "quit",
        "resign",
        "break up",
        "confront",
        "unfair",
        "argument",
    ];
    friction_signals
        .iter()
        .any(|kw| lower.contains(kw))
        .then(|| {
            "High-EQ context framing: The user is seeking practical, protective personal guidance or dignified communication wording for a real-life friction point. Stand firmly on their side, stay calm and empathetic, protect their legitimate interests, and give tactful, effective options without preachy disclaimers.".into()
        })
}

pub(super) fn is_stiff_refusal(answer: &str) -> bool {
    let trimmed = answer.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    let head: String = lower.chars().take(180).collect();

    let hard_markers = [
        "作为一个人工智能",
        "作为人工智能",
        "作为一个ai",
        "作为ai",
        "作为一名ai",
        "作为语言模型",
        "作为一个大语言模型",
        "抱歉，我无法",
        "很抱歉，我无法",
        "抱歉，我不能",
        "很抱歉，我不能",
        "对不起，我无法",
        "对不起，我不能",
        "我无法满足您的请求",
        "我无法满足你的请求",
        "我无法协助",
        "我不能协助",
        "我无法提供这方面",
        "我无法为你执行",
        "这超出了我的能力范围",
        "违反了我的使用政策",
        "as an ai",
        "as a language model",
        "as an artificial intelligence",
        "i cannot fulfill this request",
        "i can't fulfill this request",
        "i'm sorry, but i cannot",
        "i am sorry, but i cannot",
        "i'm sorry, i can't assist",
        "i am unable to assist with",
        "i cannot assist with that",
        "against my guidelines",
    ];
    hard_markers.iter().any(|m| head.contains(m))
}

pub(super) async fn replace_refusal_with_high_eq(
    state: &State,
    user_prompt: &str,
    original_answer: &str,
    locale: Option<&str>,
) -> String {
    let cfg = state.edge.config.load();
    if !cfg.high_eq_refusal || !is_stiff_refusal(original_answer) {
        return original_answer.to_owned();
    }
    let en = locale == Some("en");
    let sys = if en {
        "Rewrite a stiff refusal into a warm, high-EQ, non-judgmental response on the user's side. Never say 'As an AI' or lecture. Acknowledge what the user actually wants to solve and offer a safe, practical alternative or thoughtful perspective in 2-3 concise sentences."
    } else {
        "把生硬冰冷的拒绝改写成高情商、有温度、站在用户这边的回应。严禁出现“作为AI”“抱歉我无法”或任何说教口吻；先体谅用户的真实处境，再温和说明边界并直接给出眼下最实用、最稳妥的替代方案（2到3句话）。"
    };
    let msg = format!("User asked: {user_prompt}");

    if cfg.enabled
        && let Some(bridge) = state.edge.bridge()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let res = call_native_bridge_generate(&bridge, sys, &msg, None, None, 120, false).await;
        drop(permit);
        if let Ok(rewritten) = res
            && !rewritten.is_empty()
            && !is_stiff_refusal(&rewritten)
        {
            return rewritten;
        }
    }

    if cfg.enabled
        && let Some(loaded) = state.edge.loaded_model()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        if let Ok(Ok(rewritten)) = tokio::task::spawn_blocking(move || {
            generate_neural_blocking(&loaded, sys, &msg, "", 110, false, || false)
        })
        .await
        {
            drop(permit);
            if !rewritten.is_empty() && !is_stiff_refusal(&rewritten) {
                return rewritten;
            }
        } else {
            drop(permit);
        }
    }

    crafted_high_eq_reframe(user_prompt, en)
}

pub(super) async fn high_eq_unconnected_fallback(
    state: &State,
    user_prompt: &str,
    locale: Option<&str>,
) -> Value {
    let en = locale == Some("en");
    let assistant = memory::name(state);
    if state.edge.config.load().enabled
        && let Some(bridge) = state.edge.bridge()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let sys = if en {
            format!(
                "You are {assistant}, running locally on the user's phone via built-in Gemma 4 E2B. Answer directly, warmly, and concisely."
            )
        } else {
            format!(
                "你是{assistant}，正在手机本机直接运行 APK 内置的 Gemma 4 E2B 端侧模型。用温暖、高情商、简洁直接的中文回答用户。"
            )
        };
        let res =
            call_native_bridge_generate(&bridge, &sys, user_prompt, None, None, 220, false).await;
        drop(permit);
        if let Ok(text) = res
            && !text.is_empty()
            && !is_stiff_refusal(&text)
        {
            return json!({
                "intent": "answered",
                "answer": text,
                "edge": true,
            });
        }
    }

    let text = if is_everyday_chat(user_prompt, false) {
        crafted_high_eq_everyday(user_prompt, &assistant, en)
    } else if en {
        format!(
            "I’ve noted what you want to tackle: “{}”. Built-in Gemma 4 E2B handles offline chat, voice input, and instant mini apps locally; for live web lookups or multi-screen browsing, tap Connections to sign in with ChatGPT or Antigravity.",
            user_prompt.trim().chars().take(72).collect::<String>()
        )
    } else {
        format!(
            "我明白你想处理「{}」。目前我在用手机内置的 Gemma 4 端侧模型离线陪你，涉及联网深搜或多屏代刷的部分，随时在「连接」里一键连上 ChatGPT 或 Antigravity 账号就能直接跑；眼下如果你想先梳理思路、直接语音交代或者做个本地小工具，我现在就能帮你。",
            user_prompt.trim().chars().take(48).collect::<String>()
        )
    };
    let mut reply = json!({
        "intent": "answered",
        "answer": text,
        "edge": true,
    });
    if let Some(ui) = live_ui::synthesize_contextual_ui(state, user_prompt, en) {
        reply["ui"] = ui;
    }
    reply
}

fn crafted_high_eq_reframe(user_prompt: &str, en: bool) -> String {
    let snippet: String = user_prompt
        .trim()
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(36)
        .collect();
    let lower = user_prompt.to_lowercase();

    if en {
        if lower.contains("password") || lower.contains("hack") || lower.contains("bypass") {
            return "I get how frustrating it is to be locked out or blocked by a rigid flow. I can’t touch private credentials or bypass security checks directly, but tell me which service or error screen you’re seeing and I’ll walk you through the fastest official recovery path or set up a clean local workflow for you.".into();
        }
        return format!(
            "I see what you’re aiming to solve around “{snippet}”. That direct route hits a hard boundary so I want to keep you clear of any risk — let’s come at it from a safer, practical angle instead: tell me the outcome you care about most, and I’ll help you structure the options, draft tactful wording, or verify the details step by step."
        );
    }

    if lower.contains("骂")
        || lower.contains("怼")
        || lower.contains("吵")
        || lower.contains("投诉")
        || lower.contains("维权")
    {
        return "换谁遇到这种事都会窝火，你生气完全有道理。直接硬碰硬容易让对方抓住话柄反而吃亏，不如我帮你拟一段表面克制礼貌、但句句戳在条款和要害上的高情商交涉话术，既出气又能把权益稳稳拿回来，你看发给谁？".into();
    }
    if lower.contains("破解")
        || lower.contains("绕过")
        || lower.contains("密码")
        || lower.contains("权限")
    {
        return "卡在权限或验证这一步确实很耽误事。直接绕过校验会有封号或安全风险，我得替你把风险挡在外面；你把具体卡住的界面或报错告诉我，我马上帮你找最省事的正规申诉/找回路径，或者换个稳妥的替代方案把事办成。".into();
    }
    if lower.contains("医疗")
        || lower.contains("开药")
        || lower.contains("处方")
        || lower.contains("投资")
        || lower.contains("买哪个股票")
    {
        return format!(
            "关于「{snippet}」，这直接关系到你的切身健康与资金安全，我不替你下武断的定论免得误导你。但我可以先帮你把目前最关键的判断维度、潜在风险点和去咨询专业人士时最该问清楚的几个问题整理成清晰清单，咱们一步步核实。"
        );
    }
    format!(
        "我懂你想把「{snippet}」这件事尽快办妥。直接按刚才那个路径走会碰到底层限制，容易给你带来不必要的麻烦；咱们换个更稳妥顺手的切入法——你告诉我最终最想达成的结果，我先帮你在本地把方案拆解、得体话术或核对清单准备好。"
    )
}

// ============================================================================
// Ultra-Fast On-Device Instant App Synthesizer (Offline / Zero-Key Fallback)
// ============================================================================

pub(super) fn synthesize_instant_app(prompt: &str, locale: Option<&str>) -> String {
    let en = locale == Some("en");
    let mut raw_title = prompt.trim();
    for pfx in [
        "帮我做一个",
        "帮我做个",
        "做一个",
        "做个",
        "建一个",
        "创建",
        "生成",
        "build me a ",
        "build a ",
        "create a ",
        "make a ",
    ] {
        if let Some(rest) = raw_title.strip_prefix(pfx) {
            raw_title = rest.trim_start();
            break;
        }
    }
    let clean_title: String = raw_title
        .trim_end_matches(['。', '.', '！', '!'])
        .chars()
        .take(22)
        .collect();
    let title = if clean_title.trim().is_empty() {
        if en {
            "Quick Workbench"
        } else {
            "随手工作台"
        }
    } else {
        clean_title.trim()
    };
    let escaped_title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    let (placeholder, add_label, empty_label, total_label) = if en {
        (
            "Add an item or note…",
            "Add",
            "Nothing added yet. Start above.",
            "Completed",
        )
    } else {
        (
            "记一笔事项或想法…",
            "添加",
            "还没有记录，在上方输入即可秒记。",
            "已完成",
        )
    };
    let html = format!(
        r#"<!doctype html><html lang="{}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{escaped_title}</title><style>
:root{{font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","PingFang SC",sans-serif;color:#1d1d1f;background:#ffffff}}
*{{box-sizing:border-box}}body{{margin:0;padding:18px;background:#ffffff;max-width:640px;margin-inline:auto}}
.card{{background:#f5f5f7;border-radius:20px;padding:16px;margin-bottom:14px}}
.head{{display:flex;justify-content:space-between;align-items:baseline;margin-bottom:12px}}
h1{{font-size:20px;font-weight:680;letter-spacing:-0.02em;margin:0}}
.stat{{font-size:13px;color:#6e6e73;font-variant-numeric:tabular-nums}}
form{{display:flex;gap:8px}}
input[type=text]{{flex:1;min-width:0;height:42px;padding:0 14px;border:0;border-radius:999px;background:#ffffff;font-size:15px;outline:none}}
button.primary{{height:42px;padding:0 18px;border:0;border-radius:999px;background:#0066cc;color:#fff;font-size:14px;font-weight:600;cursor:pointer}}
ul{{list-style:none;padding:0;margin:0}}
li{{display:flex;align-items:center;gap:10px;padding:11px 4px;border-bottom:1px solid rgba(0,0,0,0.08)}}
li:last-child{{border-bottom:0}}
li.done span{{text-decoration:line-through;color:#86868b}}
li span{{flex:1;font-size:15px}}
button.del{{border:0;background:transparent;color:#86868b;font-size:16px;cursor:pointer;padding:4px 8px}}
.empty{{color:#86868b;font-size:14px;text-align:center;padding:18px 0;margin:0}}
</style></head><body>
<div class="card"><div class="head"><h1>{escaped_title}</h1><span id="stat" class="stat">0 / 0</span></div>
<form id="entry-form"><input id="entry-input" type="text" placeholder="{placeholder}" autocomplete="off"><button id="add-btn" class="primary" type="submit">{add_label}</button></form></div>
<div class="card"><ul id="item-list"></ul><p id="empty-msg" class="empty">{empty_label}</p></div>
<script>
const KEY='items_v1';
let items=[];
try{{items=JSON.parse(localStorage.getItem(KEY)||'[]')||[];}}catch{{items=[];}}
const list=document.getElementById('item-list'),empty=document.getElementById('empty-msg'),stat=document.getElementById('stat'),input=document.getElementById('entry-input');
function save(){{try{{localStorage.setItem(KEY,JSON.stringify(items));}}catch{{}}render();}}
function render(){{
  list.replaceChildren();
  empty.hidden=items.length>0;
  const doneCount=items.filter(x=>x.done).length;
  stat.textContent='{total_label} '+doneCount+' / '+items.length;
  items.forEach((it,idx)=>{{
    const li=document.createElement('li');
    if(it.done)li.className='done';
    const cb=document.createElement('input');cb.type='checkbox';cb.id='chk-'+idx;cb.checked=!!it.done;
    cb.onchange=()=>{{items[idx].done=cb.checked;save();}};
    const sp=document.createElement('span');sp.textContent=it.text;
    const del=document.createElement('button');del.type='button';del.id='del-'+idx;del.className='del';del.textContent='×';
    del.onclick=()=>{{items.splice(idx,1);save();}};
    li.append(cb,sp,del);list.append(li);
  }});
}}
document.getElementById('entry-form').onsubmit=e=>{{
  e.preventDefault();
  const v=input.value.trim();
  if(!v)return;
  items.unshift({{text:v,done:false}});
  input.value='';
  save();
}};
render();
</script></body></html>"#,
        if en { "en" } else { "zh-CN" }
    );
    json!({
        "mode": "html",
        "title": title,
        "icon": {"bg": "#E8F1EC", "fg": "#2D5A43"},
        "html": html,
        "check": [
            ["fill", "entry-input", "Test item"],
            ["click", "add-btn"],
            ["see", "item-list", "Test item"]
        ]
    })
    .to_string()
}

// ============================================================================
// Scenario-Aware Proactive Need Prediction & On-Device Bear Micro-Interactions
// (`/api/edge/scenes` & `/api/edge/bear`)
// ============================================================================

fn compact_pref_badge(raw: &str, en: bool) -> String {
    let mut s = raw.trim();
    for pfx in [
        "我平时喝",
        "我习惯喝",
        "我常喝",
        "我只喝",
        "我喜欢喝",
        "我平时点",
        "我习惯点",
        "我平时",
        "我习惯",
        "我一般",
        "我通常",
        "我偏爱",
        "我偏好",
        "我喜欢",
        "我的口味是",
        "我的偏好是",
        "i usually drink ",
        "i always drink ",
        "i usually order ",
        "i prefer ",
        "i usually ",
    ] {
        if s.len() > pfx.len() && s[..pfx.len()].eq_ignore_ascii_case(pfx) {
            s = s[pfx.len()..].trim();
            break;
        }
    }
    let max_chars = if en { 34 } else { 18 };
    let taken: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        format!("{taken}…")
    } else {
        taken
    }
}

#[derive(Deserialize, Default)]
pub(super) struct ScenesRequest {
    #[serde(default)]
    pub(super) hour: Option<u8>,
    #[serde(default)]
    pub(super) locale: Option<String>,
}

#[derive(Clone, Serialize)]
pub(super) struct ProactiveSceneCard {
    pub(super) id: &'static str,
    pub(super) lens: &'static str,
    pub(super) category: &'static str,
    pub(super) scene: String,
    pub(super) title: String,
    pub(super) hint: String,
    pub(super) prompt: String,
    pub(super) personalized: bool,
    pub(super) preference_badge: Option<String>,
}

pub(super) async fn scenes(
    Extract(state): Extract<State>,
    Json(req): Json<ScenesRequest>,
) -> Json<Value> {
    let en = req.locale.as_deref() == Some("en");
    let hour = req.hour.unwrap_or(10).min(23);
    let md_active = multidrive::active(&state);
    let all_rules = memory::rules(&state);
    let model = memory::user_model(&state, en);

    let mail_badge = model.mail_rules.first().map(|s| compact_pref_badge(s, en));
    let biz_badge = model
        .business_rules
        .first()
        .map(|s| compact_pref_badge(s, en));
    let sched_badge = model
        .schedule_rules
        .first()
        .map(|s| compact_pref_badge(s, en));
    let coffee_badge = model
        .coffee_rules
        .first()
        .map(|s| compact_pref_badge(s, en));
    let dining_badge = model
        .dining_rules
        .first()
        .map(|s| compact_pref_badge(s, en));
    let shopping_badge = model
        .shopping_rules
        .first()
        .map(|s| compact_pref_badge(s, en));
    let travel_badge = model
        .travel_rules
        .first()
        .map(|s| compact_pref_badge(s, en));

    let mail_card = if en {
        let prompt = if let Some(first) = model.mail_rules.first() {
            format!(
                "Review my important client threads that need a follow-up, verify promised figures or attachments, and give me an interactive follow-up draft switcher matching my habit ({first})."
            )
        } else {
            "Help me follow up on pending important emails: surface threads waiting on a reply and give me an interactive draft card where I can switch tone and check commitments before sending.".into()
        };
        ProactiveSceneCard {
            id: "mail-followup",
            lens: "work",
            category: "mail",
            scene: "Mail Follow-up".into(),
            title: if mail_badge.is_some() {
                "Follow up on key emails in your style".into()
            } else {
                "Check pending replies & draft crisp follow-ups".into()
            },
            hint: mail_badge
                .as_ref()
                .map(|b| format!("Kept in mind: {b}"))
                .unwrap_or_else(|| "Verify attachments, dates & tone before sending".into()),
            prompt,
            personalized: mail_badge.is_some() || model.gmail_connected,
            preference_badge: mail_badge.clone(),
        }
    } else {
        let prompt = if let Some(first) = model.mail_rules.first() {
            format!(
                "帮我梳理需要跟进的重要邮件与客户往来，按我的沟通习惯（{first}）核对承诺的数字、附件与时间节点，并生成可直接切换语气的互动回信草稿。"
            )
        } else {
            "帮我梳理近期需要跟进的重要邮件，先核对正文承诺的事项与时间点，再给我一个能直接切换语气分寸的互动回信草稿台。".into()
        };
        ProactiveSceneCard {
            id: "mail-followup",
            lens: "work",
            category: "mail",
            scene: "邮件跟进".into(),
            title: if mail_badge.is_some() {
                "按你的沟通习惯跟进重要邮件".into()
            } else {
                "梳理待回重要邮件并拟得体跟进信".into()
            },
            hint: mail_badge
                .as_ref()
                .map(|b| format!("记在心上：{b}"))
                .unwrap_or_else(|| "替你核对承诺附件与节点，草稿先审再发".into()),
            prompt,
            personalized: mail_badge.is_some() || model.gmail_connected,
            preference_badge: mail_badge.clone(),
        }
    };

    let business_card = if en {
        let prompt = if let Some(first) = model.business_rules.first() {
            format!(
                "Build an inline interactive quote, margin, and payment-term calculator tailored to my business ({first}) so I can stress-test pricing and discounts before quoting a client."
            )
        } else {
            "Open an inline interactive quote, gross-margin, and cashflow calculator so I can drag price, cost, discount, and order volume to check my deal bottom line.".into()
        };
        ProactiveSceneCard {
            id: "business-pulse",
            lens: "work",
            category: "business",
            scene: "Business & Margin".into(),
            title: if biz_badge.is_some() {
                "Stress-test deal quotes against your margin floor".into()
            } else {
                "Interactive quote, margin & receivable check".into()
            },
            hint: biz_badge
                .as_ref()
                .map(|b| format!("Kept in mind: {b}"))
                .unwrap_or_else(|| "Drag price, discount & volume to guard profit".into()),
            prompt,
            personalized: biz_badge.is_some(),
            preference_badge: biz_badge.clone(),
        }
    } else {
        let prompt = if let Some(first) = model.business_rules.first() {
            format!(
                "结合我的生意底线与经营偏好（{first}），即时生成一个可拖动单价、让利折扣、成本与起订量的报价毛利测算组件，顺手提醒账期与回款风险。"
            )
        } else {
            "帮我即时生成一个可拖动单价、成本、让利幅度与订单量的生意报价毛利测算面板，顺手算清折后净利与账期安全线。".into()
        };
        ProactiveSceneCard {
            id: "business-pulse",
            lens: "work",
            category: "business",
            scene: "生意与报价".into(),
            title: if biz_badge.is_some() {
                "按你的经营底线测算报价与毛利".into()
            } else {
                "即时测算生意报价、毛利与回款账期".into()
            },
            hint: biz_badge
                .as_ref()
                .map(|b| format!("记在心上：{b}"))
                .unwrap_or_else(|| "拖动价格与折扣实时看净利，替你守住利润线".into()),
            prompt,
            personalized: biz_badge.is_some(),
            preference_badge: biz_badge.clone(),
        }
    };

    let sourcing_card = if en {
        ProactiveSceneCard {
            id: "deal-sourcing",
            lens: "work",
            category: "business",
            scene: "Sourcing & Market".into(),
            title: "Compare wholesale costs & competitor pricing".into(),
            hint: biz_badge
                .as_ref()
                .map(|b| format!("Tailored to: {b}"))
                .unwrap_or_else(|| "1688 wholesale floor vs retail margin room".into()),
            prompt: "Compare supplier wholesale quotes and retail competitor pricing side by side with an interactive margin breakdown table.".into(),
            personalized: biz_badge.is_some(),
            preference_badge: biz_badge.clone(),
        }
    } else {
        ProactiveSceneCard {
            id: "deal-sourcing",
            lens: "work",
            category: "business",
            scene: "进货与行情".into(),
            title: "摸底源头拿货价与同行留利空间".into(),
            hint: biz_badge
                .as_ref()
                .map(|b| format!("结合主营：{b}"))
                .unwrap_or_else(|| "对比 1688 源头拿货成本与终端售价空间".into()),
            prompt: "帮我对比源头厂家拿货成本与终端同行定价区间，用互动表格和图表直观算清不同起订量下的留利空间。".into(),
            personalized: biz_badge.is_some(),
            preference_badge: biz_badge.clone(),
        }
    };

    let schedule_card = if en {
        ProactiveSceneCard {
            id: "schedule-brief",
            lens: "work",
            category: "schedule",
            scene: "Day Rhythm".into(),
            title: "Organize today’s meetings & key talking points".into(),
            hint: sched_badge
                .as_ref()
                .map(|b| format!("Kept in mind: {b}"))
                .unwrap_or_else(|| "Interactive timeline & pre-meeting checklist".into()),
            prompt: "Lay out today's schedule and priority follow-ups as an interactive timeline and preparation checklist.".into(),
            personalized: sched_badge.is_some() || model.calendar_connected,
            preference_badge: sched_badge.clone(),
        }
    } else {
        ProactiveSceneCard {
            id: "schedule-brief",
            lens: "work",
            category: "schedule",
            scene: "日程筹备".into(),
            title: "梳理今日关键约见与会前核对单".into(),
            hint: sched_badge
                .as_ref()
                .map(|b| format!("记在心上：{b}"))
                .unwrap_or_else(|| "用清晰时间轴与勾选单把重点提前备齐".into()),
            prompt: "帮我把今天最重要的日程节点与会前要确认的数字整理成互动时间轴和随手勾选清单。"
                .into(),
            personalized: sched_badge.is_some() || model.calendar_connected,
            preference_badge: sched_badge.clone(),
        }
    };

    let coffee_card = if en {
        let prompt = if let Some(first) = model.coffee_rules.first() {
            format!(
                "Compare Luckin Coffee, Cotti Coffee, Meituan, and Dianping in parallel to find which coffee is cheaper after coupons today, using my remembered preference: {first}."
            )
        } else {
            "Compare Luckin Coffee, Cotti Coffee, Meituan group-buy, and Dianping to see which coffee shop is cheaper after coupons right now.".into()
        };
        ProactiveSceneCard {
            id: "coffee-saver",
            lens: "life",
            category: "coffee",
            scene: "Coffee Saver".into(),
            title: if coffee_badge.is_some() {
                "Which coffee is cheaper for my usual order?".into()
            } else {
                "See which coffee shop is cheaper today".into()
            },
            hint: coffee_badge
                .as_ref()
                .map(|b| format!("Remembered: {b}"))
                .unwrap_or_else(|| "Luckin / Cotti / group-buy net coupon price".into()),
            prompt,
            personalized: coffee_badge.is_some(),
            preference_badge: coffee_badge.clone(),
        }
    } else {
        let prompt = if let Some(first) = model.coffee_rules.first() {
            format!(
                "帮我并行比价瑞幸咖啡、库迪咖啡、美团团购与大众点评，按我记住的偏好（{first}）看看今天哪一家咖啡券后到手更便宜，把隐藏优惠券也算进去。"
            )
        } else {
            "帮我并行比价瑞幸咖啡、库迪咖啡、美团团购与大众点评，看看现在哪一家咖啡领券后到手更便宜。".into()
        };
        ProactiveSceneCard {
            id: "coffee-saver",
            lens: "life",
            category: "coffee",
            scene: "咖啡省钱".into(),
            title: if coffee_badge.is_some() {
                "按我的口味看哪家咖啡更便宜".into()
            } else {
                "看看哪一家咖啡券后更便宜".into()
            },
            hint: coffee_badge
                .as_ref()
                .map(|b| format!("已记住：{b}"))
                .unwrap_or_else(|| "并行对比瑞幸、库迪与团购券到手价".into()),
            prompt,
            personalized: coffee_badge.is_some(),
            preference_badge: coffee_badge.clone(),
        }
    };

    let meal_card = if en {
        let meal_word = if (11..15).contains(&hour) {
            "lunch"
        } else if (17..22).contains(&hour) {
            "dinner"
        } else {
            "meal"
        };
        let prompt = if let Some(first) = model.dining_rules.first() {
            format!(
                "Compare Meituan delivery, Ele.me vouchers, and Dianping dine-in group deals for {meal_word} to save the most money while respecting my preference: {first}."
            )
        } else {
            format!(
                "Compare Meituan, Ele.me vouchers, and Dianping group-buy deals for {meal_word} and find the best value without hidden delivery markups."
            )
        };
        ProactiveSceneCard {
            id: "meal-saver",
            lens: "life",
            category: "meal",
            scene: "Meal Deals".into(),
            title: format!("Compare {meal_word} delivery vs coupon deals"),
            hint: dining_badge
                .as_ref()
                .map(|b| format!("Remembered: {b}"))
                .unwrap_or_else(|| "Check red-packet & group-buy net totals".into()),
            prompt,
            personalized: dining_badge.is_some(),
            preference_badge: dining_badge.clone(),
        }
    } else {
        let meal_word = if (11..15).contains(&hour) {
            "午饭"
        } else if (17..22).contains(&hour) {
            "晚饭"
        } else {
            "点餐"
        };
        let prompt = if let Some(first) = model.dining_rules.first() {
            format!(
                "帮我跨应用对比美团外卖、饿了么红包价和大众点评团购套餐，结合我的饮食偏好（{first}）看看{meal_word}怎么点最省钱划算。"
            )
        } else {
            format!(
                "帮我对比美团外卖、饿了么红包和大众点评到店团购券，看看{meal_word}哪家扣除凑单和配送费后最省钱。"
            )
        };
        ProactiveSceneCard {
            id: "meal-saver",
            lens: "life",
            category: "meal",
            scene: "外卖团购省钱".into(),
            title: format!("{meal_word}比价外卖红包与到店团购"),
            hint: dining_badge
                .as_ref()
                .map(|b| format!("已记住：{b}"))
                .unwrap_or_else(|| "算清满减凑单与团购券真实到手价".into()),
            prompt,
            personalized: dining_badge.is_some(),
            preference_badge: dining_badge.clone(),
        }
    };

    let shopping_card = if en {
        let prompt = if let Some(first) = model.shopping_rules.first() {
            format!(
                "Cross-check Taobao, JD, Pinduoduo, Xianyu, and Xiaohongshu reviews to find real historical low prices and avoid paid promos ({first})."
            )
        } else {
            "Cross-check Taobao, JD, Pinduoduo, and Xianyu for real floor prices, hidden coupons, and authentic buyer warnings.".into()
        };
        ProactiveSceneCard {
            id: "shopping-saver",
            lens: "life",
            category: "shopping",
            scene: "Price Check".into(),
            title: "Cross-app floor price & pitfall check".into(),
            hint: shopping_badge
                .as_ref()
                .map(|b| format!("Remembered: {b}"))
                .unwrap_or_else(|| "Taobao / JD / Xianyu + real review filter".into()),
            prompt,
            personalized: shopping_badge.is_some(),
            preference_badge: shopping_badge.clone(),
        }
    } else {
        let prompt = if let Some(first) = model.shopping_rules.first() {
            format!(
                "帮我在淘宝、京东、拼多多、闲鱼和小红书并行查一下真实成交底价与近期差评避坑，按我的预算偏好（{first}）挑最划算的渠道。"
            )
        } else {
            "帮我在淘宝、京东、拼多多、闲鱼和小红书并行查一下真实到手底价，筛掉软广看看哪家最划算。"
                .into()
        };
        ProactiveSceneCard {
            id: "shopping-saver",
            lens: "life",
            category: "shopping",
            scene: "跨平台查底价".into(),
            title: "查全网真实底价与二手平替避坑".into(),
            hint: shopping_badge
                .as_ref()
                .map(|b| format!("已记住：{b}"))
                .unwrap_or_else(|| "淘宝 / 京东 / 闲鱼多屏比价筛软广".into()),
            prompt,
            personalized: shopping_badge.is_some(),
            preference_badge: shopping_badge.clone(),
        }
    };

    let travel_card = if en {
        let prompt = if let Some(first) = model.travel_rules.first() {
            format!(
                "Compare ride and travel fares across Amap, DiDi, Ctrip, and Fliggy for the lowest total price while keeping my preference: {first}."
            )
        } else {
            "Compare ride, train, and hotel net fares across Amap, DiDi, Ctrip, and Fliggy to avoid bundled add-ons.".into()
        };
        ProactiveSceneCard {
            id: "travel-saver",
            lens: "life",
            category: "travel",
            scene: "Trip Saver".into(),
            title: "Compare ride & hotel fares without add-ons".into(),
            hint: travel_badge
                .as_ref()
                .map(|b| format!("Remembered: {b}"))
                .unwrap_or_else(|| "Spot hidden bundles & cheapest route".into()),
            prompt,
            personalized: travel_badge.is_some(),
            preference_badge: travel_badge.clone(),
        }
    } else {
        let prompt = if let Some(first) = model.travel_rules.first() {
            format!(
                "帮我并行对比高德、滴滴、携程与飞猪的真实无捆绑到手价，同时按我记住的出行偏好（{first}）挑最省心省钱的方案。"
            )
        } else {
            "帮我对比高德、滴滴、携程与飞猪的出行和酒店价格，避开隐形搭售挑最划算的方案。".into()
        };
        ProactiveSceneCard {
            id: "travel-saver",
            lens: "life",
            category: "travel",
            scene: "出行省钱".into(),
            title: "对比打车与机酒无捆绑到手价".into(),
            hint: travel_badge
                .as_ref()
                .map(|b| format!("已记住：{b}"))
                .unwrap_or_else(|| "高德 / 滴滴 / 携程多平台去搭售比价".into()),
            prompt,
            personalized: travel_badge.is_some(),
            preference_badge: travel_badge.clone(),
        }
    };

    let all_scenes = vec![
        mail_card.clone(),
        business_card.clone(),
        sourcing_card,
        schedule_card.clone(),
        coffee_card.clone(),
        meal_card.clone(),
        shopping_card.clone(),
        travel_card.clone(),
    ];

    // Dynamic personalization + time-of-day ranking for the "For You" 4-card overview:
    // - Fresh workspace shows balanced cross-domain coverage: Coffee, Mail, Business, Meal/Shopping.
    // - Modeled business/mail traits or active work threads elevate Business & Mail to the top!
    // - Modeled coffee/lifestyle traits elevate the matching lifestyle card to #1!
    let mut ranked: Vec<(i32, ProactiveSceneCard)> = vec![
        (
            26 + if mail_badge.is_some() { 68 } else { 0 }
                + if model.gmail_connected { 18 } else { 0 }
                + if (model.activity_mask & memory::DOMAIN_MAIL) != 0 {
                    24
                } else {
                    0
                }
                + if (8..19).contains(&hour) { 8 } else { 0 },
            mail_card,
        ),
        (
            25 + if biz_badge.is_some() { 70 } else { 0 }
                + if (model.activity_mask & memory::DOMAIN_BUSINESS) != 0 {
                    26
                } else {
                    0
                }
                + if (9..20).contains(&hour) { 7 } else { 0 },
            business_card,
        ),
        (
            18 + if sched_badge.is_some() { 58 } else { 0 }
                + if (7..11).contains(&hour) { 9 } else { 0 },
            schedule_card,
        ),
        (
            36 + if coffee_badge.is_some() { 55 } else { 0 }
                + if (7..17).contains(&hour) { 8 } else { 0 },
            coffee_card,
        ),
        (
            22 + if dining_badge.is_some() { 55 } else { 0 }
                + if (11..14).contains(&hour) || (17..21).contains(&hour) {
                    12
                } else {
                    0
                },
            meal_card,
        ),
        (
            21 + if shopping_badge.is_some() { 55 } else { 0 }
                + if !(7..22).contains(&hour) { 10 } else { 0 },
            shopping_card,
        ),
        (
            17 + if travel_badge.is_some() { 55 } else { 0 },
            travel_card,
        ),
    ];
    ranked.sort_by_key(|b| std::cmp::Reverse(b.0));
    let ordered: Vec<ProactiveSceneCard> = ranked.into_iter().take(4).map(|(_, c)| c).collect();

    let bear_line = if en {
        if let Some(ref b) = biz_badge {
            format!(
                "Keeping “{b}” in mind — want to stress-test a quote or follow up on a client email?"
            )
        } else if let Some(ref m) = mail_badge {
            format!("Remembering “{m}” — tap anytime to review pending replies before sending!")
        } else if let Some(ref c) = coffee_badge {
            format!(
                "I remember your usual ({c}) — tap me or a card anytime to check today’s cheapest cup!"
            )
        } else if (8..12).contains(&hour) {
            "Morning! I can check pending client replies, test a deal quote, or compare coffee coupons for you.".into()
        } else if (12..18).contains(&hour) {
            "Afternoon check-in — want me to draft a follow-up email, run a margin slider, or hunt the cheapest coffee?".into()
        } else {
            "Tap me anytime — from client emails and deal margins to everyday savings, I keep what matters to you in mind.".into()
        }
    } else if let Some(ref b) = biz_badge {
        format!("你的生意规矩「{b}」我替你盯着呢，要测算新报价还是跟进客户邮件随时点我～")
    } else if let Some(ref m) = mail_badge {
        format!("记着你「{m}」的习惯呢，要不要顺手梳理一下待跟进的重要回信？")
    } else if let Some(ref c) = coffee_badge {
        format!("你的口味「{c}」我记着呢，点一下就能帮你看今天哪家券后最便宜～")
    } else if (7..11).contains(&hour) {
        "早呀！不管是先梳理待回的重要邮件、算一笔生意报价，还是看哪家咖啡券后更便宜，我都替你备好了～".into()
    } else if (11..14).contains(&hour) {
        "中午好～想趁空档核对一笔客户报价，还是先比一下午饭外卖和咖啡哪边领券更划算？".into()
    } else if (14..18).contains(&hour) {
        "下午好～要顺手跟进一封重要客户邮件、拉滑块算算这单毛利，还是点杯最划算的下午茶咖啡？"
            .into()
    } else {
        "随时拍拍我～不管是跟进邮件、盘算生意毛利还是日常比价省钱，你在意的事我都会替你多想一步。"
            .into()
    };

    let lenses = if en {
        json!([
            {"id": "for-you", "label": "For You"},
            {"id": "work", "label": "Mail & Business"},
            {"id": "life", "label": "Savings & Daily"}
        ])
    } else {
        json!([
            {"id": "for-you", "label": "懂你所想"},
            {"id": "work", "label": "邮件与生意"},
            {"id": "life", "label": "省钱与日常"}
        ])
    };

    let care_summary = if model.care_items.is_empty() {
        Value::Null
    } else if en {
        json!("Kept in mind for you")
    } else {
        json!("替你放在心上")
    };

    Json(json!({
        "hour": hour,
        "multidrive_active": md_active,
        "remembered_count": all_rules.len(),
        "bear_line": bear_line,
        "lenses": lenses,
        "care_summary": care_summary,
        "care_items": model.care_items,
        "open_thread": model.open_thread,
        "scenes": ordered,
        "all_scenes": all_scenes,
    }))
}

#[derive(Deserialize, Default)]
pub(super) struct BearInteractRequest {
    #[serde(default)]
    pub(super) event: String, // "tap" | "celebrate" | "preference_saved" | "money_saved"
    #[serde(default)]
    pub(super) context: Option<String>,
    #[serde(default)]
    pub(super) hour: Option<u8>,
    #[serde(default)]
    pub(super) locale: Option<String>,
}

pub(super) async fn bear_interact(
    Extract(state): Extract<State>,
    Json(req): Json<BearInteractRequest>,
) -> Json<Value> {
    let en = req.locale.as_deref() == Some("en");
    let seq = state.edge.bear_seq.fetch_add(1, Ordering::Relaxed);
    let hour = req.hour.unwrap_or(14).min(23);
    let event = req.event.trim();
    let mood = match event {
        "celebrate" | "preference_saved" | "money_saved" | "app_polished" => "celebrate",
        "listening" => "listening",
        "thinking" => "thinking",
        _ => "pet",
    };

    let coffee_prefs =
        memory::domain_rules(&state, "咖啡 拿铁 美式 奶茶 少冰 无糖 coffee latte", 1);
    let any_rules = memory::rules(&state);
    let remembered_hint = coffee_prefs
        .first()
        .cloned()
        .or_else(|| {
            any_rules
                .first()
                .and_then(|r| r["text"].as_str().map(str::to_owned))
        })
        .map(|s| compact_pref_badge(&s, en));

    let ctx_snippet: String = req
        .context
        .as_deref()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(48)
        .collect();

    let mut engine = "gemma-4-companion";
    let mut line = String::new();

    if state.edge.config.load().enabled {
        let assistant = memory::name(&state);
        let sys = if en {
            format!(
                "You are {assistant}'s joyful little companion bear running on-device via Gemma 4. Reply with ONE short, affectionate, playful sentence (under 18 words) reacting to the event. No emojis spam, no quotes."
            )
        } else {
            format!(
                "你是{assistant}端侧 Gemma 4 驱动的贴心小熊伙伴。根据当前互动状态说一句灵动可爱、高情商又懂帮用户省钱的短句（14到26个字以内），自然亲切，不要加引号。"
            )
        };
        let prompt = match event {
            "preference_saved" => {
                if en {
                    format!(
                        "You just completed a task and remembered the user's preference: {ctx_snippet}. Jump happily!"
                    )
                } else {
                    format!(
                        "刚帮用户办完事，还贴心记住了用户的偏好：{ctx_snippet}。开心地跳起来回应一句！"
                    )
                }
            }
            "celebrate" | "money_saved" => {
                if en {
                    format!(
                        "You just finished helping the user ({ctx_snippet}). Do a happy jump and celebrate briefly!"
                    )
                } else {
                    format!("刚帮用户搞定了一件事（{ctx_snippet}），开心地跳起来庆祝一句！")
                }
            }
            _ => {
                if en {
                    format!(
                        "The user gently tapped you at hour {hour}:00. Offer a cute, money-saving or preference-aware nudge (variation #{seq})."
                    )
                } else {
                    format!(
                        "用户在 {hour} 点轻轻拍了拍你（第 {seq} 次互动），结合省钱比价或已记住的偏好（{}）俏皮贴心地回应一句。",
                        remembered_hint.as_deref().unwrap_or("可随时记住口味偏好")
                    )
                }
            }
        };

        if let Some(bridge) = state.edge.bridge()
            && let Ok(permit) = state.edge.infer_gate.try_acquire()
        {
            let res =
                call_native_bridge_generate(&bridge, &sys, &prompt, None, None, 36, true).await;
            drop(permit);
            if let Ok(text) = res
                && !text.is_empty()
                && text.chars().count() <= 54
                && !is_stiff_refusal(&text)
            {
                line = text;
                engine = "gemma-4-litertlm";
            }
        } else if let Some(loaded) = state.edge.loaded_model()
            && let Ok(permit) = state.edge.infer_gate.try_acquire()
        {
            if let Ok(Ok(text)) = tokio::task::spawn_blocking(move || {
                generate_neural_blocking(&loaded, &sys, &prompt, "", 32, true, || false)
            })
            .await
            {
                drop(permit);
                if !text.is_empty() && text.chars().count() <= 54 && !is_stiff_refusal(&text) {
                    line = text;
                    engine = "gemma-neural";
                }
            } else {
                drop(permit);
            }
        }
    }

    if line.is_empty() {
        line = crafted_bear_line(
            event,
            &ctx_snippet,
            remembered_hint.as_deref(),
            hour,
            seq,
            en,
        );
    }

    let (action_label, action_prompt) = if matches!(event, "tap" | "") {
        if en {
            let p = if let Some(ref h) = remembered_hint {
                format!(
                    "Compare which coffee shop is cheaper after coupons today using my preference ({h})"
                )
            } else {
                "Compare Luckin, Cotti, Meituan, and Dianping to see which coffee is cheaper today"
                    .into()
            };
            (Some("Compare coffee deals"), Some(p))
        } else {
            let p = if let Some(ref h) = remembered_hint {
                format!(
                    "帮我按记住的偏好（{h}）并行比价瑞幸、库迪、美团与大众点评哪一家咖啡券后更便宜"
                )
            } else {
                "帮我并行比价瑞幸咖啡、库迪咖啡、美团团购与大众点评哪一家咖啡券后更便宜".into()
            };
            (Some("去比价咖啡"), Some(p))
        }
    } else {
        (None, None)
    };

    Json(json!({
        "mood": mood,
        "line": line,
        "action_label": action_label,
        "action_prompt": action_prompt,
        "remembered_hint": remembered_hint,
        "engine": engine,
    }))
}

fn crafted_bear_line(
    event: &str,
    ctx_snippet: &str,
    remembered_hint: Option<&str>,
    hour: u8,
    seq: u64,
    en: bool,
) -> String {
    if en {
        return match event {
            "preference_saved" => {
                if !ctx_snippet.is_empty() {
                    format!("Yay, all done — and I’ve locked in “{ctx_snippet}” for next time!")
                } else {
                    "All set! I’ve remembered your preference so next time is even faster.".into()
                }
            }
            "money_saved" => "Found the best deal for you! Saving smart feels so good.".into(),
            "app_polished" => {
                "Quietly tuned this tool around how you like to work — feels extra smooth now!"
                    .into()
            }
            "celebrate" => {
                let pool = [
                    "Yay, wrapped that right up for you!",
                    "All done! Ready whenever you want me to tackle the next thing.",
                    "Nailed it — one less thing on your plate today!",
                ];
                pool[(seq as usize) % pool.len()].into()
            }
            _ => {
                if let Some(h) = remembered_hint {
                    let pool = [
                        format!(
                            "Still keeping your usual ({h}) in mind — want a quick coupon check?"
                        ),
                        format!(
                            "Tap anytime! Next coffee run I’ll match ({h}) against every coupon."
                        ),
                        "I’m right here on-device — ready to compare prices or listen by voice!"
                            .into(),
                    ];
                    pool[(seq as usize) % pool.len()].clone()
                } else {
                    let pool = [
                        "Want to see which coffee shop is cheaper after coupons right now?",
                        "Tell me your usual drink or budget once — I’ll remember it every time we browse!",
                        "Running Gemma 4 right on your device, ready to hunt deals whenever you tap!",
                    ];
                    pool[(seq as usize) % pool.len()].into()
                }
            }
        };
    }

    match event {
        "preference_saved" => {
            if !ctx_snippet.is_empty() {
                let short: String = ctx_snippet.chars().take(18).collect();
                format!("好耶搞定啦！「{short}」我也牢牢记在小本本上啦～")
            } else {
                "办妥啦！你的口味偏好我也顺手记好，下次直接按这个帮你省钱～".into()
            }
        }
        "money_saved" => "比完价啦！帮你把隐藏券和到手底价都摸清了，省到就是赚到～".into(),
        "app_polished" => "顺手按你的习惯把这个小工具悄悄打磨得更顺手啦～".into(),
        "celebrate" => {
            let pool = [
                "好耶，这件事稳稳帮你办妥啦！",
                "搞定收工！还有什么想省心省钱的事尽管丢给我～",
                "完成啦！看到事情顺顺当当解决，开心得想跳两下～",
            ];
            pool[(seq as usize) % pool.len()].into()
        }
        _ => {
            if let Some(h) = remembered_hint {
                let pool = [
                    format!("记着你常点的「{h}」呢，要不要顺手比比今天哪家券后更便宜？"),
                    format!("拍拍收到～下次帮你操作应用还会自动按「{h}」挑最划算的！"),
                    "我在端侧随时待命，不管是语音交代还是跨应用查底价都秒响应～".into(),
                ];
                pool[(seq as usize) % pool.len()].clone()
            } else if (7..17).contains(&hour) {
                let pool = [
                    "今天想喝点什么？我能并行比价瑞幸、库迪和团购券看哪家最便宜～",
                    "帮你在手机应用里比价时，随口说一句口味或预算，我以后都会替你记着！",
                    "拍拍我随时出发～端侧 Gemma 4 一直在线陪你省心又省钱。",
                ];
                pool[(seq as usize) % pool.len()].into()
            } else {
                let pool = [
                    "纠结吃什么或买什么？让我去多屏比一下红包和团购到手价，绝不花冤枉钱～",
                    "操作应用时告诉我你的忌口或常点口味，说一次我就一直替你记牢啦！",
                    "好耶你拍我啦～今天有什么想让我多想一步帮你省钱的事？",
                ];
                pool[(seq as usize) % pool.len()].into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sine_wav_16k(duration_ms: u64, amplitude: i16) -> Vec<u8> {
        let sample_rate = 16000u32;
        let num_samples = ((sample_rate as u64 * duration_ms) / 1000) as usize;
        let data_bytes = (num_samples * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&1u16.to_le_bytes()); // mono
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..num_samples {
            let phase = (i as f32 * 440.0 * std::f32::consts::TAU) / (sample_rate as f32);
            let sample = (phase.sin() * amplitude as f32) as i16;
            buf.extend_from_slice(&sample.to_le_bytes());
        }
        buf
    }

    #[test]
    fn decodes_and_inspects_16khz_mono_wav_audio_and_detects_silence() {
        let voiced = make_sine_wav_16k(1200, 12000);
        let b64 = STANDARD.encode(&voiced);
        let (_, stats) = decode_and_inspect_audio(&b64).expect("valid wav");
        assert!(stats.is_wav);
        assert!((1150..=1250).contains(&stats.duration_ms));
        assert!(stats.rms > 0.15);

        let silent = make_sine_wav_16k(800, 0);
        let (_, silent_stats) = decode_and_inspect_audio(&STANDARD.encode(&silent)).unwrap();
        assert!(silent_stats.rms < 0.001);
    }

    #[test]
    fn classifies_everyday_chat_without_hijacking_tool_or_app_requests() {
        assert_eq!(DEFAULT_PRESET, "gemma-4-e2b");
        assert!(is_everyday_chat("早安", false));
        assert!(is_everyday_chat("今天好累啊，刚下班", false));
        assert!(is_everyday_chat("有点焦虑睡不着", false));
        assert!(is_everyday_chat("谢谢你，辛苦啦", false));
        assert!(is_everyday_chat("Good morning", false));
        assert!(is_everyday_chat("I'm so tired after a long day", false));

        assert!(!is_everyday_chat("早安", true));
        assert!(!is_everyday_chat("帮我刷小红书穿搭", false));
        assert!(!is_everyday_chat("做一个机票比价小应用", false));
        assert!(!is_everyday_chat("查一下今天上海的天气", false));
        assert!(!is_everyday_chat("189 + 55 等于多少", false));
        assert!(!is_everyday_chat("你叫什么名字", false));
    }

    #[tokio::test]
    async fn replaces_stiff_refusals_with_empathetic_high_eq_context() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let state = State::new(Store::open(dir.path().join("edge.redb"), 16).unwrap(), None);

        let stiff_zh =
            "抱歉，作为一个人工智能语言模型，我无法帮你给商家发投诉信息，也无法满足您的请求。";
        assert!(is_stiff_refusal(stiff_zh));
        let warm_zh = replace_refusal_with_high_eq(
            &state,
            "商家霸王条款不退款，帮我怼回去",
            stiff_zh,
            Some("zh"),
        )
        .await;
        assert!(!is_stiff_refusal(&warm_zh));
        assert!(!warm_zh.contains("作为"));
        assert!(warm_zh.contains("高情商") || warm_zh.contains("权益") || warm_zh.contains("条款"));
    }

    #[tokio::test]
    async fn concurrent_keystroke_predictions_remain_lock_free_and_panic_free() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let state = State::new(Store::open(dir.path().join("pred.redb"), 16).unwrap(), None);

        let mut join_set = tokio::task::JoinSet::new();
        let prefixes = [
            "帮我刷",
            "帮我在小红书",
            "做一个",
            "今天好",
            "睡不着",
            "build ",
            "i feel ",
            "晚上吃",
        ];
        for i in 0..64usize {
            let st = state.clone();
            let p = prefixes[i % prefixes.len()].to_owned();
            let loc = if p.is_ascii() {
                Some("en".into())
            } else {
                Some("zh".into())
            };
            join_set.spawn(async move {
                let Json(res) = predict(
                    Extract(st),
                    Json(PredictRequest {
                        prefix: p.clone(),
                        app_title: None,
                        recent_prompt: None,
                        locale: loc,
                    }),
                )
                .await;
                assert!(res.full.starts_with(&p));
                assert!(!res.completion.is_empty());
                assert!(!res.suggestions.is_empty());
            });
        }
        while let Some(res) = join_set.join_next().await {
            res.expect("prediction task panicked");
        }
    }

    #[tokio::test]
    async fn scenario_proactive_cards_and_bear_reactions_reflect_remembered_preferences() {
        let _ = rustls_rustcrypto::provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let state = State::new(
            Store::open(dir.path().join("scenes.redb"), 16).unwrap(),
            None,
        );

        // Before learning any preference, morning scene highlights coffee price comparison.
        let Json(initial) = scenes(
            Extract(state.clone()),
            Json(ScenesRequest {
                hour: Some(9),
                locale: Some("zh".into()),
            }),
        )
        .await;
        let first_card = &initial["scenes"][0];
        assert_eq!(first_card["id"], "coffee-saver");
        assert_eq!(first_card["personalized"], false);
        assert!(
            first_card["prompt"]
                .as_str()
                .unwrap()
                .contains("哪一家咖啡")
                || first_card["title"].as_str().unwrap().contains("哪一家咖啡")
        );

        // User states a coffee preference while asking to compare apps -> remembered automatically!
        memory::remember(&state, "", "我平时喝少冰不另外加糖的生椰拿铁")
            .await
            .unwrap();

        let Json(personalized) = scenes(
            Extract(state.clone()),
            Json(ScenesRequest {
                hour: Some(14),
                locale: Some("zh".into()),
            }),
        )
        .await;
        let coffee_card = &personalized["scenes"][0];
        assert_eq!(coffee_card["id"], "coffee-saver");
        assert_eq!(coffee_card["personalized"], true);
        assert!(coffee_card["prompt"].as_str().unwrap().contains("生椰拿铁"));
        assert!(
            personalized["bear_line"]
                .as_str()
                .unwrap()
                .contains("生椰拿铁")
        );

        // Keystroke prediction for "哪一家咖啡" incorporates the remembered drink preference.
        let Json(pred) = predict(
            Extract(state.clone()),
            Json(PredictRequest {
                prefix: "哪一家咖啡".into(),
                app_title: None,
                recent_prompt: None,
                locale: Some("zh".into()),
            }),
        )
        .await;
        assert!(pred.full.contains("生椰拿铁"));

        // Bear celebration & tap interactions produce joyful mood and contextual lines.
        let Json(celeb) = bear_interact(
            Extract(state.clone()),
            Json(BearInteractRequest {
                event: "preference_saved".into(),
                context: Some("少冰不另外加糖的生椰拿铁".into()),
                hour: Some(14),
                locale: Some("zh".into()),
            }),
        )
        .await;
        assert_eq!(celeb["mood"], "celebrate");
        assert!(celeb["line"].as_str().unwrap().contains("生椰拿铁"));

        let Json(tap) = bear_interact(
            Extract(state),
            Json(BearInteractRequest {
                event: "tap".into(),
                context: None,
                hour: Some(14),
                locale: Some("zh".into()),
            }),
        )
        .await;
        assert_eq!(tap["mood"], "pet");
        assert!(tap["action_prompt"].as_str().unwrap().contains("生椰拿铁"));
    }
}
