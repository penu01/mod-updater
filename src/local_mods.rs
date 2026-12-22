use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use regex::Regex;

use crate::models::{LocalModInfo, WorkshopMod};

fn package_name_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"package_name\s*:\s*"([^"]+)""#).expect("valid package_name regex")
    })
}

fn compatible_versions_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"compatible_versions\[\]\s*:\s*"([^"]+)""#)
            .expect("valid compatible_versions regex")
    })
}

fn package_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"package_version\s*:\s*"([^"]+)""#).expect("valid package_version regex")
    })
}

fn display_name_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"display_name\s*:\s*"([^"]+)""#).expect("valid display_name regex")
    })
}

fn description_file_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"description_file\s*:\s*"([^"]+)""#).expect("valid description_file regex")
    })
}

fn desc_compatible_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)compatible\s+with\s+(?:ets2\s+)?v?(\d+\.\d+(?:\.(?:\d+|[*x]))*s?)")
            .expect("valid desc compatible version regex")
    })
}

fn desc_ets2_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\bets2\s+v?(\d+\.\d+(?:\.(?:\d+|[*x]))*s?)")
            .expect("valid desc ets2 version regex")
    })
}

/// Rejects Windows UNC/network/device paths before any filesystem I/O,
/// and verifies that the path exists and is a directory.
pub fn validate_local_repo_path(path: &Path) -> Result<()> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Local repo path cannot be empty");
    }
    if trimmed.contains('\0') {
        anyhow::bail!("Local repo path contains invalid NUL byte");
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        anyhow::bail!(
            "Network/UNC paths are not allowed for local_repo: {}",
            path.display()
        );
    }
    for comp in path.components() {
        if let std::path::Component::Prefix(prefix) = comp {
            match prefix.kind() {
                std::path::Prefix::UNC(_, _)
                | std::path::Prefix::VerbatimUNC(_, _)
                | std::path::Prefix::DeviceNS(_) => {
                    anyhow::bail!(
                        "Network/UNC/device paths are not allowed for local_repo: {}",
                        path.display()
                    );
                }
                _ => {}
            }
        }
    }
    if !path.exists() {
        anyhow::bail!("Local repo path does not exist: {}", path.display());
    }
    if !path.is_dir() {
        anyhow::bail!("Local repo path must be a directory: {}", path.display());
    }
    Ok(())
}

/// Scans a local ETS2 mod repository and returns parsed metadata for each discovered mod folder.
///
/// Accepts:
/// - Repo root containing an `ETS2/` directory (e.g. `C:\Users\penu\Documents\GitHub\ETS2-ATS-XP-Mods`)
/// - The `ETS2/` directory itself containing mod subdirectories
/// - A single mod directory containing `versions.sii` or `manifest.sii`
pub fn scan_local_repo(repo_path: &Path) -> Result<Vec<LocalModInfo>> {
    validate_local_repo_path(repo_path)?;

    // If the given path itself is a single mod directory
    if is_mod_dir(repo_path) {
        return Ok(vec![parse_local_mod_dir(repo_path)?]);
    }

    // Prefer `ETS2` subdirectory if present, otherwise scan the given directory directly
    let ets2_subdir = repo_path.join("ETS2");
    let scan_root = if ets2_subdir.is_dir() {
        ets2_subdir
    } else {
        repo_path.to_path_buf()
    };

    let mut mods = Vec::new();
    let entries = fs::read_dir(&scan_root)
        .with_context(|| format!("Failed to read directory: {}", scan_root.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() && is_mod_dir(&path) {
            mods.push(parse_local_mod_dir(&path)?);
        }
    }

    mods.sort_by(|a, b| a.folder_name.cmp(&b.folder_name));
    Ok(mods)
}

fn is_mod_dir(dir: &Path) -> bool {
    dir.join("versions.sii").is_file()
        || dir.join("manifest.sii").is_file()
        || dir.join("universal").join("manifest.sii").is_file()
}

pub fn parse_local_mod_dir(mod_dir: &Path) -> Result<LocalModInfo> {
    let folder_name = mod_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| mod_dir.display().to_string());

    let mut package_name: Option<String> = None;
    let mut display_name: Option<String> = None;
    let mut mod_version: Option<String> = None;
    let mut compatible_versions: Vec<String> = Vec::new();
    let mut description_file: Option<String> = None;

    // 1. Parse versions.sii if present
    let versions_path = mod_dir.join("versions.sii");
    if versions_path.is_file() {
        let content = fs::read_to_string(&versions_path)
            .with_context(|| format!("Failed to read {}", versions_path.display()))?;
        if let Some(caps) = package_name_regex().captures(&content) {
            package_name = Some(caps[1].to_string());
        }
        for caps in compatible_versions_regex().captures_iter(&content) {
            push_unique(&mut compatible_versions, caps[1].to_string());
        }
    }

    // 2. Locate manifest.sii (either inside <package_name>/ or universal/ or root)
    let package_dir = locate_package_dir(mod_dir, package_name.as_deref());
    let manifest_path = package_dir.join("manifest.sii");
    if manifest_path.is_file() {
        let content = fs::read_to_string(&manifest_path)
            .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
        if let Some(caps) = package_version_regex().captures(&content) {
            mod_version = Some(caps[1].to_string());
        }
        if let Some(caps) = display_name_regex().captures(&content) {
            display_name = Some(caps[1].to_string());
        }
        if let Some(caps) = description_file_regex().captures(&content) {
            description_file = Some(caps[1].to_string());
        }
        for caps in compatible_versions_regex().captures_iter(&content) {
            push_unique(&mut compatible_versions, caps[1].to_string());
        }
    }

    // 3. Parse description.txt (if referenced in manifest.sii or default description.txt)
    let desc_filename = description_file.as_deref().unwrap_or("description.txt");
    let desc_path = package_dir.join(desc_filename);
    if desc_path.is_file() {
        if let Ok(content) = fs::read_to_string(&desc_path) {
            for ver in extract_versions_from_description(&content) {
                push_unique(&mut compatible_versions, ver);
            }
        }
    }

    Ok(LocalModInfo {
        folder_name,
        package_name,
        display_name,
        compatible_versions,
        mod_version,
        path: mod_dir.to_path_buf(),
    })
}

fn locate_package_dir(mod_dir: &Path, package_name: Option<&str>) -> PathBuf {
    if let Some(pkg) = package_name {
        let candidate = mod_dir.join(pkg);
        if candidate.is_dir() {
            return candidate;
        }
    }
    let universal = mod_dir.join("universal");
    if universal.is_dir() {
        return universal;
    }
    mod_dir.to_path_buf()
}

pub fn extract_versions_from_description(content: &str) -> Vec<String> {
    let mut versions = Vec::new();
    for caps in desc_compatible_version_regex().captures_iter(content) {
        push_unique(&mut versions, caps[1].to_string());
    }
    if versions.is_empty() {
        for caps in desc_ets2_version_regex().captures_iter(content) {
            push_unique(&mut versions, caps[1].to_string());
        }
    }
    versions
}

fn push_unique(vec: &mut Vec<String>, val: String) {
    if !vec.contains(&val) {
        vec.push(val);
    }
}

/// Attempts to match a Workshop mod to one of the discovered local mod directories.
pub fn match_local_mod(
    workshop_mod: &WorkshopMod,
    local_mods: &[LocalModInfo],
) -> Option<LocalModInfo> {
    let desc_lower = workshop_mod.description.to_lowercase();
    let title_lower = workshop_mod.title.trim().to_lowercase();

    // 1. Exact folder name mention in Workshop description (e.g. GitHub URL .../ETS2/ETS2-2X-MOD)
    for local in local_mods {
        let folder_lower = local.folder_name.to_lowercase();
        if contains_token(&desc_lower, &folder_lower) {
            return Some(local.clone());
        }
    }

    // 2. Display name match against Workshop title
    for local in local_mods {
        if let Some(ref disp) = local.display_name {
            if disp.trim().to_lowercase() == title_lower {
                return Some(local.clone());
            }
        }
    }

    // 3. Pattern match: `ETS2-<KEY>-MOD` folder name vs Workshop title starting with `<KEY>`
    for local in local_mods {
        let upper = local.folder_name.to_uppercase();
        if let Some(rest) = upper.strip_prefix("ETS2-") {
            if let Some(key) = rest.strip_suffix("-MOD") {
                let key_lower = key.to_lowercase();
                if title_lower == key_lower
                    || title_lower.starts_with(&format!("{key_lower} "))
                    || title_lower.starts_with(&format!("{key_lower}-"))
                {
                    return Some(local.clone());
                }
            }
        }
    }

    None
}

/// Checks whether `haystack` contains `needle` bounded by non-alphanumeric characters.
fn contains_token(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs_start = start + pos;
        let abs_end = abs_start + needle.len();
        let left_ok = haystack[..abs_start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = haystack[abs_end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        let step = haystack[abs_start..]
            .chars()
            .next()
            .map_or(1, char::len_utf8);
        start = abs_start + step;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_version_from_description_text() {
        let desc = "2X XP Mod\n- Compatible with ETS2 1.61.1.0s\nGitHub: https://github.com/penu01/ETS2-ATS-XP-Mods/tree/main/ETS2/ETS2-2X-MOD";
        assert_eq!(
            extract_versions_from_description(desc),
            vec!["1.61.1.0s".to_string()]
        );
    }

    #[test]
    fn matches_local_mod_by_github_url_and_not_substring_collision() {
        let local_2x = LocalModInfo {
            folder_name: "ETS2-2X-MOD".to_string(),
            package_name: Some("universal".to_string()),
            display_name: None,
            compatible_versions: vec!["1.61.1.0s".to_string()],
            mod_version: Some("1.1".to_string()),
            path: PathBuf::from("ETS2/ETS2-2X-MOD"),
        };
        let local_100x = LocalModInfo {
            folder_name: "ETS2-100X-MOD".to_string(),
            package_name: Some("universal".to_string()),
            display_name: None,
            compatible_versions: vec!["1.61.1.0s".to_string()],
            mod_version: Some("1.1".to_string()),
            path: PathBuf::from("ETS2/ETS2-100X-MOD"),
        };
        let locals = vec![local_2x.clone(), local_100x.clone()];

        let mod_2x = WorkshopMod {
            published_file_id: "2933707467".to_string(),
            title: "2X XP".to_string(),
            description: "GitHub: https://github.com/penu01/ETS2-ATS-XP-Mods/tree/main/ETS2/ETS2-2X-MOD".to_string(),
            supported_versions: vec!["1.61.1.0s".to_string()],
            mod_version: None,
            time_updated: None,
            tags: vec![],
            url: String::new(),
        };
        let mod_100x = WorkshopMod {
            published_file_id: "2965105819".to_string(),
            title: "100X XP".to_string(),
            description: String::new(), // test title fallback
            supported_versions: vec!["1.61.1.0s".to_string()],
            mod_version: None,
            time_updated: None,
            tags: vec![],
            url: String::new(),
        };

        assert_eq!(
            match_local_mod(&mod_2x, &locals).map(|m| m.folder_name),
            Some("ETS2-2X-MOD".to_string())
        );
        assert_eq!(
            match_local_mod(&mod_100x, &locals).map(|m| m.folder_name),
            Some("ETS2-100X-MOD".to_string())
        );
    }

    #[test]
    fn scans_temp_local_repo_structure() {
        let base = std::env::temp_dir().join(format!("mod_updater_test_{}", std::process::id()));
        let mod_dir = base.join("ETS2").join("ETS2-2X-MOD");
        let uni_dir = mod_dir.join("universal");
        fs::create_dir_all(&uni_dir).expect("create temp dirs");

        fs::write(
            mod_dir.join("versions.sii"),
            "SiiNunit\n{\npackage_version_info : .universal\n{\n\tpackage_name: \"universal\"\n}\n}\n",
        )
        .expect("write versions.sii");

        fs::write(
            uni_dir.join("manifest.sii"),
            "SiiNunit\n{\nmod_package : .package_name\n{\n\tpackage_version: \"1.1\"\n\tdescription_file: \"description.txt\"\n}\n}\n",
        )
        .expect("write manifest.sii");

        fs::write(
            uni_dir.join("description.txt"),
            "- Compatible with ETS2 1.61.1.0s\n",
        )
        .expect("write description.txt");

        let scanned = scan_local_repo(&base).expect("scan repo");
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].folder_name, "ETS2-2X-MOD");
        assert_eq!(scanned[0].package_name.as_deref(), Some("universal"));
        assert_eq!(scanned[0].mod_version.as_deref(), Some("1.1"));
        assert_eq!(scanned[0].compatible_versions, vec!["1.61.1.0s"]);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn contains_token_handles_multibyte_unicode_without_panicking() {
        // First occurrence fails right boundary ("özelx"), second succeeds ("/özel-mod")
        assert!(contains_token("prefix özelx /özel-mod suffix", "özel"));
        assert!(!contains_token("sadece özelx vardır", "özel"));
        assert!(contains_token("türkçe/ets2-özel-mod", "ets2-özel-mod"));
    }

    #[test]
    fn validate_local_repo_rejects_unc_and_files() {
        assert!(validate_local_repo_path(Path::new(r"\\evil-host\share\mods")).is_err());
        assert!(validate_local_repo_path(Path::new("//evil-host/share/mods")).is_err());

        let file_path = std::env::temp_dir().join(format!(
            "mod_updater_not_a_dir_{}.txt",
            std::process::id()
        ));
        fs::write(&file_path, "test").expect("write temp file");
        let res = validate_local_repo_path(&file_path);
        let _ = fs::remove_file(&file_path);
        assert!(res.is_err());
    }
}
