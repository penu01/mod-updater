use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const ETS2_APP_ID: u32 = 227300;
pub const DEFAULT_STEAM_USER: &str = "penu01";
pub const DEFAULT_WORKSHOP_IDS: &[&str] = &[
    "2933707467",
    "2965081731",
    "2965100835",
    "2965104012",
    "2965105819",
    "2974901730",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: Option<u32>,
    pub raw: String,
    pub source: String,
    pub fetched_at: DateTime<Utc>,
}

impl GameVersion {
    pub fn short_version(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkshopMod {
    pub published_file_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub supported_versions: Vec<String>,
    pub mod_version: Option<String>,
    pub time_updated: Option<i64>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModInfo {
    pub folder_name: String,
    pub package_name: Option<String>,
    pub display_name: Option<String>,
    #[serde(default)]
    pub compatible_versions: Vec<String>,
    pub mod_version: Option<String>,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonStatus {
    UpToDate,
    Outdated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModComparison {
    pub workshop_mod: WorkshopMod,
    pub local_mod: Option<LocalModInfo>,
    pub game_version: GameVersion,
    pub status: ComparisonStatus,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportSummary {
    pub total: usize,
    pub up_to_date: usize,
    pub outdated: usize,
    pub unknown: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliReport {
    pub game_version: GameVersion,
    pub steam_user: Option<String>,
    pub mods: Vec<ModComparison>,
    pub summary: ReportSummary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractResult {
    pub game_def_path: PathBuf,
    pub backup_def_path: PathBuf,
    pub extracted_economy_path: PathBuf,
    pub backup_updated: bool,
    pub extracted_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiiChange {
    pub kind: ChangeKind,
    pub key: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpOverride {
    pub key: String,
    pub vanilla_value: String,
    pub mod_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescriptionChange {
    pub old_line: String,
    pub new_line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModUpdatePreview {
    pub folder_name: String,
    pub mod_path: PathBuf,
    pub needs_update: bool,
    pub vanilla_changes: Vec<SiiChange>,
    pub preserved_xp_overrides: Vec<XpOverride>,
    pub new_vanilla_xp_keys: Vec<String>,
    pub description_change: Option<DescriptionChange>,
    pub bus_economy_status: String,
    pub bus_vanilla_changes: Vec<SiiChange>,
    pub bus_xp_overrides: Vec<XpOverride>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePreview {
    pub vanilla_economy_path: PathBuf,
    pub local_repo: PathBuf,
    pub target_version: String,
    pub mods: Vec<ModUpdatePreview>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModApplyOutcome {
    pub folder_name: String,
    pub mod_path: PathBuf,
    pub updated: bool,
    pub economy_updated: bool,
    pub bus_economy_updated: bool,
    pub description_updated: bool,
    pub vanilla_changes_count: usize,
    pub preserved_xp_count: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateApplyResult {
    pub dry_run: bool,
    pub target_version: String,
    pub vanilla_economy_path: PathBuf,
    pub outcomes: Vec<ModApplyOutcome>,
    pub updated_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadModPlan {
    pub published_file_id: String,
    pub title: String,
    pub folder_name: String,
    pub content_folder: PathBuf,
    pub preview_file: Option<String>,
    pub current_workshop_version: Option<String>,
    pub local_version: Option<String>,
    pub updated_description: String,
    pub description_changed: bool,
    pub changenote: String,
    pub vdf_content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadPreview {
    pub target_version: String,
    pub changenote: String,
    pub steam_user: String,
    pub local_repo: PathBuf,
    pub scs_uploader_path: Option<PathBuf>,
    pub steamcmd_path: Option<PathBuf>,
    pub mods: Vec<UploadModPlan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadStatus {
    Success,
    DryRun,
    AuthRequired,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadOutcome {
    pub published_file_id: String,
    pub title: String,
    pub folder_name: String,
    pub status: UploadStatus,
    pub message: String,
    pub output_excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadApplyResult {
    pub dry_run: bool,
    pub target_version: String,
    pub changenote: String,
    pub steam_login: String,
    pub steamcmd_path: Option<PathBuf>,
    pub outcomes: Vec<UploadOutcome>,
    pub succeeded_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchScsResponse {
    pub launched: bool,
    pub path: String,
}
