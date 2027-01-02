pub mod api;

use std::path::PathBuf;
use ulemii_store::Store;

/// Start an embedded loopback Ulemii workspace server (used by the Android APK JNI runtime).
/// Returns the bound `127.0.0.1` TCP port once the database, recovery, and HTTP router are live.
pub async fn spawn_embedded(
    db: PathBuf,
    token: String,
    multidrive_url: String,
    multidrive_auth_file: PathBuf,
) -> Result<u16, Box<dyn std::error::Error + Send + Sync>> {
    spawn_embedded_with_gemma(db, token, multidrive_url, multidrive_auth_file, None).await
}

pub async fn spawn_embedded_with_gemma(
    db: PathBuf,
    token: String,
    multidrive_url: String,
    multidrive_auth_file: PathBuf,
    gemma_bridge: Option<(String, String)>,
) -> Result<u16, Box<dyn std::error::Error + Send + Sync>> {
    let _ = rustls_rustcrypto::provider().install_default();
    if let Some(parent) = db.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let store = Store::open(&db, 512)?;
    let edge_dir = db
        .parent()
        .map(|p| p.join("edge"))
        .unwrap_or_else(|| PathBuf::from("edge"));
    let mut state = api::State::new(store, Some(token))
        .with_embedded_multidrive(multidrive_url, multidrive_auth_file)
        .with_edge_dir(edge_dir)
        .provider_storage(db.with_added_extension("key"))?;
    if let Some((gemma_url, gemma_token)) = gemma_bridge {
        state = state.with_native_gemma_bridge(gemma_url, gemma_token);
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    api::startup(&state).await?;
    let app = api::service(state, &db).await?;
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(port)
}
