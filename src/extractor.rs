use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

use crate::local_mods::validate_local_repo_path;
use crate::models::ExtractResult;

pub const DEFAULT_GAME_DIR: &str =
    r"C:\Program Files (x86)\Steam\steamapps\common\Euro Truck Simulator 2";

pub fn resolve_default_game_dir(explicit: Option<PathBuf>) -> PathBuf {
    explicit.unwrap_or_else(|| PathBuf::from(DEFAULT_GAME_DIR))
}

pub fn resolve_default_extractor_dir(
    explicit: Option<PathBuf>,
    local_repo: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return Some(dir);
    }
    local_repo.map(|repo| repo.join("extractor"))
}

/// Compares two files for exact byte equality (size short-circuit + 64KB chunked read).
pub fn files_identical(a: &Path, b: &Path) -> Result<bool> {
    let meta_a = fs::metadata(a).with_context(|| format!("Failed to stat {}", a.display()))?;
    let meta_b = fs::metadata(b).with_context(|| format!("Failed to stat {}", b.display()))?;
    if meta_a.len() != meta_b.len() {
        return Ok(false);
    }

    let mut ra = BufReader::new(File::open(a)?);
    let mut rb = BufReader::new(File::open(b)?);
    let mut buf_a = [0u8; 65536];
    let mut buf_b = [0u8; 65536];

    loop {
        let na = ra.read(&mut buf_a)?;
        if na == 0 {
            return Ok(true);
        }
        rb.read_exact(&mut buf_b[..na])?;
        if buf_a[..na] != buf_b[..na] {
            return Ok(false);
        }
    }
}

/// Copies `<game_dir>/def.scs` to `<extractor_dir>/def.scs` if missing or different.
/// Never modifies the original `<game_dir>/def.scs`.
pub fn sync_def_scs_backup(game_dir: &Path, extractor_dir: &Path) -> Result<(PathBuf, PathBuf, bool)> {
    validate_local_repo_path(game_dir).context("Invalid game_dir")?;
    validate_local_repo_path(extractor_dir).context("Invalid extractor_dir")?;

    let game_def_path = game_dir.join("def.scs");
    if !game_def_path.is_file() {
        bail!("Game def.scs not found at {}", game_def_path.display());
    }

    let backup_def_path = extractor_dir.join("def.scs");
    let needs_copy = if backup_def_path.is_file() {
        !files_identical(&game_def_path, &backup_def_path)?
    } else {
        true
    };

    if needs_copy {
        fs::copy(&game_def_path, &backup_def_path).with_context(|| {
            format!(
                "Failed to copy {} to {}",
                game_def_path.display(),
                backup_def_path.display()
            )
        })?;
    }

    Ok((game_def_path, backup_def_path, needs_copy))
}

/// Backs up `def.scs` from `game_dir` into `extractor_dir` (if missing or changed)
/// and runs `scs_extractor.exe` non-interactively to extract `def/economy_data.sii`.
pub fn extract_def_scs(game_dir: &Path, extractor_dir: &Path) -> Result<ExtractResult> {
    let (game_def_path, backup_def_path, backup_updated) =
        sync_def_scs_backup(game_dir, extractor_dir)?;

    let extractor_exe = extractor_dir.join("scs_extractor.exe");
    if !extractor_exe.is_file() {
        bail!(
            "scs_extractor.exe not found at {}",
            extractor_exe.display()
        );
    }

    let output = Command::new(&extractor_exe)
        .arg(&backup_def_path)
        .arg(extractor_dir)
        .current_dir(extractor_dir)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("Failed to execute {}", extractor_exe.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        bail!(
            "scs_extractor.exe exited with {}: {} {}",
            output.status,
            stdout.trim(),
            stderr.trim()
        );
    }

    let extracted_economy_path = extractor_dir.join("def").join("economy_data.sii");
    if !extracted_economy_path.is_file() {
        bail!(
            "Extraction completed but {} was not found",
            extracted_economy_path.display()
        );
    }

    let extracted_bytes = fs::metadata(&extracted_economy_path)
        .with_context(|| format!("Failed to stat {}", extracted_economy_path.display()))?
        .len();

    Ok(ExtractResult {
        game_def_path,
        backup_def_path,
        extracted_economy_path,
        backup_updated,
        extracted_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unc_paths_for_game_and_extractor_dirs() {
        let temp_dir = std::env::temp_dir();
        assert!(sync_def_scs_backup(Path::new(r"\\evil\share\ets2"), &temp_dir).is_err());
        assert!(sync_def_scs_backup(&temp_dir, Path::new("//evil/share/extractor")).is_err());
    }

    #[test]
    fn sync_def_scs_backup_copies_skips_and_updates() {
        let base = std::env::temp_dir().join(format!("mod_updater_ext_{}", std::process::id()));
        let game_dir = base.join("game");
        let ext_dir = base.join("extractor");
        fs::create_dir_all(&game_dir).expect("create game dir");
        fs::create_dir_all(&ext_dir).expect("create ext dir");

        let game_def = game_dir.join("def.scs");
        fs::write(&game_def, b"SCS#v1-payload").expect("write game def");

        // 1. Missing backup -> copies
        let (_, backup_path, updated1) =
            sync_def_scs_backup(&game_dir, &ext_dir).expect("first sync");
        assert!(updated1);
        assert_eq!(fs::read(&backup_path).expect("read backup"), b"SCS#v1-payload");

        // 2. Identical backup -> skips copy
        let (_, _, updated2) = sync_def_scs_backup(&game_dir, &ext_dir).expect("second sync");
        assert!(!updated2);

        // 3. Changed game def.scs -> updates backup
        fs::write(&game_def, b"SCS#v2-new-payload").expect("update game def");
        let (_, _, updated3) = sync_def_scs_backup(&game_dir, &ext_dir).expect("third sync");
        assert!(updated3);
        assert_eq!(
            fs::read(&backup_path).expect("read updated backup"),
            b"SCS#v2-new-payload"
        );

        let _ = fs::remove_dir_all(&base);
    }
}
