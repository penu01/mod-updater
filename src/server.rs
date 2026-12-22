use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

use crate::local_mods::validate_local_repo_path;
use crate::{generate_report, ReportRequest};

const INDEX_HTML: &str = include_str!("../ui/index.html");
const STYLES_CSS: &str = include_str!("../ui/styles.css");
const APP_JS: &str = include_str!("../ui/app.js");

pub const DEFAULT_LOCAL_REPO_PATH: &str = r"C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods";

#[derive(Debug, Clone)]
pub struct AppState {
    pub client: Client,
    pub default_steam_user: String,
    pub default_local_repo: Option<PathBuf>,
    pub default_ids: Vec<String>,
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
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub steam_user: Option<String>,
    pub local_repo: Option<String>,
    pub ids: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
}

pub fn resolve_default_local_repo(explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path);
    }
    let default_path = PathBuf::from(DEFAULT_LOCAL_REPO_PATH);
    if default_path.exists() {
        Some(default_path)
    } else {
        None
    }
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_styles))
        .route("/app.js", get(serve_app_js))
        .route("/api/health", get(api_health))
        .route("/api/config", get(api_config))
        .route("/api/report", get(api_report))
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
        [
            (
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            ),
        ],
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
    })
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
            return (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("{err:#}"),
                }),
            )
                .into_response();
        }
    }

    let req = ReportRequest {
        steam_user,
        ids,
        local_repo,
    };

    match generate_report(&state.client, req).await {
        Ok(report) => Json(report).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("{err:#}"),
            }),
        )
            .into_response(),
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

    async fn spawn_test_server() -> (String, tokio::task::JoinHandle<()>) {
        let state = Arc::new(AppState {
            client: Client::new(),
            default_steam_user: "penu01".to_string(),
            default_local_repo: Some(PathBuf::from(r"C:\mods\test-repo")),
            default_ids: vec!["2933707467".to_string()],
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
    async fn api_report_rejects_unc_and_non_dir_local_repo_with_400() {
        let (base_url, handle) = spawn_test_server().await;
        let client = Client::new();

        // Backslash UNC path
        let unc_resp = client
            .get(format!("{base_url}/api/report"))
            .query(&[("local_repo", r"\\evil-host\share\mods")])
            .send()
            .await
            .expect("GET /api/report UNC");
        assert_eq!(unc_resp.status(), StatusCode::BAD_REQUEST);
        let err_body: ErrorResponse = unc_resp.json().await.expect("error json");
        assert!(err_body.error.contains("UNC"));

        // Forward-slash UNC path
        let fwd_unc_resp = client
            .get(format!("{base_url}/api/report"))
            .query(&[("local_repo", "//evil-host/share/mods")])
            .send()
            .await
            .expect("GET /api/report forward UNC");
        assert_eq!(fwd_unc_resp.status(), StatusCode::BAD_REQUEST);

        // Regular file (non-directory)
        let tmp_file = std::env::temp_dir().join(format!(
            "mod_updater_server_file_{}.txt",
            std::process::id()
        ));
        std::fs::write(&tmp_file, "not a dir").expect("write temp file");
        let file_resp = client
            .get(format!("{base_url}/api/report"))
            .query(&[("local_repo", tmp_file.to_string_lossy().as_ref())])
            .send()
            .await
            .expect("GET /api/report non-dir");
        let _ = std::fs::remove_file(&tmp_file);
        assert_eq!(file_resp.status(), StatusCode::BAD_REQUEST);
        let file_err: ErrorResponse = file_resp.json().await.expect("file error json");
        assert!(file_err.error.contains("directory"));

        handle.abort();
    }
}
