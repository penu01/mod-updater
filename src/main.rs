mod compare;
mod display;
mod extractor;
mod game_version;
mod local_mods;
mod models;
mod server;
mod steam_workshop;
mod updater;

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::Parser;
use reqwest::Client;

use crate::compare::compare_mod;
use crate::display::{build_summary, render_json, render_table};
use crate::extractor::{
    extract_def_scs, resolve_default_extractor_dir, resolve_default_game_dir,
};
use crate::game_version::fetch_latest_ets2_version;
use crate::local_mods::{match_local_mod, scan_local_repo};
use crate::models::{CliReport, DEFAULT_STEAM_USER, DEFAULT_WORKSHOP_IDS, ETS2_APP_ID};
use crate::server::{resolve_default_local_repo, run_server, AppState};
use crate::steam_workshop::{discover_user_workshop_ids, fetch_workshop_mod_details};
use crate::updater::{apply_updates, preview_updates, render_diff_cli};

#[derive(Debug, Parser)]
#[command(
    name = "mod-updater",
    version,
    about = "ETS2 Steam Workshop mod version checker, local updater & Web UI"
)]
struct Cli {
    /// Steam vanity username or SteamID64 whose ETS2 Workshop mods will be checked
    #[arg(long, default_value = DEFAULT_STEAM_USER)]
    steam_user: String,

    /// Comma-separated Steam Workshop published file IDs (skips user profile discovery when provided)
    #[arg(long, value_delimiter = ',')]
    ids: Option<Vec<String>>,

    /// Optional path to local ETS2 mod repository (e.g. C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods)
    #[arg(long)]
    local_repo: Option<PathBuf>,

    /// Path to ETS2 Steam installation containing def.scs
    #[arg(long)]
    game_dir: Option<PathBuf>,

    /// Path to extractor folder containing scs_extractor.exe (defaults to <local-repo>\extractor)
    #[arg(long)]
    extractor_dir: Option<PathBuf>,

    /// Backup def.scs from --game-dir and run scs_extractor.exe into --extractor-dir
    #[arg(long)]
    extract: bool,

    /// Preview diff between extracted vanilla economy_data.sii and local mods
    #[arg(long)]
    diff: bool,

    /// Rebase local mods onto extracted vanilla economy_data.sii and update description.txt
    #[arg(long)]
    update: bool,

    /// Preview --update changes without writing any files to disk
    #[arg(long)]
    dry_run: bool,

    /// Comma-separated local mod folder names to target for --diff / --update (e.g. ETS2-2X-MOD,ETS2-4X-MOD)
    #[arg(long, value_delimiter = ',')]
    mods: Option<Vec<String>>,

    /// Output results as formatted JSON instead of a CLI table
    #[arg(long)]
    json: bool,

    /// Launch the embedded local Web UI dashboard
    #[arg(long)]
    ui: bool,

    /// Port for the embedded Web UI server (used with --ui)
    #[arg(long, default_value_t = 3847)]
    port: u16,

    /// Automatically open the Web UI in the default browser (used with --ui)
    #[arg(long)]
    open: bool,
}

pub(crate) struct ReportRequest {
    pub steam_user: String,
    pub ids: Option<Vec<String>>,
    pub local_repo: Option<PathBuf>,
}

pub(crate) async fn generate_report(client: &Client, req: ReportRequest) -> Result<CliReport> {
    // 1. Fetch current live ETS2 version
    let game_version = fetch_latest_ets2_version(client)
        .await
        .context("Failed to fetch latest ETS2 game version")?;

    // 2. Resolve Workshop item IDs (explicit --ids, or discover via Steam profile with fallback)
    let (item_ids, steam_user_label) = match req.ids {
        Some(ids) => {
            let cleaned: Vec<String> = ids
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if cleaned.is_empty() {
                (default_ids(), Some(req.steam_user.clone()))
            } else {
                (cleaned, None)
            }
        }
        None => match discover_user_workshop_ids(client, &req.steam_user, ETS2_APP_ID).await {
            Ok(ids) if !ids.is_empty() => (ids, Some(req.steam_user.clone())),
            Ok(_) => {
                eprintln!(
                    "Warning: No ETS2 Workshop items discovered for '{}'; falling back to default 6 mod IDs.",
                    req.steam_user
                );
                (default_ids(), Some(req.steam_user.clone()))
            }
            Err(err) => {
                eprintln!(
                    "Warning: Workshop discovery failed for '{}' ({err}); falling back to default 6 mod IDs.",
                    req.steam_user
                );
                (default_ids(), Some(req.steam_user.clone()))
            }
        },
    };

    // 3. Fetch Workshop mod details
    let workshop_mods = fetch_workshop_mod_details(client, &item_ids)
        .await
        .context("Failed to fetch Steam Workshop mod details")?;

    // 4. Optionally scan local mod repository
    let local_mod_list = match req.local_repo {
        Some(ref path) => scan_local_repo(path)
            .with_context(|| format!("Failed to scan local repo at {}", path.display()))?,
        None => Vec::new(),
    };

    // 5. Compare each mod against the current ETS2 version
    let comparisons = workshop_mods
        .into_iter()
        .map(|wmod| {
            let matched_local = if local_mod_list.is_empty() {
                None
            } else {
                match_local_mod(&wmod, &local_mod_list)
            };
            compare_mod(wmod, matched_local, &game_version)
        })
        .collect::<Vec<_>>();

    let summary = build_summary(&comparisons);
    Ok(CliReport {
        game_version,
        steam_user: steam_user_label,
        mods: comparisons,
        summary,
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let client = Client::builder()
        .user_agent(format!(
            "ets2-mod-updater/{} (+https://github.com/penu01/mod-updater)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(20))
        .build()
        .context("Failed to initialize HTTP client")?;

    let default_game_dir = resolve_default_game_dir(cli.game_dir.clone());
    let resolved_local_repo = resolve_default_local_repo(cli.local_repo.clone());
    let resolved_extractor_dir = resolve_default_extractor_dir(
        cli.extractor_dir.clone(),
        resolved_local_repo.as_deref(),
    );

    if cli.ui {
        let default_ids_list = cli
            .ids
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let state = AppState {
            client,
            default_steam_user: cli.steam_user,
            default_local_repo: resolved_local_repo,
            default_ids: default_ids_list,
            default_game_dir,
            default_extractor_dir: resolved_extractor_dir,
        };
        return run_server(state, cli.port, cli.open).await;
    }

    // Stage 2 CLI operations: --extract, --diff, --update
    if cli.extract || cli.diff || cli.update {
        let Some(extractor_dir) = resolved_extractor_dir else {
            bail!("--extractor-dir or --local-repo is required for Stage 2 operations");
        };

        if cli.extract {
            let ext_res = extract_def_scs(&default_game_dir, &extractor_dir)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&ext_res)?);
            } else {
                println!(
                    "Extracted {} ({} bytes; backup_updated={})",
                    ext_res.extracted_economy_path.display(),
                    ext_res.extracted_bytes,
                    ext_res.backup_updated
                );
            }
        }

        if cli.diff || cli.update {
            let Some(local_repo) = resolved_local_repo else {
                bail!("--local-repo is required for --diff / --update");
            };
            let game_version = fetch_latest_ets2_version(&client)
                .await
                .context("Failed to fetch latest ETS2 game version")?;
            let vanilla_economy = extractor_dir.join("def").join("economy_data.sii");

            if cli.diff {
                let preview = preview_updates(
                    &vanilla_economy,
                    &local_repo,
                    &game_version.raw,
                    cli.mods.as_deref(),
                )?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&preview)?);
                } else {
                    print!("{}", render_diff_cli(&preview));
                }
            }

            if cli.update {
                let result = apply_updates(
                    &vanilla_economy,
                    &local_repo,
                    &game_version.raw,
                    cli.mods.as_deref(),
                    cli.dry_run,
                )?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                } else {
                    let mode = if result.dry_run { "DRY RUN" } else { "APPLIED" };
                    println!(
                        "Update [{mode}] target={} | updated={} | skipped={}",
                        result.target_version, result.updated_count, result.skipped_count
                    );
                    for o in &result.outcomes {
                        println!(
                            "  - {}: {} (vanilla_changes={}, xp_preserved={})",
                            o.folder_name, o.message, o.vanilla_changes_count, o.preserved_xp_count
                        );
                    }
                }
            }
        }

        return Ok(());
    }

    let report = generate_report(
        &client,
        ReportRequest {
            steam_user: cli.steam_user,
            ids: cli.ids,
            local_repo: cli.local_repo,
        },
    )
    .await?;

    if cli.json {
        println!("{}", render_json(&report)?);
    } else {
        print!("{}", render_table(&report));
    }

    Ok(())
}

fn default_ids() -> Vec<String> {
    DEFAULT_WORKSHOP_IDS
        .iter()
        .map(|id| (*id).to_string())
        .collect()
}
