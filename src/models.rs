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
