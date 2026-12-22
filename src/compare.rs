use std::fmt;
use std::sync::OnceLock;

use regex::Regex;

use crate::models::{ComparisonStatus, GameVersion, LocalModInfo, ModComparison, WorkshopMod};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MajorMinor {
    pub major: u32,
    pub minor: u32,
}

impl MajorMinor {
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }
}

impl fmt::Display for MajorMinor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionSpec {
    Exact(MajorMinor),
    Range { start: MajorMinor, end: MajorMinor },
    MinVersion(MajorMinor),
}

impl VersionSpec {
    pub fn matches(&self, target: MajorMinor) -> bool {
        match *self {
            Self::Exact(v) => v == target,
            Self::Range { start, end } => target >= start && target <= end,
            Self::MinVersion(min) => target >= min,
        }
    }

    pub fn highest_version(&self) -> MajorMinor {
        match *self {
            Self::Exact(v) => v,
            Self::Range { end, .. } => end,
            Self::MinVersion(min) => min,
        }
    }
}

impl fmt::Display for VersionSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Exact(v) => write!(f, "{v}"),
            Self::Range { start, end } => write!(f, "{start}-{end}"),
            Self::MinVersion(min) => write!(f, "{min}+"),
        }
    }
}

fn range_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:^|[^\d])v?(\d+)\.(\d+)(?:\.(?:\d+|[*x]))*(?:[a-z])?\s*(?:-|–|—|\.\.|~|\bto\b)\s*v?(\d+)\.(\d+)(?:\.(?:\d+|[*x]))*(?:[a-z])?(?:$|[^\d])",
        )
        .expect("valid range regex")
    })
}

fn min_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:>=\s*v?(\d+)\.(\d+)(?:\.(?:\d+|[*x]))*|v?(\d+)\.(\d+)(?:\.(?:\d+|[*x]))*\+)",
        )
        .expect("valid min version regex")
    })
}

fn single_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[^\d.])v?(\d+)\.(\d+)(?:\.(?:\d+|[*x]))*(?:[a-z])?(?:$|[^\d])")
            .expect("valid single version regex")
    })
}

/// Parses a single `major.minor` pair from strings like `1.53`, `1.53.*`, `1.53.x`, `1.53.2.1s`, `v1.53`.
pub fn parse_major_minor(input: &str) -> Option<MajorMinor> {
    let caps = single_version_regex().captures(input.trim())?;
    let major = caps.get(1)?.as_str().parse::<u32>().ok()?;
    let minor = caps.get(2)?.as_str().parse::<u32>().ok()?;
    Some(MajorMinor::new(major, minor))
}

/// Parses a version specifier (single version, range, or minimum version).
pub fn parse_version_spec(input: &str) -> Option<VersionSpec> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(caps) = range_regex().captures(trimmed) {
        let s_maj = caps.get(1)?.as_str().parse::<u32>().ok()?;
        let s_min = caps.get(2)?.as_str().parse::<u32>().ok()?;
        let e_maj = caps.get(3)?.as_str().parse::<u32>().ok()?;
        let e_min = caps.get(4)?.as_str().parse::<u32>().ok()?;
        let start = MajorMinor::new(s_maj, s_min);
        let end = MajorMinor::new(e_maj, e_min);
        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        return Some(VersionSpec::Range { start, end });
    }

    if let Some(caps) = min_version_regex().captures(trimmed) {
        let (maj_s, min_s) = match (caps.get(1), caps.get(2)) {
            (Some(a), Some(b)) => (a.as_str(), b.as_str()),
            _ => (caps.get(3)?.as_str(), caps.get(4)?.as_str()),
        };
        let major = maj_s.parse::<u32>().ok()?;
        let minor = min_s.parse::<u32>().ok()?;
        return Some(VersionSpec::MinVersion(MajorMinor::new(major, minor)));
    }

    parse_major_minor(trimmed).map(VersionSpec::Exact)
}

/// Extracts all ETS2-like (`1.xx`) version specs from a list of version strings.
pub fn parse_supported_versions(versions: &[String]) -> Vec<VersionSpec> {
    let mut specs = Vec::new();
    for raw in versions {
        // Split comma/semicolon/slash-separated lists within a single entry
        for part in raw.split([',', ';', '/']) {
            if let Some(spec) = parse_version_spec(part) {
                if !specs.contains(&spec) {
                    specs.push(spec);
                }
            }
        }
    }
    specs
}

/// Compares a Workshop mod (and optional matched local mod) against the current ETS2 game version.
pub fn compare_mod(
    workshop_mod: WorkshopMod,
    local_mod: Option<LocalModInfo>,
    game_version: &GameVersion,
) -> ModComparison {
    let current = MajorMinor::new(game_version.major, game_version.minor);

    // Primary: workshop_mod.supported_versions
    let mut specs = parse_supported_versions(&workshop_mod.supported_versions);
    let mut source_label = "Workshop";

    // Fallback 1: check tags that look like ETS2 versions (e.g. "1.53", "1.53.*")
    if specs.is_empty() {
        let tag_specs: Vec<VersionSpec> = workshop_mod
            .tags
            .iter()
            .filter_map(|t| parse_version_spec(t))
            .filter(|s| s.highest_version().major == game_version.major)
            .collect();
        if !tag_specs.is_empty() {
            specs = tag_specs;
            source_label = "Workshop tags";
        }
    }

    // Evaluate status against current ETS2 version
    let (status, mut reason) = if specs.is_empty() {
        (
            ComparisonStatus::Unknown,
            format!(
                "No supported ETS2 version found on Workshop (current ETS2: {current})"
            ),
        )
    } else if let Some(matched) = specs.iter().find(|s| s.matches(current)) {
        (
            ComparisonStatus::UpToDate,
            format!("{source_label} supports {matched} (matches ETS2 {current})"),
        )
    } else {
        let highest = specs
            .iter()
            .map(VersionSpec::highest_version)
            .max()
            .expect("specs is non-empty");

        if highest > current {
            (
                ComparisonStatus::UpToDate,
                format!(
                    "{source_label} supports newer version {highest} (current ETS2: {current})"
                ),
            )
        } else {
            (
                ComparisonStatus::Outdated,
                format!(
                    "{source_label} latest supported: {highest}, current ETS2: {current}"
                ),
            )
        }
    };

    // Append local repo status note if matched
    if let Some(ref local) = local_mod {
        if !local.compatible_versions.is_empty() {
            let local_specs = parse_supported_versions(&local.compatible_versions);
            let local_matches = local_specs.iter().any(|s| s.matches(current));
            let local_joined = local.compatible_versions.join(", ");
            if local_matches && status != ComparisonStatus::UpToDate {
                reason.push_str(&format!("; local repo already supports {local_joined}"));
            } else {
                reason.push_str(&format!("; local: {local_joined}"));
            }
        }
    }

    ModComparison {
        workshop_mod,
        local_mod,
        game_version: game_version.clone(),
        status,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn sample_game_version(major: u32, minor: u32, raw: &str) -> GameVersion {
        GameVersion {
            major,
            minor,
            patch: None,
            raw: raw.to_string(),
            source: "test".to_string(),
            fetched_at: Utc::now(),
        }
    }

    fn sample_mod(supported: &[&str], tags: &[&str]) -> WorkshopMod {
        WorkshopMod {
            published_file_id: "2933707467".to_string(),
            title: "ETS2 2X XP Mod".to_string(),
            description: String::new(),
            supported_versions: supported.iter().map(|s| s.to_string()).collect(),
            mod_version: Some("1.0".to_string()),
            time_updated: Some(1700000000),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            url: "https://steamcommunity.com/sharedfiles/filedetails/?id=2933707467".to_string(),
        }
    }

    #[test]
    fn parses_various_single_versions() {
        assert_eq!(parse_major_minor("1.53"), Some(MajorMinor::new(1, 53)));
        assert_eq!(parse_major_minor("1.53.*"), Some(MajorMinor::new(1, 53)));
        assert_eq!(parse_major_minor("1.53.x"), Some(MajorMinor::new(1, 53)));
        assert_eq!(parse_major_minor("1.53.2.1s"), Some(MajorMinor::new(1, 53)));
        assert_eq!(parse_major_minor("v1.54.0.1"), Some(MajorMinor::new(1, 54)));
        assert_eq!(parse_major_minor("not a version"), None);
    }

    #[test]
    fn parses_ranges_and_min_versions() {
        assert_eq!(
            parse_version_spec("1.50 - 1.53.*"),
            Some(VersionSpec::Range {
                start: MajorMinor::new(1, 50),
                end: MajorMinor::new(1, 53),
            })
        );
        assert_eq!(
            parse_version_spec("1.48..1.52"),
            Some(VersionSpec::Range {
                start: MajorMinor::new(1, 48),
                end: MajorMinor::new(1, 52),
            })
        );
        assert_eq!(
            parse_version_spec("1.50 to 1.54"),
            Some(VersionSpec::Range {
                start: MajorMinor::new(1, 50),
                end: MajorMinor::new(1, 54),
            })
        );
        assert_eq!(
            parse_version_spec("1.53+"),
            Some(VersionSpec::MinVersion(MajorMinor::new(1, 53)))
        );
        assert_eq!(
            parse_version_spec(">= 1.53"),
            Some(VersionSpec::MinVersion(MajorMinor::new(1, 53)))
        );
    }

    #[test]
    fn compare_up_to_date_multiple_versions() {
        let gv = sample_game_version(1, 53, "1.53.2.1s");
        let m = sample_mod(&["1.50.*", "1.51.*", "1.52.*", "1.53.*"], &[]);
        let res = compare_mod(m, None, &gv);
        assert_eq!(res.status, ComparisonStatus::UpToDate);
    }

    #[test]
    fn compare_outdated() {
        let gv = sample_game_version(1, 54, "1.54.1.0s");
        let m = sample_mod(&["1.50.*", "1.52.*"], &[]);
        let res = compare_mod(m, None, &gv);
        assert_eq!(res.status, ComparisonStatus::Outdated);
        assert!(res.reason.contains("1.52"));
        assert!(res.reason.contains("1.54"));
    }

    #[test]
    fn compare_range_match() {
        let gv = sample_game_version(1, 52, "1.52.0.0s");
        let m = sample_mod(&["1.50 - 1.53"], &[]);
        let res = compare_mod(m, None, &gv);
        assert_eq!(res.status, ComparisonStatus::UpToDate);
    }

    #[test]
    fn compare_unknown_when_no_versions() {
        let gv = sample_game_version(1, 53, "1.53.2.1s");
        let m = sample_mod(&[], &["Other", "Economy"]);
        let res = compare_mod(m, None, &gv);
        assert_eq!(res.status, ComparisonStatus::Unknown);
    }

    #[test]
    fn compare_falls_back_to_tags() {
        let gv = sample_game_version(1, 53, "1.53.2.1s");
        let m = sample_mod(&[], &["Economy", "1.53"]);
        let res = compare_mod(m, None, &gv);
        assert_eq!(res.status, ComparisonStatus::UpToDate);
        assert!(res.reason.contains("Workshop tags"));
    }

    #[test]
    fn compare_notes_local_repo_difference() {
        let gv = sample_game_version(1, 54, "1.54.0.0s");
        let m = sample_mod(&["1.53.*"], &[]);
        let local = LocalModInfo {
            folder_name: "ETS2-2X-MOD".to_string(),
            package_name: Some("ets2_2x_xp".to_string()),
            display_name: Some("ETS2 2X XP Mod".to_string()),
            compatible_versions: vec!["1.54.*".to_string()],
            mod_version: Some("1.54".to_string()),
            path: std::path::PathBuf::from("C:/mods/ETS2-2X-MOD"),
        };
        let res = compare_mod(m, Some(local), &gv);
        assert_eq!(res.status, ComparisonStatus::Outdated);
        assert!(res.reason.contains("local repo already supports 1.54.*"));
    }
}
