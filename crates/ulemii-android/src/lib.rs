use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::jint,
};
use multidrive_core::AuthStore;
use multidrive_fleet::FleetOrchestrator;
use multidrive_scrcpy::AdbClient;
use multidrive_skydive::LaneConfig;
use serde::Deserialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use tokio::runtime::{Builder, Runtime};

pub struct EmbeddedHandle {
    runtime: Runtime,
    fleet: Arc<FleetOrchestrator>,
    ulemii_port: u16,
}

impl EmbeddedHandle {
    pub fn ulemii_port(&self) -> u16 {
        self.ulemii_port
    }

    pub fn sync_apps_json(&self, raw_json: &str) {
        #[derive(Deserialize)]
        struct Entry {
            package: String,
            #[serde(default)]
            label: Option<String>,
        }
        if let Ok(entries) = serde_json::from_str::<Vec<Entry>>(raw_json) {
            let apps = entries
                .into_iter()
                .map(|e| (e.package, e.label.filter(|s| !s.trim().is_empty())))
                .collect();
            self.fleet.set_host_apps(apps);
        }
    }

    pub fn connect_local_adb(&self, port: u16) {
        if port == 0 {
            return;
        }
        let fleet = self.fleet.clone();
        self.runtime.spawn(async move {
            let addr = format!("127.0.0.1:{port}");
            let _ = fleet.connect_device(&addr).await;
        });
    }
}

static INSTANCE: OnceLock<Arc<EmbeddedHandle>> = OnceLock::new();
static INIT_LOCK: Mutex<()> = Mutex::new(());

pub fn start_embedded_services(
    data_dir: PathBuf,
    token: String,
) -> Result<Arc<EmbeddedHandle>, Box<dyn std::error::Error + Send + Sync>> {
    start_embedded_services_with_gemma(data_dir, token, None)
}

pub fn start_embedded_services_with_gemma(
    data_dir: PathBuf,
    token: String,
    gemma_bridge: Option<(String, String)>,
) -> Result<Arc<EmbeddedHandle>, Box<dyn std::error::Error + Send + Sync>> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    std::fs::create_dir_all(&data_dir)?;
    let runtime = Builder::new_multi_thread()
        .worker_threads(4)
        .thread_name("ulemii-embedded")
        .enable_all()
        .build()?;
    let (fleet, ulemii_port) = runtime.block_on(async {
        let auth_path = data_dir.join("multidrive-auth.json");
        let auth_store = AuthStore::new(Some(auth_path.clone()))?;
        let adb = AdbClient::with_data_dir(data_dir.join("multidrive"));
        let fleet = FleetOrchestrator::with_adb(auth_store, LaneConfig::default(), adb);
        let fleet_listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let fleet_port = fleet_listener.local_addr()?.port();
        let fleet_router = multidrive_fleet::router(fleet.clone());
        tokio::spawn(async move {
            let _ = axum::serve(fleet_listener, fleet_router).await;
        });
        let ulemii_port = ulemii_server::spawn_embedded_with_gemma(
            data_dir.join("workspace.redb"),
            token,
            format!("http://127.0.0.1:{fleet_port}"),
            auth_path,
            gemma_bridge,
        )
        .await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>((fleet, ulemii_port))
    })?;
    Ok(Arc::new(EmbeddedHandle {
        runtime,
        fleet,
        ulemii_port,
    }))
}

fn ensure_global(
    data_dir: PathBuf,
    token: String,
    gemma_bridge: Option<(String, String)>,
) -> Result<Arc<EmbeddedHandle>, Box<dyn std::error::Error + Send + Sync>> {
    if let Some(existing) = INSTANCE.get() {
        return Ok(existing.clone());
    }
    let _guard = INIT_LOCK
        .lock()
        .map_err(|_| "embedded init lock poisoned")?;
    if let Some(existing) = INSTANCE.get() {
        return Ok(existing.clone());
    }
    let started = start_embedded_services_with_gemma(data_dir, token, gemma_bridge)?;
    let _ = INSTANCE.set(started.clone());
    Ok(started)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ulemii_android_EmbeddedRuntime_nativeStart(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    token: JString,
    gemma_url: JString,
) -> jint {
    let Ok(dir_str) = env.get_string(&data_dir) else {
        return -1;
    };
    let Ok(token_str) = env.get_string(&token) else {
        return -1;
    };
    let dir: String = dir_str.into();
    let tok: String = token_str.into();
    if dir.trim().is_empty() || tok.trim().is_empty() {
        return -1;
    }
    let gemma = (!gemma_url.is_null())
        .then(|| env.get_string(&gemma_url).ok())
        .flatten()
        .map(String::from)
        .filter(|u| !u.trim().is_empty())
        .map(|url| (url, tok.clone()));
    match ensure_global(PathBuf::from(dir), tok, gemma) {
        Ok(handle) => jint::from(handle.ulemii_port()),
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ulemii_android_EmbeddedRuntime_nativeSyncApps(
    mut env: JNIEnv,
    _class: JClass,
    apps_json: JString,
) {
    let Some(handle) = INSTANCE.get() else {
        return;
    };
    if let Ok(raw) = env.get_string(&apps_json) {
        let json_text: String = raw.into();
        handle.sync_apps_json(&json_text);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ulemii_android_EmbeddedRuntime_nativeConnectAdb(
    _env: JNIEnv,
    _class: JClass,
    port: jint,
) {
    let Some(handle) = INSTANCE.get() else {
        return;
    };
    if let Ok(port_u16) = u16::try_from(port) {
        handle.connect_local_adb(port_u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boots_embedded_ulemii_and_multidrive_with_host_app_sync() {
        let dir = tempfile::tempdir().expect("tempdir");
        let token = "ua_0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let handle =
            start_embedded_services(dir.path().to_path_buf(), token.into()).expect("boot embedded");
        handle.sync_apps_json(
            r#"[{"package":"com.xingin.xhs","label":"小红书"},{"package":"tv.danmaku.bili","label":"哔哩哔哩"}]"#,
        );
        let port = handle.ulemii_port();
        assert!(port > 0);
        handle.runtime.block_on(async {
            let client = reqwest::Client::new();
            let md: serde_json::Value = client
                .get(format!("http://127.0.0.1:{port}/api/multidrive"))
                .basic_auth("stone", Some(token))
                .send()
                .await
                .expect("query multidrive status")
                .json()
                .await
                .expect("json");
            assert_eq!(md["configured"], true);
            assert_eq!(md["enabled"], true);
            assert_eq!(md["healthy"], true);
            assert_eq!(md["local_control"], true);
            assert!(md["apps_count"].as_u64().unwrap_or(0) >= 2);
        });
    }
}
