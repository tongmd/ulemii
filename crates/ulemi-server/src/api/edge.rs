//! Pure-Rust on-device small model runtime (`Qwen3-0.6B` / `Qwen3-1.7B` quantized GGUF via Candle).
//!
//! Responsibilities:
//! 1. Real-time keystroke input prediction & speculative answer pre-warming (`/api/edge/predict`)
//!    with lock-free `ArcSwap` reader caches and `AtomicU64` latest-wins epoch cancellation.
//! 2. Millisecond high-EQ on-device responses for everyday casual & emotional conversations.
//! 3. Proactive high-EQ context framing and automatic replacement of stiff, preachy AI refusals.
//! 4. Mirror-resilient (`hf-mirror.com` / `huggingface.co`) background GGUF download for mobile.

use super::*;
use crate::api::desk::Question;
use arc_swap::ArcSwap;
use candle_core::{Device, Tensor, quantized::gguf_file};
use candle_transformers::models::{quantized_qwen2, quantized_qwen3};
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
pub(super) const DEFAULT_PRESET: &str = "qwen3-0.6b";

#[derive(Clone, Copy, Serialize)]
pub(super) struct EdgePreset {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) params: &'static str,
    pub(super) size_mb: u64,
    pub(super) gguf_repo: &'static str,
    pub(super) gguf_file: &'static str,
    pub(super) tokenizer_repo: &'static str,
}

pub(super) const PRESETS: &[EdgePreset] = &[
    EdgePreset {
        id: "qwen3-0.6b",
        label: "Qwen3-0.6B (极速实时预测 + 日常高情商)",
        params: "0.6B Q4_K_M",
        size_mb: 384,
        gguf_repo: "unsloth/Qwen3-0.6B-GGUF",
        gguf_file: "Qwen3-0.6B-Q4_K_M.gguf",
        tokenizer_repo: "Qwen/Qwen3-0.6B",
    },
    EdgePreset {
        id: "qwen3-1.7b",
        label: "Qwen3-1.7B (深度共情 + 复杂语境增强)",
        params: "1.7B Q4_K_M",
        size_mb: 1060,
        gguf_repo: "unsloth/Qwen3-1.7B-GGUF",
        gguf_file: "Qwen3-1.7B-Q4_K_M.gguf",
        tokenizer_repo: "Qwen/Qwen3-1.7B",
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
        }
    }
}

#[derive(Clone, Serialize, Default)]
pub(super) struct EdgeDownloadProgress {
    pub(super) state: String, // "idle" | "downloading" | "ready" | "error"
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

enum QuantizedWeights {
    Qwen3(quantized_qwen3::ModelWeights),
    Qwen2(quantized_qwen2::ModelWeights),
}

impl QuantizedWeights {
    fn forward(&mut self, input: &Tensor, offset: usize) -> candle_core::Result<Tensor> {
        match self {
            Self::Qwen3(m) => m.forward(input, offset),
            Self::Qwen2(m) => m.forward(input, offset),
        }
    }

    fn clear_kv_cache(&mut self) {
        match self {
            Self::Qwen3(m) => m.clear_kv_cache(),
            Self::Qwen2(_) => {}
        }
    }
}

struct LoadedModel {
    preset_id: String,
    tokenizer: Arc<Tokenizer>,
    weights: StdMutex<QuantizedWeights>,
    eos_tokens: Vec<u32>,
}

pub(super) struct EdgeRuntime {
    dir: StdMutex<Option<PathBuf>>,
    config: ArcSwap<EdgeConfig>,
    progress: ArcSwap<EdgeDownloadProgress>,
    loaded: ArcSwap<Option<Arc<LoadedModel>>>,
    pred_cache: ArcSwap<BTreeMap<String, (u128, PredictionResult)>>,
    spec_cache: ArcSwap<BTreeMap<String, (u128, String)>>,
    predict_epoch: AtomicU64,
    downloading: AtomicBool,
    download_writer: Mutex<()>,
    infer_gate: Semaphore,
}

impl Default for EdgeRuntime {
    fn default() -> Self {
        Self {
            dir: StdMutex::new(None),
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

static LOOPBACK_DOWNLOAD_HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::limited(4))
        .build()
        .expect("Edge loopback HTTP client")
});

fn http_for(url: &str) -> &'static Client {
    if url.contains("://127.0.0.1") || url.contains("://localhost") {
        &LOOPBACK_DOWNLOAD_HTTP
    } else {
        &DOWNLOAD_HTTP
    }
}

fn mirror_bases() -> Vec<String> {
    if let Ok(custom) = std::env::var("ULEMI_EDGE_BASE_URL") {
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

    fn model_dir(&self) -> PathBuf {
        if let Ok(env_dir) = std::env::var("ULEMI_EDGE_MODEL_DIR") {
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

pub(super) async fn sync_on_startup(state: &State) {
    let cfg = state
        .store
        .snapshot()
        .get(Table::Preferences, STORAGE_KEY)
        .and_then(|v| serde_json::from_value::<EdgeConfig>(v.clone()).ok())
        .unwrap_or_default();
    let preset = find_preset(&cfg.preset);
    state.edge.config.store(Arc::new(cfg.clone()));
    let (gguf_path, tok_path) = state.edge.paths_for(preset);
    if gguf_path.exists() && tok_path.exists() {
        let edge = state.edge.clone();
        tokio::spawn(async move {
            let _ = try_load_from_disk(&edge, preset).await;
        });
    } else if cfg.enabled
        && (state.multidrive_local || std::env::var("ULEMI_EDGE_AUTO").as_deref() == Ok("1"))
        && std::env::var("ULEMI_EDGE_DISABLE_AUTO").as_deref() != Ok("1")
    {
        // On standalone phone APK (or when explicitly enabled), warm weights in background without blocking UI.
        let state_clone = state.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let _ = ensure_downloaded(state_clone, preset).await;
        });
    }
}

fn load_gguf_blocking(
    gguf_path: &Path,
    tok_path: &Path,
    preset_id: &str,
) -> Result<LoadedModel, String> {
    let tokenizer =
        tokenizers::from_file(tok_path).map_err(|e| format!("Failed to load tokenizer: {e}"))?;
    let file = File::open(gguf_path).map_err(|e| format!("Failed to open GGUF: {e}"))?;
    let mut reader = BufReader::new(file);
    let content =
        gguf_file::Content::read(&mut reader).map_err(|e| format!("Invalid GGUF header: {e}"))?;
    let arch = content
        .metadata
        .get("general.architecture")
        .and_then(|v| v.to_string().ok())
        .map(String::as_str)
        .unwrap_or("qwen3");
    let device = Device::Cpu;
    let weights = if arch.contains("qwen2") {
        let m = quantized_qwen2::ModelWeights::from_gguf(content, &mut reader, &device)
            .map_err(|e| format!("Failed to load Qwen2 GGUF weights: {e}"))?;
        QuantizedWeights::Qwen2(m)
    } else {
        let m = quantized_qwen3::ModelWeights::from_gguf(content, &mut reader, &device)
            .map_err(|e| format!("Failed to load Qwen3 GGUF weights: {e}"))?;
        QuantizedWeights::Qwen3(m)
    };
    let mut eos_tokens = Vec::new();
    for tok in ["<|im_end|>", "<|endoftext|>", "</s>"] {
        if let Some(id) = tokenizer.token_to_id(tok)
            && !eos_tokens.contains(&id)
        {
            eos_tokens.push(id);
        }
    }
    if eos_tokens.is_empty() {
        eos_tokens.extend([151645, 151643]);
    }
    Ok(LoadedModel {
        preset_id: preset_id.to_owned(),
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
        return Err("Model files not yet downloaded".into());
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
    // Qwen3 `/no_think` + prefilled empty `<think>\n\n</think>\n` skips reasoning latency completely.
    let formatted = format!(
        "<|im_start|>system\n{system} /no_think<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n{assistant_prefill}"
    );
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
    weights.clear_kv_cache();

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
            && (piece.contains('\n') || piece.contains("<|"))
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
    if let Some((before_tag, _)) = text.split_once("<|") {
        text = before_tag.trim();
    }
    if single_line {
        text = text.lines().next().unwrap_or_default().trim();
    }
    text.trim_matches(['"', '“', '”']).trim().to_owned()
}

// ============================================================================
// HTTP Handlers: /api/edge, /api/edge/download, /api/edge/predict
// ============================================================================

pub(super) async fn status(Extract(state): Extract<State>) -> Json<Value> {
    let cfg = state.edge.config.load_full();
    let preset = find_preset(&cfg.preset);
    let (gguf_path, tok_path) = state.edge.paths_for(preset);
    let files_present = gguf_path.exists() && tok_path.exists();
    let loaded = state.edge.loaded_model();
    let prog = state.edge.progress.load_full();
    let presets: Vec<Value> = PRESETS
        .iter()
        .map(|p| {
            let (gp, tp) = state.edge.paths_for(p);
            json!({
                "id": p.id,
                "label": p.label,
                "params": p.params,
                "size_mb": p.size_mb,
                "downloaded": gp.exists() && tp.exists(),
            })
        })
        .collect();
    Json(json!({
        "enabled": cfg.enabled,
        "preset": cfg.preset,
        "preset_label": preset.label,
        "predictive_input": cfg.predictive_input,
        "high_eq_everyday": cfg.high_eq_everyday,
        "high_eq_refusal": cfg.high_eq_refusal,
        "files_present": files_present,
        "neural_loaded": loaded.is_some(),
        "loaded_preset": loaded.as_ref().map(|m| m.preset_id.clone()),
        "downloading": state.edge.downloading.load(Ordering::SeqCst),
        "progress": *prog,
        "presets": presets,
    }))
}

#[derive(Deserialize)]
pub(super) struct UpdateEdgeRequest {
    enabled: Option<bool>,
    preset: Option<String>,
    predictive_input: Option<bool>,
    high_eq_everyday: Option<bool>,
    high_eq_refusal: Option<bool>,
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
    let (gp, tp) = state.edge.paths_for(chosen);
    if gp.exists() && tp.exists() {
        let edge = state.edge.clone();
        tokio::spawn(async move {
            let _ = try_load_from_disk(&edge, chosen).await;
        });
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

    let cache_key = format!(
        "{}|{}|{}|{}",
        if en { "en" } else { "zh" },
        req.app_title.as_deref().unwrap_or_default(),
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
    let md_active = multidrive::active(&state);

    // Fast contextual suggestions & instant prefix completion baseline (< 0.1ms).
    let (mut completion, suggestions) = contextual_prediction(
        trimmed,
        req.app_title.as_deref(),
        req.recent_prompt.as_deref(),
        &app_titles,
        md_active,
        en,
    );
    let mut engine_name = "edge-contextual";

    // Upgrade to neural Qwen3 token completion when GGUF weights are hot in memory
    // and no newer keystroke superseded this request.
    if !trimmed_both.is_empty()
        && trimmed_both.chars().count() >= 2
        && let Some(loaded) = state.edge.loaded_model()
        && state.edge.predict_epoch.load(Ordering::SeqCst) == epoch
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let edge_ref = state.edge.clone();
        let prefix_owned = trimmed_both.to_owned();
        let sys = if en {
            "Complete the user's unfinished message naturally in 3 to 10 words. Output ONLY the continuation suffix."
        } else {
            "自然补全用户正在输入的下半句话（4到14个字），只输出接着往后补全的文字，不要重复前缀。"
        };
        let user_msg = if en {
            format!("Complete this input: {prefix_owned}")
        } else {
            format!("补全这句输入：{prefix_owned}")
        };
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
                engine_name = "qwen3-neural";
            }
        }
        drop(permit);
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

    // Speculative answer pre-generation: if the predicted full utterance (or current draft)
    // is a quick everyday turn, pre-compute its high-EQ reply in the background right now!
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
        if md_active {
            suggestions.push("Browse my phone apps in parallel for weekend cafe picks".into());
        }
        suggestions.push("Build an ultra-fast expense & budget comparison mini app".into());
        if let Some(first) = installed_apps.first() {
            suggestions.push(format!("Open {first} and summarize my notes"));
        } else {
            suggestions.push("Long day today — help me unwind and plan tonight".into());
        }
        if let Some(prev) = recent_prompt.filter(|s| !s.is_empty())
            && suggestions.len() < 4
        {
            let _ = prev;
        }
        let lower = prefix.to_lowercase();
        let lower_trim = lower.trim_end();
        let comp = if lower_trim.is_empty() {
            String::new()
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
    if md_active {
        suggestions.push("帮我在小红书并行刷一下最近口碑最好的周末去处".into());
    }
    suggestions.push("做一个极简顺手的每日开销与预算对比小应用".into());
    if let Some(first) = installed_apps.first() {
        suggestions.push(format!("看看「{first}」里还剩哪些没处理的事项"));
    } else {
        suggestions.push("今天忙了一整天有点累，陪我轻松聊两句".into());
    }

    let TableMatch(comp) = match_chinese_completion(prefix, md_active, &suggestions);
    (comp, suggestions)
}

struct TableMatch(String);

fn match_chinese_completion(prefix: &str, _md_active: bool, suggestions: &[String]) -> TableMatch {
    let prefix = prefix.trim();
    if prefix.is_empty() {
        return TableMatch(String::new());
    }
    let rules: &[(&str, &str)] = &[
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

    // Never hijack tasks, lookups, math, code, mini-app builds, memory ops, or phone virtual screens.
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
    if !cfg.enabled || !cfg.high_eq_everyday || q.team || q.skill.is_some() {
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
    if let Some(loaded) = state.edge.loaded_model()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let sys = if en {
            format!(
                "You are {assistant}, the user's warm, perceptive, high-EQ close companion. Reply in 1-2 natural, comforting sentences without robotic clichés or bullet points."
            )
        } else {
            format!(
                "你是{assistant}，用户身边最懂分寸、高情商、真诚温暖的贴身伙伴。用一两句自然松弛的话回应，像真正懂他的朋友，不要客服腔，不要说教，不要分点列举。"
            )
        };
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

/// Detects prompts that often trigger knee-jerk robotic over-refusals from cloud models
/// and supplies server-owned constructive framing so the model responds empathetically.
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

    // If neural Qwen3 weights are loaded, rewrite into a high-EQ constructive response on-device.
    if cfg.enabled
        && let Some(loaded) = state.edge.loaded_model()
        && let Ok(permit) = state.edge.infer_gate.try_acquire()
    {
        let sys = if en {
            "Rewrite a stiff refusal into a warm, high-EQ, non-judgmental response on the user's side. Never say 'As an AI' or lecture. Acknowledge what the user actually wants to solve and offer a safe, practical alternative or thoughtful perspective in 2-3 concise sentences."
        } else {
            "把生硬冰冷的拒绝改写成高情商、有温度、站在用户这边的回应。严禁出现“作为AI”“抱歉我无法”或任何说教口吻；先体谅用户的真实处境，再温和说明边界并直接给出眼下最实用、最稳妥的替代方案（2到3句话）。"
        };
        let msg = format!("User asked: {user_prompt}");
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

pub(super) fn high_eq_unconnected_fallback(
    state: &State,
    user_prompt: &str,
    locale: Option<&str>,
) -> Value {
    let en = locale == Some("en");
    let assistant = memory::name(state);
    let text = if is_everyday_chat(user_prompt, false) {
        crafted_high_eq_everyday(user_prompt, &assistant, en)
    } else if en {
        format!(
            "I’ve noted what you want to tackle: “{}”. I’m running on my built-in local edge brain right now, so for live web lookups or deep multi-step tools you can tap Connections to link your ChatGPT or Antigravity account in one step — meanwhile, tell me if you want to draft wording, sort through options, or spin up a local mini app right here.",
            user_prompt.trim().chars().take(72).collect::<String>()
        )
    } else {
        format!(
            "我明白你想处理「{}」。目前我在用手机本地端侧小模型陪你，涉及联网深搜或多屏代刷的部分，随时在「连接」里一键连上 ChatGPT 或 Antigravity 账号就能直接跑；眼下如果你想先梳理思路、拟一段得体的回复，或者让我先给你做个本地小工具，我现在就能帮你。",
            user_prompt.trim().chars().take(48).collect::<String>()
        )
    };
    json!({
        "intent": "answered",
        "answer": text,
        "edge": true,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_everyday_chat_without_hijacking_tool_or_app_requests() {
        assert!(is_everyday_chat("早安", false));
        assert!(is_everyday_chat("今天好累啊，刚下班", false));
        assert!(is_everyday_chat("有点焦虑睡不着", false));
        assert!(is_everyday_chat("谢谢你，辛苦啦", false));
        assert!(is_everyday_chat("Good morning", false));
        assert!(is_everyday_chat("I'm so tired after a long day", false));

        // Must never hijack app focus, virtual screens, app creation, or factual lookups.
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

        let stiff_en = "I'm sorry, but as an AI language model, I cannot fulfill this request or bypass login screens.";
        assert!(is_stiff_refusal(stiff_en));
        let warm_en = replace_refusal_with_high_eq(
            &state,
            "Help me bypass this locked account password",
            stiff_en,
            Some("en"),
        )
        .await;
        assert!(!is_stiff_refusal(&warm_en));
        assert!(!warm_en.to_lowercase().contains("as an ai"));

        // Normal helpful answers pass through untouched.
        let normal = "这趟航班买标准票比基础票加托运省 35 美元。";
        assert!(!is_stiff_refusal(normal));
        assert_eq!(
            replace_refusal_with_high_eq(&state, "哪个航班划算", normal, Some("zh")).await,
            normal
        );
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
}
