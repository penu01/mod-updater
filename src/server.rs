use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

use crate::extractor::{extract_def_scs, resolve_default_extractor_dir};
use crate::game_version::fetch_latest_ets2_version;
use crate::local_mods::validate_local_repo_path;
use crate::models::LaunchScsResponse;
use crate::updater::{apply_updates, preview_updates};
use crate::uploader::{
    detect_preview_image, detect_scs_uploader_path, launch_scs_uploader, prepare_upload_plan,
    run_steamcmd_uploads, validate_executable_path, validate_steam_login,
};
use crate::{fetch_workshop_mods, generate_report, ReportRequest};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const APP_JS: &str = include_str!("../ui/app.js");

pub fn detect_default_local_repo_path() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    let candidate = PathBuf::from(profile)
        .join("Documents")
        .join("GitHub")
        .join("ETS2-ATS-XP-Mods");
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub client: Client,
    pub default_steam_user: String,
    pub default_local_repo: Option<PathBuf>,
    pub default_ids: Vec<String>,
    pub default_game_dir: PathBuf,
    pub default_extractor_dir: Option<PathBuf>,
    pub default_scs_uploader_path: Option<PathBuf>,
    pub default_steamcmd_path: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConfigResponse {
    pub steam_user: String,
    pub local_repo: Option<String>,
    pub ids: Vec<String>,
    pub game_dir: String,
    pub extractor_dir: Option<String>,
    pub scs_uploader_path: Option<String>,
    pub steamcmd_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub steam_user: Option<String>,
    pub local_repo: Option<String>,
    pub ids: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ExtractRequest {
    pub game_dir: Option<String>,
    pub extractor_dir: Option<String>,
    pub local_repo: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct DiffRequest {
    pub local_repo: Option<String>,
    pub extractor_dir: Option<String>,
    pub target_version: Option<String>,
    pub mods: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct UpdateRequest {
    pub local_repo: Option<String>,
    pub extractor_dir: Option<String>,
    pub target_version: Option<String>,
    pub mods: Option<Vec<String>>,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Deserialize, Default)]
pub struct UploadPreviewRequest {
    pub steam_user: Option<String>,
    pub local_repo: Option<String>,
    pub ids: Option<Vec<String>>,
    pub target_version: Option<String>,
    pub changenote: Option<String>,
    pub mods: Option<Vec<String>>,
    pub steamcmd_path: Option<String>,
    pub scs_uploader_path: Option<String>,
    pub include_preview: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
pub struct UploadSteamCmdRequest {
    pub steam_user: Option<String>,
    pub steam_login: Option<String>,
    pub local_repo: Option<String>,
    pub ids: Option<Vec<String>>,
    pub target_version: Option<String>,
    pub changenote: Option<String>,
    pub mods: Option<Vec<String>>,
    pub steamcmd_path: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    pub include_preview: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewImageQuery {
    pub folder: String,
    pub local_repo: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct LaunchScsRequest {
    pub scs_uploader_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
}

pub fn resolve_default_local_repo(explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path);
    }
    detect_default_local_repo_path()
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_styles))
        .route("/app.js", get(serve_app_js))
        .route("/api/health", get(api_health))
        .route("/api/config", get(api_config))
        .route("/api/report", get(api_report))
        .route("/api/extract", post(api_extract))
        .route("/api/diff", post(api_diff))
        .route("/api/update", post(api_update))
        .route("/api/upload/preview", post(api_upload_preview))
        .route("/api/upload/steamcmd", post(api_upload_steamcmd))
        .route("/api/upload/launch-scs", post(api_upload_launch_scs))
        .route("/api/preview-image", get(api_preview_image))
        .with_state(state)
}

async fn serve_index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        INDEX_HTML,
    )
}

async fn serve_styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLES_CSS,
    )
}

async fn serve_app_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
}

async fn api_health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

async fn api_config(State(state): State<Arc<AppState>>) -> Json<ConfigResponse> {
    Json(ConfigResponse {
        steam_user: state.default_steam_user.clone(),
        local_repo: state
            .default_local_repo
            .as_ref()
            .map(|p| p.display().to_string()),
        ids: state.default_ids.clone(),
        game_dir: state.default_game_dir.display().to_string(),
        extractor_dir: state
            .default_extractor_dir
            .as_ref()
            .map(|p| p.display().to_string()),
        scs_uploader_path: state
            .default_scs_uploader_path
            .as_ref()
            .map(|p| p.display().to_string()),
        steamcmd_path: state
            .default_steamcmd_path
            .as_ref()
            .map(|p| p.display().to_string()),
    })
}

fn bad_request(msg: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: msg.into() }),
    )
        .into_response()
}

fn internal_error(err: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponse {
            error: format!("{err:#}"),
        }),
    )
        .into_response()
}

fn non_empty_path(raw: Option<String>) -> Option<PathBuf> {
    raw.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

async fn api_report(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ReportQuery>,
) -> Response {
    let steam_user = query
        .steam_user
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| state.default_steam_user.clone());

    let local_repo = match query.local_repo {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        }
        None => state.default_local_repo.clone(),
    };

    let ids = match query.ids {
        Some(raw) => {
            let parsed: Vec<String> = raw
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if parsed.is_empty() {
                None
            } else {
                Some(parsed)
            }
        }
        None => {
            if state.default_ids.is_empty() {
                None
            } else {
                Some(state.default_ids.clone())
            }
        }
    };

    if let Some(ref repo_path) = local_repo {
        if let Err(err) = validate_local_repo_path(repo_path) {
            return bad_request(format!("{err:#}"));
        }
    }

    let req = ReportRequest {
        steam_user,
        ids,
        local_repo,
    };

    match generate_report(&state.client, req).await {
        Ok(report) => Json(report).into_response(),
        Err(err) => internal_error(err),
    }
}

async fn api_extract(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ExtractRequest>,
) -> Response {
    let game_dir = non_empty_path(payload.game_dir).unwrap_or_else(|| state.default_game_dir.clone());
    let local_repo = non_empty_path(payload.local_repo).or_else(|| state.default_local_repo.clone());
    let extractor_dir = non_empty_path(payload.extractor_dir)
        .or_else(|| state.default_extractor_dir.clone())
        .or_else(|| resolve_default_extractor_dir(None, local_repo.as_deref()));

    let Some(extractor_dir) = extractor_dir else {
        return bad_request("extractor_dir or local_repo must be provided");
    };

    if let Err(err) = validate_local_repo_path(&game_dir) {
        return bad_request(format!("Invalid game_dir: {err:#}"));
    }
    if let Err(err) = validate_local_repo_path(&extractor_dir) {
        return bad_request(format!("Invalid extractor_dir: {err:#}"));
    }

    match tokio::task::spawn_blocking(move || extract_def_scs(&game_dir, &extractor_dir)).await {
        Ok(Ok(res)) => Json(res).into_response(),
        Ok(Err(err)) => internal_error(err),
        Err(join_err) => internal_error(anyhow::anyhow!("Extraction task failed: {join_err}")),
    }
}

async fn resolve_target_version(client: &Client, explicit: Option<String>) -> Result<String> {
    if let Some(v) = explicit.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        return Ok(v);
    }
    let gv = fetch_latest_ets2_version(client).await?;
    Ok(gv.raw)
}

async fn api_diff(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<DiffRequest>,
) -> Response {
    let Some(local_repo) =
        non_empty_path(payload.local_repo).or_else(|| state.default_local_repo.clone())
    else {
        return bad_request("local_repo must be provided");
    };
    if let Err(err) = validate_local_repo_path(&local_repo) {
        return bad_request(format!("Invalid local_repo: {err:#}"));
    }

    let Some(extractor_dir) = non_empty_path(payload.extractor_dir)
        .or_else(|| state.default_extractor_dir.clone())
        .or_else(|| resolve_default_extractor_dir(None, Some(&local_repo)))
    else {
        return bad_request("extractor_dir must be provided");
    };
    if let Err(err) = validate_local_repo_path(&extractor_dir) {
        return bad_request(format!("Invalid extractor_dir: {err:#}"));
    }

    let target_version = match resolve_target_version(&state.client, payload.target_version).await {
        Ok(v) => v,
        Err(err) => return internal_error(err),
    };

    let vanilla_economy = extractor_dir.join("def").join("economy_data.sii");
    let mods = payload.mods;

    match tokio::task::spawn_blocking(move || {
        preview_updates(&vanilla_economy, &local_repo, &target_version, mods.as_deref())
    })
    .await
    {
        Ok(Ok(preview)) => Json(preview).into_response(),
        Ok(Err(err)) => internal_error(err),
        Err(join_err) => internal_error(anyhow::anyhow!("Diff task failed: {join_err}")),
    }
}

async fn api_update(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateRequest>,
) -> Response {
    let Some(local_repo) =
        non_empty_path(payload.local_repo).or_else(|| state.default_local_repo.clone())
    else {
        return bad_request("local_repo must be provided");
    };
    if let Err(err) = validate_local_repo_path(&local_repo) {
        return bad_request(format!("Invalid local_repo: {err:#}"));
    }

    let Some(extractor_dir) = non_empty_path(payload.extractor_dir)
        .or_else(|| state.default_extractor_dir.clone())
        .or_else(|| resolve_default_extractor_dir(None, Some(&local_repo)))
    else {
        return bad_request("extractor_dir must be provided");
    };
    if let Err(err) = validate_local_repo_path(&extractor_dir) {
        return bad_request(format!("Invalid extractor_dir: {err:#}"));
    }

    let target_version = match resolve_target_version(&state.client, payload.target_version).await {
        Ok(v) => v,
        Err(err) => return internal_error(err),
    };

    let vanilla_economy = extractor_dir.join("def").join("economy_data.sii");
    let mods = payload.mods;
    let dry_run = payload.dry_run;

    match tokio::task::spawn_blocking(move || {
        apply_updates(
            &vanilla_economy,
            &local_repo,
            &target_version,
            mods.as_deref(),
            dry_run,
        )
    })
    .await
    {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(err)) => internal_error(err),
        Err(join_err) => internal_error(anyhow::anyhow!("Update task failed: {join_err}")),
    }
}

async fn api_upload_preview(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UploadPreviewRequest>,
) -> Response {
    let Some(local_repo) =
        non_empty_path(payload.local_repo).or_else(|| state.default_local_repo.clone())
    else {
        return bad_request("local_repo must be provided");
    };
    if let Err(err) = validate_local_repo_path(&local_repo) {
        return bad_request(format!("Invalid local_repo: {err:#}"));
    }

    let explicit_steamcmd = non_empty_path(payload.steamcmd_path);
    if let Some(ref p) = explicit_steamcmd {
        if let Err(err) = validate_executable_path(p, "steamcmd_path") {
            return bad_request(format!("{err:#}"));
        }
    }
    let explicit_scs = non_empty_path(payload.scs_uploader_path);
    if let Some(ref p) = explicit_scs {
        if let Err(err) = validate_executable_path(p, "scs_uploader_path") {
            return bad_request(format!("{err:#}"));
        }
    }

    let steam_user = payload
        .steam_user
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| state.default_steam_user.clone());

    let ids = payload.ids.or_else(|| {
        if state.default_ids.is_empty() {
            None
        } else {
            Some(state.default_ids.clone())
        }
    });

    let target_version = match resolve_target_version(&state.client, payload.target_version).await {
        Ok(v) => v,
        Err(err) => return internal_error(err),
    };

    let workshop_mods = match fetch_workshop_mods(&state.client, &steam_user, ids).await {
        Ok((mods, _)) => mods,
        Err(err) => return internal_error(err),
    };

    let effective_steamcmd = explicit_steamcmd.or_else(|| state.default_steamcmd_path.clone());
    let effective_scs = explicit_scs.or_else(|| state.default_scs_uploader_path.clone());
    let changenote = payload.changenote;
    let mods = payload.mods;
    let include_preview = payload.include_preview.unwrap_or(true);

    match tokio::task::spawn_blocking(move || {
        prepare_upload_plan(
            &workshop_mods,
            &local_repo,
            &steam_user,
            &target_version,
            changenote.as_deref(),
            mods.as_deref(),
            effective_steamcmd.as_deref(),
            effective_scs.as_deref(),
            include_preview,
        )
    })
    .await
    {
        Ok(Ok(preview)) => Json(preview).into_response(),
        Ok(Err(err)) => internal_error(err),
        Err(join_err) => internal_error(anyhow::anyhow!("Upload preview task failed: {join_err}")),
    }
}

async fn api_upload_steamcmd(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UploadSteamCmdRequest>,
) -> Response {
    let Some(local_repo) =
        non_empty_path(payload.local_repo).or_else(|| state.default_local_repo.clone())
    else {
        return bad_request("local_repo must be provided");
    };
    if let Err(err) = validate_local_repo_path(&local_repo) {
        return bad_request(format!("Invalid local_repo: {err:#}"));
    }

    let steam_user = payload
        .steam_user
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| state.default_steam_user.clone());

    let steam_login = payload
        .steam_login
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| steam_user.clone());

    if let Err(err) = validate_steam_login(&steam_login) {
        return bad_request(format!("{err:#}"));
    }

    let explicit_steamcmd = non_empty_path(payload.steamcmd_path);
    if let Some(ref p) = explicit_steamcmd {
        if let Err(err) = validate_executable_path(p, "steamcmd_path") {
            return bad_request(format!("{err:#}"));
        }
    }

    let effective_steamcmd = explicit_steamcmd.or_else(|| state.default_steamcmd_path.clone());
    if !payload.dry_run {
        let Some(ref exe) = effective_steamcmd else {
            return bad_request(
                "steamcmd.exe not found. Configure a valid steamcmd_path or use Launch SCS Uploader.",
            );
        };
        if let Err(err) = validate_executable_path(exe, "steamcmd_path") {
            return bad_request(format!("{err:#}"));
        }
    }

    let ids = payload.ids.or_else(|| {
        if state.default_ids.is_empty() {
            None
        } else {
            Some(state.default_ids.clone())
        }
    });

    let target_version = match resolve_target_version(&state.client, payload.target_version).await {
        Ok(v) => v,
        Err(err) => return internal_error(err),
    };

    let workshop_mods = match fetch_workshop_mods(&state.client, &steam_user, ids).await {
        Ok((mods, _)) => mods,
        Err(err) => return internal_error(err),
    };

    let changenote = payload.changenote;
    let mods = payload.mods;
    let dry_run = payload.dry_run;
    let include_preview = payload.include_preview.unwrap_or(true);
    let scs_path = state.default_scs_uploader_path.clone();

    match tokio::task::spawn_blocking(move || {
        let preview = prepare_upload_plan(
            &workshop_mods,
            &local_repo,
            &steam_user,
            &target_version,
            changenote.as_deref(),
            mods.as_deref(),
            effective_steamcmd.as_deref(),
            scs_path.as_deref(),
            include_preview,
        )?;
        run_steamcmd_uploads(&preview, &steam_login, effective_steamcmd.as_deref(), dry_run)
    })
    .await
    {
        Ok(Ok(result)) => Json(result).into_response(),
        Ok(Err(err)) => internal_error(err),
        Err(join_err) => internal_error(anyhow::anyhow!("SteamCMD upload task failed: {join_err}")),
    }
}

async fn api_upload_launch_scs(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LaunchScsRequest>,
) -> Response {
    let candidate = non_empty_path(payload.scs_uploader_path)
        .or_else(|| state.default_scs_uploader_path.clone())
        .or_else(|| detect_scs_uploader_path(None));

    let Some(path) = candidate else {
        return bad_request("SCS Workshop Uploader (mod_tools.exe) not found.");
    };

    if let Err(err) = validate_executable_path(&path, "scs_uploader_path") {
        return bad_request(format!("{err:#}"));
    }

    match launch_scs_uploader(&path) {
        Ok(()) => Json(LaunchScsResponse {
            launched: true,
            path: path.display().to_string(),
        })
        .into_response(),
        Err(err) => internal_error(err),
    }
}

async fn api_preview_image(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PreviewImageQuery>,
) -> Response {
    let folder = query.folder.trim();
    if folder.is_empty()
        || !folder
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return bad_request("Invalid folder name: only ASCII letters, digits, '_' and '-' allowed");
    }

    let Some(local_repo) =
        non_empty_path(query.local_repo).or_else(|| state.default_local_repo.clone())
    else {
        return bad_request("local_repo must be provided");
    };
    if let Err(err) = validate_local_repo_path(&local_repo) {
        return bad_request(format!("Invalid local_repo: {err:#}"));
    }

    let Some(img_path) = detect_preview_image(&local_repo, folder) else {
        return (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: format!("Preview image not found for {folder}"),
            }),
        )
            .into_response();
    };

    let content_type = match img_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        _ => "image/jpeg",
    };

    let path_for_err = img_path.clone();
    match tokio::task::spawn_blocking(move || std::fs::read(&img_path)).await {
        Ok(Ok(bytes)) => ([(header::CONTENT_TYPE, content_type)], bytes).into_response(),
        Ok(Err(err)) => internal_error(anyhow::anyhow!(
            "Failed to read preview image {}: {err}",
            path_for_err.display()
        )),
        Err(join_err) => internal_error(anyhow::anyhow!("Preview read task failed: {join_err}")),
    }
}

pub async fn run_server(state: AppState, port: u16, open_browser: bool) -> Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("Failed to bind web UI server on http://{addr}"))?;
    let local_addr = listener.local_addr()?;
    let url = format!("http://{local_addr}");

    println!("============================================================");
    println!("  ETS2 Mod Updater Web UI");
    println!("  URL        : {url}");
    println!("  Steam User : {}", state.default_steam_user);
    if let Some(ref repo) = state.default_local_repo {
        println!("  Local Repo : {}", repo.display());
    }
    println!("  Game Dir   : {}", state.default_game_dir.display());
    println!("  Press Ctrl+C to stop.");
    println!("============================================================");

    if open_browser {
        open_in_browser(&url);
    }

    let router = build_router(Arc::new(state));
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("Web UI server error")?;

    Ok(())
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        if let Err(err) = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
        {
            eprintln!("Warning: Could not open browser automatically: {err}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extractor::DEFAULT_GAME_DIR;

    async fn spawn_test_server() -> (String, tokio::task::JoinHandle<()>) {
        let state = Arc::new(AppState {
            client: Client::new(),
            default_steam_user: "penu01".to_string(),
            default_local_repo: Some(PathBuf::from(r"C:\mods\test-repo")),
            default_ids: vec!["2933707467".to_string()],
            default_game_dir: PathBuf::from(DEFAULT_GAME_DIR),
            default_extractor_dir: Some(PathBuf::from(r"C:\mods\test-repo\extractor")),
            default_scs_uploader_path: Some(PathBuf::from(r"C:\scs\mod_tools.exe")),
            default_steamcmd_path: None,
        });
        let router = build_router(state);
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        let addr = listener.local_addr().expect("local addr");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        (format!("http://{addr}"), handle)
    }

    #[tokio::test]
    async fn serves_health_config_and_static_assets() {
        let (base_url, handle) = spawn_test_server().await;
        let client = Client::new();

        // /api/health
        let health_resp = client
            .get(format!("{base_url}/api/health"))
            .send()
            .await
            .expect("GET /api/health");
        assert_eq!(health_resp.status(), StatusCode::OK);
        let health: HealthResponse = health_resp.json().await.expect("parse health json");
        assert_eq!(health.status, "ok");

        // /api/config
        let config_resp = client
            .get(format!("{base_url}/api/config"))
            .send()
            .await
            .expect("GET /api/config");
        assert_eq!(config_resp.status(), StatusCode::OK);
        let config: ConfigResponse = config_resp.json().await.expect("parse config json");
        assert_eq!(config.steam_user, "penu01");
        assert_eq!(config.local_repo.as_deref(), Some(r"C:\mods\test-repo"));
        assert_eq!(config.ids, vec!["2933707467"]);
        assert_eq!(config.game_dir, DEFAULT_GAME_DIR);
        assert_eq!(
            config.extractor_dir.as_deref(),
            Some(r"C:\mods\test-repo\extractor")
        );
        assert_eq!(
            config.scs_uploader_path.as_deref(),
            Some(r"C:\scs\mod_tools.exe")
        );
        assert!(config.steamcmd_path.is_none());

        // Static assets
        let index_resp = client
            .get(format!("{base_url}/"))
            .send()
            .await
            .expect("GET /");
        assert_eq!(index_resp.status(), StatusCode::OK);
        assert!(index_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .contains("text/html"));
        let html = index_resp.text().await.expect("index text");
        assert!(!html.is_empty());

        let css_resp = client
            .get(format!("{base_url}/styles.css"))
            .send()
            .await
            .expect("GET /styles.css");
        assert_eq!(css_resp.status(), StatusCode::OK);
        assert!(css_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .contains("text/css"));

        let js_resp = client
            .get(format!("{base_url}/app.js"))
            .send()
            .await
            .expect("GET /app.js");
        assert_eq!(js_resp.status(), StatusCode::OK);
        assert!(js_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .contains("application/javascript"));

        handle.abort();
    }

    #[tokio::test]
    async fn api_report_and_stage2_endpoints_reject_unc_with_400() {
        let (base_url, handle) = spawn_test_server().await;
        let client = Client::new();

        // /api/report UNC
        let unc_resp = client
            .get(format!("{base_url}/api/report"))
            .query(&[("local_repo", r"\\evil-host\share\mods")])
            .send()
            .await
            .expect("GET /api/report UNC");
        assert_eq!(unc_resp.status(), StatusCode::BAD_REQUEST);
        let err_body: ErrorResponse = unc_resp.json().await.expect("error json");
        assert!(err_body.error.contains("UNC"));

        // /api/extract UNC
        let ext_resp = client
            .post(format!("{base_url}/api/extract"))
            .json(&serde_json::json!({
                "game_dir": r"\\evil-host\share\ets2",
                "extractor_dir": r"\\evil-host\share\ext"
            }))
            .send()
            .await
            .expect("POST /api/extract UNC");
        assert_eq!(ext_resp.status(), StatusCode::BAD_REQUEST);

        // /api/diff UNC
        let diff_resp = client
            .post(format!("{base_url}/api/diff"))
            .json(&serde_json::json!({
                "local_repo": r"\\evil-host\share\mods",
                "target_version": "1.62.4.2s"
            }))
            .send()
            .await
            .expect("POST /api/diff UNC");
        assert_eq!(diff_resp.status(), StatusCode::BAD_REQUEST);

        // /api/update UNC
        let upd_resp = client
            .post(format!("{base_url}/api/update"))
            .json(&serde_json::json!({
                "local_repo": "//evil-host/share/mods",
                "target_version": "1.62.4.2s",
                "dry_run": true
            }))
            .send()
            .await
            .expect("POST /api/update UNC");
        assert_eq!(upd_resp.status(), StatusCode::BAD_REQUEST);

        // Stage 3: /api/upload/preview UNC
        let up_prev_resp = client
            .post(format!("{base_url}/api/upload/preview"))
            .json(&serde_json::json!({
                "local_repo": r"\\evil-host\share\mods"
            }))
            .send()
            .await
            .expect("POST /api/upload/preview UNC");
        assert_eq!(up_prev_resp.status(), StatusCode::BAD_REQUEST);

        // Stage 3: /api/upload/steamcmd UNC steamcmd_path
        let up_cmd_resp = client
            .post(format!("{base_url}/api/upload/steamcmd"))
            .json(&serde_json::json!({
                "local_repo": r"\\evil-host\share\mods",
                "steamcmd_path": r"\\evil-host\share\steamcmd.exe",
                "dry_run": true
            }))
            .send()
            .await
            .expect("POST /api/upload/steamcmd UNC");
        assert_eq!(up_cmd_resp.status(), StatusCode::BAD_REQUEST);

        // Stage 3: /api/upload/launch-scs UNC
        let launch_resp = client
            .post(format!("{base_url}/api/upload/launch-scs"))
            .json(&serde_json::json!({
                "scs_uploader_path": r"\\evil-host\share\mod_tools.exe"
            }))
            .send()
            .await
            .expect("POST /api/upload/launch-scs UNC");
        assert_eq!(launch_resp.status(), StatusCode::BAD_REQUEST);

        // /api/preview-image validation (traversal folder & UNC local_repo)
        let bad_folder_resp = client
            .get(format!("{base_url}/api/preview-image"))
            .query(&[("folder", "../secret")])
            .send()
            .await
            .expect("GET /api/preview-image bad folder");
        assert_eq!(bad_folder_resp.status(), StatusCode::BAD_REQUEST);

        let unc_img_resp = client
            .get(format!("{base_url}/api/preview-image"))
            .query(&[
                ("folder", "ETS2-2X-MOD"),
                ("local_repo", r"\\evil-host\share\mods"),
            ])
            .send()
            .await
            .expect("GET /api/preview-image UNC");
        assert_eq!(unc_img_resp.status(), StatusCode::BAD_REQUEST);

        handle.abort();
    }
}
