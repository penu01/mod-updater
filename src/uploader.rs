use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use regex::Regex;

use crate::local_mods::{match_local_mod, scan_local_repo, validate_local_repo_path};
use crate::models::{
    ETS2_APP_ID, UploadApplyResult, UploadModPlan, UploadOutcome, UploadPreview, UploadStatus,
    WorkshopMod,
};
use crate::updater::update_description_text_with_bus;

pub const DEFAULT_SCS_UPLOADER_PATH: &str =
    r"C:\Program Files (x86)\Steam\steamapps\common\SCS Workshop Uploader\bin\win_x64\mod_tools.exe";

const COMMON_STEAMCMD_PATHS: &[&str] = &[
    r"C:\steamcmd\steamcmd.exe",
    r"C:\Tools\steamcmd\steamcmd.exe",
];

fn multiplier_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+)x").expect("valid multiplier regex"))
}

/// Validates an executable path before any filesystem I/O (rejects UNC/network/device paths,
/// requires `.exe` extension, and verifies the file exists).
pub fn validate_executable_path(path: &Path, label: &str) -> Result<()> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("{label} path cannot be empty");
    }
    if trimmed.contains('\0') {
        bail!("{label} path contains invalid NUL byte");
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        bail!(
            "Network/UNC paths are not allowed for {label}: {}",
            path.display()
        );
    }
    for comp in path.components() {
        if let std::path::Component::Prefix(prefix) = comp {
            match prefix.kind() {
                std::path::Prefix::UNC(_, _)
                | std::path::Prefix::VerbatimUNC(_, _)
                | std::path::Prefix::DeviceNS(_) => {
                    bail!(
                        "Network/UNC/device paths are not allowed for {label}: {}",
                        path.display()
                    );
                }
                _ => {}
            }
        }
    }
    let is_exe = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe {
        bail!("{label} must point to a .exe file: {}", path.display());
    }
    if !path.is_file() {
        bail!("{label} not found at {}", path.display());
    }
    Ok(())
}

pub fn validate_steam_login(login: &str) -> Result<()> {
    let trimmed = login.trim();
    if trimmed.is_empty() {
        bail!("Steam login name cannot be empty");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        bail!(
            "Invalid Steam login name '{}': only ASCII letters, digits, '_' and '-' are allowed",
            trimmed
        );
    }
    Ok(())
}

/// Detects SCS Workshop Uploader (`mod_tools.exe`).
pub fn detect_scs_uploader_path(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        if validate_executable_path(path, "scs_uploader_path").is_ok() {
            return Some(path.to_path_buf());
        }
        return None;
    }
    let default_path = PathBuf::from(DEFAULT_SCS_UPLOADER_PATH);
    if default_path.is_file() {
        Some(default_path)
    } else {
        None
    }
}

/// Detects `steamcmd.exe` from an explicit path, `PATH`, or common Windows install locations.
pub fn detect_steamcmd_path(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        if validate_executable_path(path, "steamcmd_path").is_ok() {
            return Some(path.to_path_buf());
        }
        return None;
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("steamcmd.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let profile_dir = PathBuf::from(profile);
        for rel in [
            Path::new("Documents").join("SteamCMD").join("steamcmd.exe"),
            Path::new("steamcmd").join("steamcmd.exe"),
        ] {
            let candidate = profile_dir.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for raw in COMMON_STEAMCMD_PATHS {
        let candidate = PathBuf::from(raw);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

/// Detects a per-mod preview image at `<local_repo>\ETS2\previews\<folder_name>.jpg` (or `.png`).
pub fn detect_preview_image(local_repo: &Path, folder_name: &str) -> Option<PathBuf> {
    if folder_name.is_empty()
        || !folder_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }

    let search_dirs = [
        local_repo.join("ETS2").join("previews"),
        local_repo.join("previews"),
    ];
    for dir in search_dirs {
        for ext in ["jpg", "jpeg", "png"] {
            let candidate = dir.join(format!("{folder_name}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Updates `- Compatible with ETS2 <old>` -> `- Compatible with ETS2 <target_version>`
/// in a live Steam Workshop description while preserving all extra intro paragraphs, links, and line endings.
/// Also repairs descriptions that accidentally contain literal `\n` sequences with zero real newlines.
pub fn rebase_steam_description_with_bus(
    live_description: &str,
    target_version: &str,
    include_bus_line: bool,
) -> String {
    let repaired;
    let source = if !live_description.contains('\n') && live_description.contains(r"\n") {
        repaired = live_description.replace(r"\n", "\n").replace(r"\t", "\t");
        repaired.as_str()
    } else {
        live_description
    };
    update_description_text_with_bus(source, target_version, include_bus_line).0
}

fn escape_vdf_single_line(raw: &str) -> String {
    let normalized = raw.replace("\r\n", " ").replace(['\r', '\n'], " ");
    let mut out = String::with_capacity(normalized.len() + 16);
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

/// Escapes a multiline VDF value (`description`): escapes `\` and `"`, normalizes CRLF -> LF,
/// and preserves real literal newlines (`\n`) because SteamCMD does NOT unescape `\\n`.
fn escape_vdf_multiline(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len() + 16);
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

/// Generates a valid Valve SteamCMD Workshop `.vdf` manifest for updating an existing ETS2 item.
/// Omits `title` and `visibility` (and `previewfile` unless provided) so Steam preserves existing metadata.
pub fn generate_workshop_vdf(
    published_file_id: &str,
    content_folder: &str,
    description: &str,
    changenote: &str,
    preview_file: Option<&str>,
) -> String {
    let preview_line = match preview_file {
        Some(path) if !path.trim().is_empty() => format!(
            "    \"previewfile\"     \"{}\"\n",
            escape_vdf_single_line(path)
        ),
        _ => String::new(),
    };

    format!(
        "\"workshopitem\"\n{{\n    \"appid\"           \"{app_id}\"\n    \"publishedfileid\" \"{id}\"\n    \"contentfolder\"   \"{folder}\"\n{preview_line}    \"description\"     \"{desc}\"\n    \"changenote\"      \"{note}\"\n}}\n",
        app_id = ETS2_APP_ID,
        id = escape_vdf_single_line(published_file_id),
        folder = escape_vdf_single_line(content_folder),
        preview_line = preview_line,
        desc = escape_vdf_multiline(description),
        note = escape_vdf_single_line(changenote),
    )
}

fn natural_sort_key(folder_name: &str) -> (u8, u64, String) {
    if let Some(caps) = multiplier_regex().captures(folder_name) {
        if let Ok(n) = caps[1].parse::<u64>() {
            return (0, n, folder_name.to_lowercase());
        }
    }
    (1, u64::MAX, folder_name.to_lowercase())
}

pub fn sort_upload_plans_naturally(plans: &mut [UploadModPlan]) {
    plans.sort_by_key(|a| natural_sort_key(&a.folder_name));
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_upload_plan(
    workshop_mods: &[WorkshopMod],
    local_repo: &Path,
    steam_user: &str,
    target_version: &str,
    changenote: Option<&str>,
    selected_mods: Option<&[String]>,
    explicit_steamcmd: Option<&Path>,
    explicit_scs_uploader: Option<&Path>,
    include_preview: bool,
) -> Result<UploadPreview> {
    validate_local_repo_path(local_repo)?;

    let local_mods = scan_local_repo(local_repo)?;
    let note = changenote
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("Updated for ETS2 {target_version}"));

    let wanted: Option<HashSet<String>> = selected_mods.and_then(|list| {
        let set: HashSet<String> = list
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if set.is_empty() {
            None
        } else {
            Some(set)
        }
    });

    let mut plans = Vec::new();
    for wmod in workshop_mods {
        let Some(local) = match_local_mod(wmod, &local_mods) else {
            continue;
        };

        if let Some(ref filter_set) = wanted {
            let folder_match = filter_set.contains(&local.folder_name.to_lowercase());
            let id_match = filter_set.contains(&wmod.published_file_id.to_lowercase());
            if !folder_match && !id_match {
                continue;
            }
        }

        let has_bus_economy = local
            .path
            .join("universal")
            .join("def")
            .join("bus_economy_data.sii")
            .is_file();
        let updated_description = rebase_steam_description_with_bus(
            &wmod.description,
            target_version,
            has_bus_economy,
        );
        let description_changed = updated_description != wmod.description;
        let content_folder_str = local.path.display().to_string();
        let preview_file = detect_preview_image(local_repo, &local.folder_name)
            .map(|p| p.display().to_string());
        let vdf_preview = if include_preview {
            preview_file.as_deref()
        } else {
            None
        };
        let vdf_content = generate_workshop_vdf(
            &wmod.published_file_id,
            &content_folder_str,
            &updated_description,
            &note,
            vdf_preview,
        );

        plans.push(UploadModPlan {
            published_file_id: wmod.published_file_id.clone(),
            title: wmod.title.clone(),
            folder_name: local.folder_name.clone(),
            content_folder: local.path.clone(),
            preview_file,
            current_workshop_version: wmod.supported_versions.first().cloned(),
            local_version: local.compatible_versions.first().cloned(),
            updated_description,
            description_changed,
            changenote: note.clone(),
            vdf_content,
        });
    }

    sort_upload_plans_naturally(&mut plans);

    Ok(UploadPreview {
        target_version: target_version.to_string(),
        changenote: note,
        steam_user: steam_user.to_string(),
        local_repo: local_repo.to_path_buf(),
        scs_uploader_path: detect_scs_uploader_path(explicit_scs_uploader),
        steamcmd_path: detect_steamcmd_path(explicit_steamcmd),
        mods: plans,
    })
}

fn classify_steamcmd_output(
    exit_ok: bool,
    combined_output: &str,
    steam_login: &str,
) -> (UploadStatus, String) {
    let lower = combined_output.to_lowercase();
    if exit_ok && lower.contains("success.") {
        return (
            UploadStatus::Success,
            "Uploaded to Steam Workshop successfully.".to_string(),
        );
    }

    if lower.contains("steam guard")
        || lower.contains("two-factor")
        || lower.contains("invalid password")
        || lower.contains("login failure")
        || lower.contains("cached credentials")
        || lower.contains("password:")
    {
        return (
            UploadStatus::AuthRequired,
            format!(
                "SteamCMD authentication required. Run `steamcmd +login {steam_login} +quit` once interactively to cache your login token."
            ),
        );
    }

    (
        UploadStatus::Failed,
        "SteamCMD upload failed. Inspect output excerpt for details.".to_string(),
    )
}

fn trim_output_excerpt(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    const MAX_CHARS: usize = 600;
    if trimmed.chars().count() <= MAX_CHARS {
        Some(trimmed.to_string())
    } else {
        let tail: String = trimmed
            .chars()
            .rev()
            .take(MAX_CHARS)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        Some(format!("...{tail}"))
    }
}

/// Runs `steamcmd +login <steam_login> +workshop_build_item <vdf> +quit` for each planned mod.
/// Never accepts or logs passwords; relies on SteamCMD's cached login session.
pub fn run_steamcmd_uploads(
    preview: &UploadPreview,
    steam_login: &str,
    explicit_steamcmd: Option<&Path>,
    dry_run: bool,
) -> Result<UploadApplyResult> {
    validate_steam_login(steam_login)?;

    let steamcmd_path = if let Some(p) = explicit_steamcmd {
        if !dry_run {
            validate_executable_path(p, "steamcmd_path")?;
        }
        Some(p.to_path_buf())
    } else {
        preview.steamcmd_path.clone()
    };

    if !dry_run {
        let Some(ref exe) = steamcmd_path else {
            bail!(
                "steamcmd.exe not found. Install SteamCMD or pass --steamcmd-path, or use Launch SCS Uploader instead."
            );
        };
        validate_executable_path(exe, "steamcmd_path")?;
    }

    let mut outcomes = Vec::new();
    let mut succeeded_count = 0usize;
    let mut failed_count = 0usize;

    for (idx, plan) in preview.mods.iter().enumerate() {
        if dry_run {
            succeeded_count += 1;
            outcomes.push(UploadOutcome {
                published_file_id: plan.published_file_id.clone(),
                title: plan.title.clone(),
                folder_name: plan.folder_name.clone(),
                status: UploadStatus::DryRun,
                message: format!(
                    "Dry run: would upload {} ({}) with changenote \"{}\"",
                    plan.folder_name, plan.published_file_id, plan.changenote
                ),
                output_excerpt: None,
            });
            continue;
        }

        let exe = steamcmd_path
            .as_ref()
            .expect("validated steamcmd_path for non-dry-run");
        let vdf_path = std::env::temp_dir().join(format!(
            "ets2_workshop_{}_{}_{}.vdf",
            std::process::id(),
            idx,
            plan.published_file_id
        ));
        fs::write(&vdf_path, &plan.vdf_content)
            .with_context(|| format!("Failed to write temporary VDF {}", vdf_path.display()))?;

        let cmd_result = Command::new(exe)
            .arg("+login")
            .arg(steam_login.trim())
            .arg("+workshop_build_item")
            .arg(&vdf_path)
            .arg("+quit")
            .stdin(Stdio::null())
            .output();

        // Always clean up temp VDF file
        let _ = fs::remove_file(&vdf_path);

        match cmd_result {
            Ok(output) => {
                let combined = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                let (status, message) =
                    classify_steamcmd_output(output.status.success(), &combined, steam_login);
                if status == UploadStatus::Success {
                    succeeded_count += 1;
                } else {
                    failed_count += 1;
                }
                outcomes.push(UploadOutcome {
                    published_file_id: plan.published_file_id.clone(),
                    title: plan.title.clone(),
                    folder_name: plan.folder_name.clone(),
                    status,
                    message,
                    output_excerpt: trim_output_excerpt(&combined),
                });
            }
            Err(err) => {
                failed_count += 1;
                outcomes.push(UploadOutcome {
                    published_file_id: plan.published_file_id.clone(),
                    title: plan.title.clone(),
                    folder_name: plan.folder_name.clone(),
                    status: UploadStatus::Failed,
                    message: format!("Failed to launch steamcmd: {err}"),
                    output_excerpt: None,
                });
            }
        }
    }

    Ok(UploadApplyResult {
        dry_run,
        target_version: preview.target_version.clone(),
        changenote: preview.changenote.clone(),
        steam_login: steam_login.trim().to_string(),
        steamcmd_path,
        outcomes,
        succeeded_count,
        failed_count,
    })
}

/// Spawns SCS Workshop Uploader (`mod_tools.exe`) detached after validating the executable path.
pub fn launch_scs_uploader(path: &Path) -> Result<()> {
    validate_executable_path(path, "scs_uploader_path")?;
    let mut cmd = Command::new(path);
    if let Some(parent) = path.parent() {
        cmd.current_dir(parent);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("Failed to launch SCS Workshop Uploader at {}", path.display()))?;
    Ok(())
}

pub fn render_upload_preview_cli(preview: &UploadPreview) -> String {
    let mut out = String::new();
    out.push_str(&format!("Target ETS2 version : {}\n", preview.target_version));
    out.push_str(&format!("Changenote          : {}\n", preview.changenote));
    out.push_str(&format!(
        "SCS Uploader        : {}\n",
        preview
            .scs_uploader_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not Found".to_string())
    ));
    out.push_str(&format!(
        "SteamCMD            : {}\n\n",
        preview
            .steamcmd_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not Found".to_string())
    ));

    if preview.mods.is_empty() {
        out.push_str("No matched mods in upload plan.\n");
        return out;
    }

    for m in &preview.mods {
        out.push_str(&format!(
            "=== {} (ID: {} | {}) ===\n",
            m.folder_name, m.published_file_id, m.title
        ));
        out.push_str(&format!("  Content Folder : {}\n", m.content_folder.display()));
        out.push_str(&format!(
            "  Workshop -> Local : {} -> {}\n",
            m.current_workshop_version.as_deref().unwrap_or("-"),
            m.local_version.as_deref().unwrap_or("-")
        ));
        out.push_str("  VDF:\n");
        for line in m.vdf_content.lines() {
            out.push_str(&format!("    {line}\n"));
        }
        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_escaped_vdf_without_title_preview_or_visibility() {
        let vdf = generate_workshop_vdf(
            "2933707467",
            r"C:\path\to\ETS2-ATS-XP-Mods\ETS2\ETS2-2X-MOD",
            "Intro line with \"quotes\"\r\n- Compatible with ETS2 1.62.4.2s",
            "Updated for ETS2 1.62.4.2s",
            None,
        );

        assert!(vdf.contains("\"appid\"           \"227300\""));
        assert!(vdf.contains("\"publishedfileid\" \"2933707467\""));
        assert!(vdf.contains(
            r#""contentfolder"   "C:\\path\\to\\ETS2-ATS-XP-Mods\\ETS2\\ETS2-2X-MOD""#
        ));
        assert!(vdf.contains(
            "\"description\"     \"Intro line with \\\"quotes\\\"\n- Compatible with ETS2 1.62.4.2s\""
        ));
        assert!(!vdf.contains(r"\n"));
        assert!(vdf.contains("\"changenote\"      \"Updated for ETS2 1.62.4.2s\""));
        assert!(!vdf.contains("\"title\""));
        assert!(!vdf.contains("\"previewfile\""));
        assert!(!vdf.contains("\"visibility\""));

        let vdf_with_preview = generate_workshop_vdf(
            "2933707467",
            r"C:\path\to\ETS2-ATS-XP-Mods\ETS2\ETS2-2X-MOD",
            "Desc",
            "Note",
            Some(r"C:\path\to\ETS2-ATS-XP-Mods\ETS2\previews\ETS2-2X-MOD.jpg"),
        );
        assert!(vdf_with_preview.contains(
            r#""previewfile"     "C:\\path\\to\\ETS2-ATS-XP-Mods\\ETS2\\previews\\ETS2-2X-MOD.jpg""#
        ));
    }

    #[test]
    fn repairs_literal_backslash_n_in_live_steam_description() {
        let broken = r"Author: penu\n\nThis mod doubles XP.\n- Compatible with ETS2 1.61.1.0s";
        let fixed = rebase_steam_description_with_bus(broken, "1.62.4.2s", false);
        assert!(!fixed.contains(r"\n"));
        assert_eq!(
            fixed,
            "Author: penu\n\nThis mod doubles XP.\n- Compatible with ETS2 1.62.4.2s"
        );
    }

    #[test]
    fn rebases_live_steam_description_preserving_extra_intro_paragraphs() {
        let live_desc = "Doubles your XP gain in Euro Truck Simulator 2!\r\n\r\nFeatures:\r\n- 2x delivery XP\r\n- Compatible with ETS2 1.61.1.0s\r\n\r\nGitHub: https://github.com/penu01/ETS2-ATS-XP-Mods/tree/main/ETS2/ETS2-2X-MOD";
        let updated = rebase_steam_description_with_bus(live_desc, "1.62.4.2s", false);

        assert!(updated.starts_with("Doubles your XP gain in Euro Truck Simulator 2!\r\n\r\nFeatures:"));
        assert!(updated.contains("- Compatible with ETS2 1.62.4.2s\r\n"));
        assert!(!updated.contains("1.61.1.0s"));
        assert!(updated.contains("GitHub: https://github.com/penu01/ETS2-ATS-XP-Mods"));
    }

    #[test]
    fn sorts_upload_plans_naturally_by_multiplier() {
        let make_plan = |folder: &str| UploadModPlan {
            published_file_id: "1".to_string(),
            title: folder.to_string(),
            folder_name: folder.to_string(),
            content_folder: PathBuf::from(folder),
            preview_file: None,
            current_workshop_version: None,
            local_version: None,
            updated_description: String::new(),
            description_changed: false,
            changenote: String::new(),
            vdf_content: String::new(),
        };

        let mut plans = vec![
            make_plan("ETS2-1000X-MOD"),
            make_plan("ETS2-10X-MOD"),
            make_plan("ETS2-2X-MOD"),
            make_plan("ETS2-100X-MOD"),
            make_plan("ETS2-5X-MOD"),
            make_plan("ETS2-4X-MOD"),
        ];
        sort_upload_plans_naturally(&mut plans);

        let ordered: Vec<&str> = plans.iter().map(|p| p.folder_name.as_str()).collect();
        assert_eq!(
            ordered,
            vec![
                "ETS2-2X-MOD",
                "ETS2-4X-MOD",
                "ETS2-5X-MOD",
                "ETS2-10X-MOD",
                "ETS2-100X-MOD",
                "ETS2-1000X-MOD"
            ]
        );
    }

    #[test]
    fn validates_executable_paths_and_rejects_unc_and_non_exe() {
        assert!(validate_executable_path(Path::new(r"\\evil\share\steamcmd.exe"), "steamcmd").is_err());
        assert!(validate_executable_path(Path::new("//evil/share/mod_tools.exe"), "scs").is_err());
        assert!(validate_executable_path(Path::new(r"C:\Windows\notepad.txt"), "scs").is_err());
        assert!(validate_steam_login("penu01").is_ok());
        assert!(validate_steam_login("bad user +quit").is_err());
    }

    #[test]
    fn classifies_steamcmd_outputs() {
        let (st1, _) = classify_steamcmd_output(true, "Uploading content...\nSuccess.\n", "penu01");
        assert_eq!(st1, UploadStatus::Success);

        let (st2, msg2) = classify_steamcmd_output(
            false,
            "Logging in user 'penu01' to Steam Public...Steam Guard code:",
            "penu01",
        );
        assert_eq!(st2, UploadStatus::AuthRequired);
        assert!(msg2.contains("steamcmd +login penu01 +quit"));

        let (st3, _) = classify_steamcmd_output(false, "ERROR! Failed to update item (2)", "penu01");
        assert_eq!(st3, UploadStatus::Failed);
    }
}
