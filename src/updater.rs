use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use regex::Regex;

use crate::local_mods::{scan_local_repo, validate_local_repo_path};
use crate::models::{
    ChangeKind, DescriptionChange, LocalModInfo, ModApplyOutcome, ModUpdatePreview, SiiChange,
    UpdateApplyResult, UpdatePreview, XpOverride,
};

const CURRENCY_KEYS: &[&str] = &[
    "currency_code[]",
    "currency_ratio[]",
    "currency_sign1[]",
    "currency_sign2[]",
    "currency_sign3[]",
];

fn description_version_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(compatible\s+with\s+ets2\s+v?)(\d+\.\d+(?:\.(?:\d+|[*x]))*s?)")
            .expect("valid description version regex")
    })
}

fn faster_xp_line_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^\s*-\s*\d+x\s+faster\s+xp\s+gain\b")
            .expect("valid faster xp line regex")
    })
}

fn folder_multiplier_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+)x").expect("valid folder multiplier regex"))
}

pub const BUS_DESCRIPTION_LINE: &str = "- Supports both Truck and Bus (Coaches) XP";
pub const VANILLA_BUS_EXP_SATISFACTION: &str = "1.0";
pub const VANILLA_BUS_EXP_SATISFACTION_FACTOR: &str = "0.01";

/// Parses the numeric XP multiplier from a mod folder name (e.g. `ETS2-2X-MOD` -> `Some(2)`).
pub fn parse_mod_multiplier(folder_name: &str) -> Option<u32> {
    let caps = folder_multiplier_regex().captures(folder_name)?;
    caps[1].parse::<u32>().ok().filter(|&n| n > 0)
}

/// Computes Bus/Coaches XP parameters for multiplier `N`:
/// - `exp_satisfaction = N` (e.g. `2.0`, `1000.0`)
/// - `exp_satisfaction_factor = (1.5 * N - 1.0) / 50.0` (e.g. `0.04`, `29.98`)
pub fn compute_bus_xp_values(multiplier: u32) -> (String, String) {
    let n = f64::from(multiplier);
    let exp_satisfaction = format!("{n:.1}");
    let exp_satisfaction_factor = format!("{:.2}", (1.5 * n - 1.0) / 50.0);
    (exp_satisfaction, exp_satisfaction_factor)
}

pub fn is_xp_override_key(key: &str) -> bool {
    key == "free_roam_report_limit" || key.starts_with("exp_")
}

#[derive(Debug, Clone)]
struct ParsedLine<'a> {
    key: &'a str,
    is_array: bool,
    value: &'a str,
    value_start: usize,
    value_end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CurrencyEntry {
    code: String,
    ratio: String,
    sign1: String,
    sign2: String,
    sign3: String,
}

#[derive(Debug, Default)]
struct ParsedEconomy {
    /// Ordered scalar keys (non-array)
    scalar_order: Vec<String>,
    scalars: HashMap<String, String>,
    /// Full raw lines (without trailing CR/LF) for scalar keys, preserving inline comments
    scalar_lines: HashMap<String, String>,
    /// Non-currency array keys
    array_order: Vec<String>,
    arrays: HashMap<String, Vec<String>>,
    /// Parsed currency entries in appearance order
    currencies: Vec<CurrencyEntry>,
}

fn strip_inline_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut in_quotes = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => in_quotes = !in_quotes,
            b'#' if !in_quotes => return &s[..i],
            b'/' if !in_quotes && i + 1 < bytes.len() && bytes[i + 1] == b'/' => return &s[..i],
            _ => {}
        }
        i += 1;
    }
    s
}

fn parse_sii_line(line: &str) -> Option<ParsedLine<'_>> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("//")
        || trimmed.starts_with('{')
        || trimmed.starts_with('}')
        || trimmed.starts_with("SiiNunit")
        || trimmed.starts_with("economy_data")
    {
        return None;
    }

    let colon_idx = line.find(':')?;
    let key = line[..colon_idx].trim();
    if key.is_empty() || key.contains(' ') {
        return None;
    }

    let after_colon = &line[colon_idx + 1..];
    let without_comment = strip_inline_comment(after_colon);
    let value = without_comment.trim();
    if value.is_empty() {
        return None;
    }

    let rel_start = without_comment.find(value)?;
    let value_start = colon_idx + 1 + rel_start;
    let value_end = value_start + value.len();

    let is_array = key.ends_with("[]");
    Some(ParsedLine {
        key,
        is_array,
        value,
        value_start,
        value_end,
    })
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn parse_economy_sii(content: &str) -> ParsedEconomy {
    let mut parsed = ParsedEconomy::default();
    let mut codes = Vec::new();
    let mut ratios = Vec::new();
    let mut signs1 = Vec::new();
    let mut signs2 = Vec::new();
    let mut signs3 = Vec::new();

    for raw_line in content.lines() {
        let Some(pl) = parse_sii_line(raw_line) else {
            continue;
        };

        if CURRENCY_KEYS.contains(&pl.key) {
            match pl.key {
                "currency_code[]" => codes.push(unquote(pl.value)),
                "currency_ratio[]" => ratios.push(pl.value.to_string()),
                "currency_sign1[]" => signs1.push(pl.value.to_string()),
                "currency_sign2[]" => signs2.push(pl.value.to_string()),
                "currency_sign3[]" => signs3.push(pl.value.to_string()),
                _ => {}
            }
            continue;
        }

        if pl.is_array {
            if !parsed.arrays.contains_key(pl.key) {
                parsed.array_order.push(pl.key.to_string());
            }
            parsed
                .arrays
                .entry(pl.key.to_string())
                .or_default()
                .push(pl.value.to_string());
        } else {
            if !parsed.scalars.contains_key(pl.key) {
                parsed.scalar_order.push(pl.key.to_string());
            }
            parsed
                .scalars
                .insert(pl.key.to_string(), pl.value.to_string());
            parsed
                .scalar_lines
                .insert(pl.key.to_string(), raw_line.to_string());
        }
    }

    for (idx, code) in codes.into_iter().enumerate() {
        parsed.currencies.push(CurrencyEntry {
            code,
            ratio: ratios.get(idx).cloned().unwrap_or_default(),
            sign1: signs1.get(idx).cloned().unwrap_or_default(),
            sign2: signs2.get(idx).cloned().unwrap_or_default(),
            sign3: signs3.get(idx).cloned().unwrap_or_default(),
        });
    }

    parsed
}

fn detect_line_ending(content: &str) -> &'static str {
    let crlf_count = content.matches("\r\n").count();
    let total_lf = content.matches('\n').count();
    let lf_only = total_lf.saturating_sub(crlf_count);
    if crlf_count > lf_only {
        "\r\n"
    } else {
        "\n"
    }
}

/// Rebases `vanilla_content` by applying only the mod's XP override lines (`free_roam_report_limit`
/// and `exp_*`), preserving each mod's custom inline comments (e.g. `# 100x of base (1.0)`) and
/// dominant line ending while bringing in all vanilla updates.
pub fn rebase_economy_sii(vanilla_content: &str, mod_content: &str) -> String {
    let mod_parsed = parse_economy_sii(mod_content);
    let eol = detect_line_ending(mod_content);
    let has_trailing_newline = vanilla_content.ends_with('\n');

    let mut out_lines: Vec<String> = Vec::new();
    for raw_line in vanilla_content.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if let Some(pl) = parse_sii_line(line) {
            if !pl.is_array && is_xp_override_key(pl.key) {
                if let Some(mod_val) = mod_parsed.scalars.get(pl.key) {
                    if mod_val != pl.value {
                        if let Some(mod_full_line) = mod_parsed.scalar_lines.get(pl.key) {
                            out_lines.push(mod_full_line.clone());
                            continue;
                        }
                        let mut replaced = String::with_capacity(line.len() + mod_val.len());
                        replaced.push_str(&line[..pl.value_start]);
                        replaced.push_str(mod_val);
                        replaced.push_str(&line[pl.value_end..]);
                        out_lines.push(replaced);
                        continue;
                    }
                }
            }
        }
        out_lines.push(line.to_string());
    }

    let joined = out_lines.join(eol);
    if has_trailing_newline && !joined.ends_with(eol) {
        format!("{joined}{eol}")
    } else {
        joined
    }
}

/// Rebases or creates `bus_economy_data.sii` from the fresh vanilla file.
/// Preserves existing `exp_satisfaction` and `exp_satisfaction_factor` if present in the mod,
/// otherwise computes them from `multiplier` and inserts a clean commented block inside
/// `bus_economy_data : bus_economy.data {`.
pub fn rebase_bus_economy_sii(
    vanilla_bus_content: &str,
    existing_mod_bus_content: Option<&str>,
    multiplier: Option<u32>,
) -> Result<String> {
    let existing_parsed = existing_mod_bus_content.map(parse_economy_sii);
    let computed = multiplier.map(compute_bus_xp_values);

    let sat_line = existing_parsed
        .as_ref()
        .and_then(|p| p.scalar_lines.get("exp_satisfaction").cloned())
        .or_else(|| {
            computed
                .as_ref()
                .map(|(sat, _)| format!("\texp_satisfaction: {sat}"))
        })
        .context("Cannot determine exp_satisfaction without existing mod bus_economy_data.sii or multiplier")?;

    let factor_line = existing_parsed
        .as_ref()
        .and_then(|p| p.scalar_lines.get("exp_satisfaction_factor").cloned())
        .or_else(|| {
            computed
                .as_ref()
                .map(|(_, fac)| format!("\texp_satisfaction_factor: {fac}"))
        })
        .context("Cannot determine exp_satisfaction_factor without existing mod bus_economy_data.sii or multiplier")?;

    let eol = existing_mod_bus_content
        .map(detect_line_ending)
        .unwrap_or_else(|| detect_line_ending(vanilla_bus_content));
    let has_trailing_newline = vanilla_bus_content.ends_with('\n');

    let mut replaced_sat = false;
    let mut replaced_factor = false;
    let mut out_lines: Vec<String> = Vec::new();

    for raw_line in vanilla_bus_content.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if let Some(pl) = parse_sii_line(line) {
            if !pl.is_array && pl.key == "exp_satisfaction" {
                out_lines.push(sat_line.clone());
                replaced_sat = true;
                continue;
            }
            if !pl.is_array && pl.key == "exp_satisfaction_factor" {
                out_lines.push(factor_line.clone());
                replaced_factor = true;
                continue;
            }
        }
        out_lines.push(line.to_string());
    }

    // If vanilla bus_economy_data.sii omits exp_satisfaction / exp_satisfaction_factor (the default in 1.62),
    // insert a clean commented block right inside `bus_economy_data : bus_economy.data {`.
    if !replaced_sat || !replaced_factor {
        let mut insert_idx: Option<usize> = None;
        let mut saw_bus_header = false;
        for (idx, line) in out_lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("bus_economy_data") {
                saw_bus_header = true;
                if trimmed.contains('{') {
                    insert_idx = Some(idx + 1);
                    break;
                }
            } else if saw_bus_header && trimmed.starts_with('{') {
                insert_idx = Some(idx + 1);
                break;
            }
        }

        let pos = insert_idx.context("Could not find 'bus_economy_data' block in vanilla bus_economy_data.sii")?;
        let mut block = Vec::new();
        let header_comment = match multiplier {
            Some(n) => format!("\t# Bus / Coaches XP multiplier ({n}X)"),
            None => "\t# Bus / Coaches XP overrides".to_string(),
        };
        block.push(header_comment);
        if !replaced_sat {
            block.push(sat_line);
        }
        if !replaced_factor {
            block.push(factor_line);
        }
        block.push(String::new());
        out_lines.splice(pos..pos, block);
    }

    let joined = out_lines.join(eol);
    if has_trailing_newline && !joined.ends_with(eol) {
        Ok(format!("{joined}{eol}"))
    } else {
        Ok(joined)
    }
}

/// Computes Bus Economy status, vanilla changes, and Bus XP overrides for a single mod.
fn analyze_bus_economy(
    vanilla_bus_content: Option<&str>,
    existing_mod_bus_content: Option<&str>,
    multiplier: Option<u32>,
) -> (String, Vec<SiiChange>, Vec<XpOverride>) {
    let Some(vanilla_bus) = vanilla_bus_content else {
        return ("unavailable".to_string(), Vec::new(), Vec::new());
    };

    match existing_mod_bus_content {
        None => {
            let Some(mult) = multiplier else {
                return ("unavailable".to_string(), Vec::new(), Vec::new());
            };
            let (sat, fac) = compute_bus_xp_values(mult);
            let overrides = vec![
                XpOverride {
                    key: "exp_satisfaction".to_string(),
                    vanilla_value: VANILLA_BUS_EXP_SATISFACTION.to_string(),
                    mod_value: sat,
                },
                XpOverride {
                    key: "exp_satisfaction_factor".to_string(),
                    vanilla_value: VANILLA_BUS_EXP_SATISFACTION_FACTOR.to_string(),
                    mod_value: fac,
                },
            ];
            ("create".to_string(), Vec::new(), overrides)
        }
        Some(mod_bus) => {
            let (vanilla_changes, _, _) = diff_economy_sii(vanilla_bus, mod_bus);
            let mod_parsed = parse_economy_sii(mod_bus);
            let computed = multiplier.map(compute_bus_xp_values);

            let sat_val = mod_parsed
                .scalars
                .get("exp_satisfaction")
                .cloned()
                .or_else(|| computed.as_ref().map(|(s, _)| s.clone()));
            let fac_val = mod_parsed
                .scalars
                .get("exp_satisfaction_factor")
                .cloned()
                .or_else(|| computed.as_ref().map(|(_, f)| f.clone()));

            let mut overrides = Vec::new();
            if let Some(v) = sat_val {
                overrides.push(XpOverride {
                    key: "exp_satisfaction".to_string(),
                    vanilla_value: VANILLA_BUS_EXP_SATISFACTION.to_string(),
                    mod_value: v,
                });
            }
            if let Some(v) = fac_val {
                overrides.push(XpOverride {
                    key: "exp_satisfaction_factor".to_string(),
                    vanilla_value: VANILLA_BUS_EXP_SATISFACTION_FACTOR.to_string(),
                    mod_value: v,
                });
            }

            let has_both_keys = mod_parsed.scalars.contains_key("exp_satisfaction")
                && mod_parsed.scalars.contains_key("exp_satisfaction_factor");
            let status = if vanilla_changes.is_empty() && has_both_keys {
                "up_to_date".to_string()
            } else {
                "update".to_string()
            };
            (status, vanilla_changes, overrides)
        }
    }
}

/// Computes the diff between fresh vanilla `economy_data.sii` and an existing mod `economy_data.sii`.
pub fn diff_economy_sii(
    vanilla_content: &str,
    mod_content: &str,
) -> (Vec<SiiChange>, Vec<XpOverride>, Vec<String>) {
    let vanilla = parse_economy_sii(vanilla_content);
    let mod_ec = parse_economy_sii(mod_content);

    let mut vanilla_changes = Vec::new();
    let mut preserved_xp = Vec::new();
    let mut new_vanilla_xp_keys = Vec::new();

    // 1. Scalar keys (separating XP overrides from vanilla parameters)
    for key in &vanilla.scalar_order {
        let v_val = &vanilla.scalars[key];
        if is_xp_override_key(key) {
            match mod_ec.scalars.get(key) {
                Some(m_val) if m_val != v_val => {
                    preserved_xp.push(XpOverride {
                        key: key.clone(),
                        vanilla_value: v_val.clone(),
                        mod_value: m_val.clone(),
                    });
                }
                Some(_) => {}
                None => {
                    new_vanilla_xp_keys.push(key.clone());
                }
            }
        } else {
            match mod_ec.scalars.get(key) {
                None => {
                    vanilla_changes.push(SiiChange {
                        kind: ChangeKind::Added,
                        key: key.clone(),
                        old_value: None,
                        new_value: Some(v_val.clone()),
                    });
                }
                Some(m_val) if m_val != v_val => {
                    vanilla_changes.push(SiiChange {
                        kind: ChangeKind::Changed,
                        key: key.clone(),
                        old_value: Some(m_val.clone()),
                        new_value: Some(v_val.clone()),
                    });
                }
                Some(_) => {}
            }
        }
    }

    // Removed non-XP scalar keys (present in mod, absent in vanilla)
    for key in &mod_ec.scalar_order {
        if !is_xp_override_key(key) && !vanilla.scalars.contains_key(key) {
            vanilla_changes.push(SiiChange {
                kind: ChangeKind::Removed,
                key: key.clone(),
                old_value: Some(mod_ec.scalars[key].clone()),
                new_value: None,
            });
        }
    }

    // 2. Non-currency array keys
    let mut seen_arrays = HashSet::new();
    for key in &vanilla.array_order {
        seen_arrays.insert(key.as_str());
        let v_vals = &vanilla.arrays[key];
        match mod_ec.arrays.get(key) {
            None => {
                vanilla_changes.push(SiiChange {
                    kind: ChangeKind::Added,
                    key: key.clone(),
                    old_value: None,
                    new_value: Some(format!("{} entries", v_vals.len())),
                });
            }
            Some(m_vals) if m_vals != v_vals => {
                vanilla_changes.push(SiiChange {
                    kind: ChangeKind::Changed,
                    key: key.clone(),
                    old_value: Some(format!("{} entries", m_vals.len())),
                    new_value: Some(format!("{} entries", v_vals.len())),
                });
            }
            Some(_) => {}
        }
    }
    for key in &mod_ec.array_order {
        if !seen_arrays.contains(key.as_str()) {
            vanilla_changes.push(SiiChange {
                kind: ChangeKind::Removed,
                key: key.clone(),
                old_value: Some(format!("{} entries", mod_ec.arrays[key].len())),
                new_value: None,
            });
        }
    }

    // 3. Currency entries grouped by currency code
    let mod_currencies: BTreeMap<&str, &CurrencyEntry> = mod_ec
        .currencies
        .iter()
        .map(|c| (c.code.as_str(), c))
        .collect();
    let vanilla_codes: HashSet<&str> = vanilla
        .currencies
        .iter()
        .map(|c| c.code.as_str())
        .collect();

    for v_cur in &vanilla.currencies {
        match mod_currencies.get(v_cur.code.as_str()) {
            None => {
                vanilla_changes.push(SiiChange {
                    kind: ChangeKind::Added,
                    key: format!("currency[{}]", v_cur.code),
                    old_value: None,
                    new_value: Some(format!(
                        "{} ({} / {} / {})",
                        v_cur.ratio, v_cur.sign1, v_cur.sign2, v_cur.sign3
                    )),
                });
            }
            Some(m_cur) => {
                if m_cur.ratio != v_cur.ratio {
                    vanilla_changes.push(SiiChange {
                        kind: ChangeKind::Changed,
                        key: format!("currency_ratio[{}]", v_cur.code),
                        old_value: Some(m_cur.ratio.clone()),
                        new_value: Some(v_cur.ratio.clone()),
                    });
                }
                if (m_cur.sign1 != v_cur.sign1)
                    || (m_cur.sign2 != v_cur.sign2)
                    || (m_cur.sign3 != v_cur.sign3)
                {
                    vanilla_changes.push(SiiChange {
                        kind: ChangeKind::Changed,
                        key: format!("currency_signs[{}]", v_cur.code),
                        old_value: Some(format!(
                            "{} / {} / {}",
                            m_cur.sign1, m_cur.sign2, m_cur.sign3
                        )),
                        new_value: Some(format!(
                            "{} / {} / {}",
                            v_cur.sign1, v_cur.sign2, v_cur.sign3
                        )),
                    });
                }
            }
        }
    }

    for m_cur in &mod_ec.currencies {
        if !vanilla_codes.contains(m_cur.code.as_str()) {
            vanilla_changes.push(SiiChange {
                kind: ChangeKind::Removed,
                key: format!("currency[{}]", m_cur.code),
                old_value: Some(format!(
                    "{} ({} / {} / {})",
                    m_cur.ratio, m_cur.sign1, m_cur.sign2, m_cur.sign3
                )),
                new_value: None,
            });
        }
    }

    (vanilla_changes, preserved_xp, new_vanilla_xp_keys)
}

/// Updates the ETS2 version line and, when `include_bus_line` is true and the text does not yet
/// mention `Bus`, inserts `- Supports both Truck and Bus (Coaches) XP` right after `- <N>x faster XP gain`.
pub fn update_description_text_with_bus(
    content: &str,
    target_version: &str,
    include_bus_line: bool,
) -> (String, Option<DescriptionChange>) {
    let eol = detect_line_ending(content);
    let has_trailing_newline = content.ends_with('\n');
    let re = description_version_regex();
    let faster_re = faster_xp_line_regex();

    let needs_bus_line = include_bus_line && !content.to_lowercase().contains("bus");
    let mut version_change: Option<DescriptionChange> = None;
    let mut bus_inserted = false;
    let mut out_lines = Vec::new();

    for raw_line in content.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let mut emitted = line.to_string();

        if version_change.is_none() {
            if let Some(caps) = re.captures(line) {
                let current_ver = &caps[2];
                if current_ver != target_version {
                    let new_line = re
                        .replace(line, |c: &regex::Captures<'_>| {
                            format!("{}{}", &c[1], target_version)
                        })
                        .into_owned();
                    version_change = Some(DescriptionChange {
                        old_line: line.to_string(),
                        new_line: new_line.clone(),
                    });
                    emitted = new_line;
                }
            }
        }

        out_lines.push(emitted.clone());

        if needs_bus_line && !bus_inserted && faster_re.is_match(line) {
            out_lines.push(BUS_DESCRIPTION_LINE.to_string());
            bus_inserted = true;
        }
    }

    let change = match (version_change, bus_inserted) {
        (Some(vc), false) => Some(vc),
        (Some(vc), true) => Some(DescriptionChange {
            old_line: vc.old_line,
            new_line: format!("{} | + {}", vc.new_line, BUS_DESCRIPTION_LINE),
        }),
        (None, true) => Some(DescriptionChange {
            old_line: "(missing Bus XP note)".to_string(),
            new_line: BUS_DESCRIPTION_LINE.to_string(),
        }),
        (None, false) => None,
    };

    let joined = out_lines.join(eol);
    let final_text = if has_trailing_newline && !joined.ends_with(eol) {
        format!("{joined}{eol}")
    } else {
        joined
    };
    (final_text, change)
}

fn resolve_mod_package_dir(mod_info: &LocalModInfo) -> PathBuf {
    if let Some(ref pkg) = mod_info.package_name {
        let candidate = mod_info.path.join(pkg);
        if candidate.is_dir() {
            return candidate;
        }
    }
    let universal = mod_info.path.join("universal");
    if universal.is_dir() {
        return universal;
    }
    mod_info.path.clone()
}

fn validate_vanilla_economy_path(path: &Path) -> Result<()> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        bail!("Invalid vanilla economy_data.sii path");
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        bail!(
            "Network/UNC paths are not allowed for vanilla economy_data.sii: {}",
            path.display()
        );
    }
    if !path.is_file() {
        bail!(
            "Vanilla economy_data.sii not found at {} (run --extract first)",
            path.display()
        );
    }
    Ok(())
}

fn filter_selected_mods(
    mods: Vec<LocalModInfo>,
    selected_mods: Option<&[String]>,
) -> Vec<LocalModInfo> {
    let Some(selected) = selected_mods else {
        return mods;
    };
    let wanted: HashSet<String> = selected
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if wanted.is_empty() {
        return mods;
    }
    mods.into_iter()
        .filter(|m| wanted.contains(&m.folder_name.to_lowercase()))
        .collect()
}

pub fn preview_updates(
    vanilla_economy_path: &Path,
    local_repo: &Path,
    target_version: &str,
    selected_mods: Option<&[String]>,
) -> Result<UpdatePreview> {
    validate_vanilla_economy_path(vanilla_economy_path)?;
    validate_local_repo_path(local_repo)?;

    let vanilla_content = fs::read_to_string(vanilla_economy_path).with_context(|| {
        format!(
            "Failed to read vanilla economy_data.sii at {}",
            vanilla_economy_path.display()
        )
    })?;

    let vanilla_bus_path = vanilla_economy_path.with_file_name("bus_economy_data.sii");
    let vanilla_bus_content = if vanilla_bus_path.is_file() {
        Some(fs::read_to_string(&vanilla_bus_path).with_context(|| {
            format!(
                "Failed to read vanilla bus_economy_data.sii at {}",
                vanilla_bus_path.display()
            )
        })?)
    } else {
        None
    };

    let all_mods = scan_local_repo(local_repo)?;
    let target_mods = filter_selected_mods(all_mods, selected_mods);

    let mut previews = Vec::new();
    for mod_info in target_mods {
        let pkg_dir = resolve_mod_package_dir(&mod_info);
        let mod_economy_path = pkg_dir.join("def").join("economy_data.sii");
        if !mod_economy_path.is_file() {
            continue;
        }

        let mod_economy_content = fs::read_to_string(&mod_economy_path)
            .with_context(|| format!("Failed to read {}", mod_economy_path.display()))?;

        let (vanilla_changes, preserved_xp_overrides, new_vanilla_xp_keys) =
            diff_economy_sii(&vanilla_content, &mod_economy_content);

        let mod_bus_path = pkg_dir.join("def").join("bus_economy_data.sii");
        let existing_mod_bus = if mod_bus_path.is_file() {
            Some(fs::read_to_string(&mod_bus_path)
                .with_context(|| format!("Failed to read {}", mod_bus_path.display()))?)
        } else {
            None
        };
        let multiplier = parse_mod_multiplier(&mod_info.folder_name);
        let (bus_economy_status, bus_vanilla_changes, bus_xp_overrides) = analyze_bus_economy(
            vanilla_bus_content.as_deref(),
            existing_mod_bus.as_deref(),
            multiplier,
        );
        let bus_active = bus_economy_status != "unavailable";

        let desc_path = pkg_dir.join("description.txt");
        let description_change = if desc_path.is_file() {
            let desc_content = fs::read_to_string(&desc_path)
                .with_context(|| format!("Failed to read {}", desc_path.display()))?;
            update_description_text_with_bus(&desc_content, target_version, bus_active).1
        } else {
            None
        };

        let needs_update = !vanilla_changes.is_empty()
            || !new_vanilla_xp_keys.is_empty()
            || bus_economy_status == "create"
            || bus_economy_status == "update"
            || description_change.is_some();

        previews.push(ModUpdatePreview {
            folder_name: mod_info.folder_name,
            mod_path: mod_info.path,
            needs_update,
            vanilla_changes,
            preserved_xp_overrides,
            new_vanilla_xp_keys,
            description_change,
            bus_economy_status,
            bus_vanilla_changes,
            bus_xp_overrides,
        });
    }

    Ok(UpdatePreview {
        vanilla_economy_path: vanilla_economy_path.to_path_buf(),
        local_repo: local_repo.to_path_buf(),
        target_version: target_version.to_string(),
        mods: previews,
    })
}

pub fn apply_updates(
    vanilla_economy_path: &Path,
    local_repo: &Path,
    target_version: &str,
    selected_mods: Option<&[String]>,
    dry_run: bool,
) -> Result<UpdateApplyResult> {
    validate_vanilla_economy_path(vanilla_economy_path)?;
    validate_local_repo_path(local_repo)?;

    let vanilla_content = fs::read_to_string(vanilla_economy_path).with_context(|| {
        format!(
            "Failed to read vanilla economy_data.sii at {}",
            vanilla_economy_path.display()
        )
    })?;

    let vanilla_bus_path = vanilla_economy_path.with_file_name("bus_economy_data.sii");
    let vanilla_bus_content = if vanilla_bus_path.is_file() {
        Some(fs::read_to_string(&vanilla_bus_path).with_context(|| {
            format!(
                "Failed to read vanilla bus_economy_data.sii at {}",
                vanilla_bus_path.display()
            )
        })?)
    } else {
        None
    };

    let all_mods = scan_local_repo(local_repo)?;
    let target_mods = filter_selected_mods(all_mods, selected_mods);

    let mut outcomes = Vec::new();
    let mut updated_count = 0usize;
    let mut skipped_count = 0usize;

    for mod_info in target_mods {
        let pkg_dir = resolve_mod_package_dir(&mod_info);
        let mod_economy_path = pkg_dir.join("def").join("economy_data.sii");
        if !mod_economy_path.is_file() {
            continue;
        }

        let mod_economy_content = fs::read_to_string(&mod_economy_path)
            .with_context(|| format!("Failed to read {}", mod_economy_path.display()))?;
        let (vanilla_changes, preserved_xp, new_vanilla_xp) =
            diff_economy_sii(&vanilla_content, &mod_economy_content);

        let rebased_economy = rebase_economy_sii(&vanilla_content, &mod_economy_content);
        let economy_changed = rebased_economy != mod_economy_content
            && (!vanilla_changes.is_empty() || !new_vanilla_xp.is_empty());

        let mod_bus_path = pkg_dir.join("def").join("bus_economy_data.sii");
        let existing_mod_bus = if mod_bus_path.is_file() {
            Some(fs::read_to_string(&mod_bus_path)
                .with_context(|| format!("Failed to read {}", mod_bus_path.display()))?)
        } else {
            None
        };
        let multiplier = parse_mod_multiplier(&mod_info.folder_name);
        let (bus_status, bus_vanilla_changes, _) = analyze_bus_economy(
            vanilla_bus_content.as_deref(),
            existing_mod_bus.as_deref(),
            multiplier,
        );
        let bus_active = bus_status != "unavailable";
        let (rebased_bus_opt, bus_economy_changed) =
            if bus_status == "create" || bus_status == "update" {
                let vanilla_bus = vanilla_bus_content
                    .as_deref()
                    .expect("vanilla bus content present");
                let rebased_bus =
                    rebase_bus_economy_sii(vanilla_bus, existing_mod_bus.as_deref(), multiplier)?;
                let changed = existing_mod_bus.as_deref() != Some(rebased_bus.as_str());
                (Some(rebased_bus), changed)
            } else {
                (None, false)
            };

        let desc_path = pkg_dir.join("description.txt");
        let (new_desc_opt, desc_changed) = if desc_path.is_file() {
            let desc_content = fs::read_to_string(&desc_path)
                .with_context(|| format!("Failed to read {}", desc_path.display()))?;
            let (updated_desc, change) =
                update_description_text_with_bus(&desc_content, target_version, bus_active);
            if change.is_some() {
                (Some(updated_desc), true)
            } else {
                (None, false)
            }
        } else {
            (None, false)
        };

        let will_update = economy_changed || bus_economy_changed || desc_changed;
        if will_update && !dry_run {
            if economy_changed {
                fs::write(&mod_economy_path, &rebased_economy)
                    .with_context(|| format!("Failed to write {}", mod_economy_path.display()))?;
            }
            if bus_economy_changed {
                if let Some(ref rebased_bus) = rebased_bus_opt {
                    fs::write(&mod_bus_path, rebased_bus)
                        .with_context(|| format!("Failed to write {}", mod_bus_path.display()))?;
                }
            }
            if let Some(ref updated_desc) = new_desc_opt {
                fs::write(&desc_path, updated_desc)
                    .with_context(|| format!("Failed to write {}", desc_path.display()))?;
            }
        }

        let message = if !will_update {
            skipped_count += 1;
            "Already up to date".to_string()
        } else {
            updated_count += 1;
            let verb = if dry_run { "Would update" } else { "Updated" };
            let mut parts = Vec::new();
            if economy_changed {
                parts.push("economy_data.sii");
            }
            if bus_economy_changed {
                parts.push("bus_economy_data.sii");
            }
            if desc_changed {
                parts.push("description.txt");
            }
            format!("{verb} {}", parts.join(", "))
        };

        outcomes.push(ModApplyOutcome {
            folder_name: mod_info.folder_name,
            mod_path: mod_info.path,
            updated: will_update,
            economy_updated: economy_changed,
            bus_economy_updated: bus_economy_changed,
            description_updated: desc_changed,
            vanilla_changes_count: vanilla_changes.len() + bus_vanilla_changes.len(),
            preserved_xp_count: preserved_xp.len(),
            message,
        });
    }

    Ok(UpdateApplyResult {
        dry_run,
        target_version: target_version.to_string(),
        vanilla_economy_path: vanilla_economy_path.to_path_buf(),
        outcomes,
        updated_count,
        skipped_count,
    })
}

pub fn render_diff_cli(preview: &UpdatePreview) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Vanilla economy_data.sii : {}\n",
        preview.vanilla_economy_path.display()
    ));
    out.push_str(&format!(
        "Local repo               : {}\n",
        preview.local_repo.display()
    ));
    out.push_str(&format!(
        "Target ETS2 version      : {}\n\n",
        preview.target_version
    ));

    if preview.mods.is_empty() {
        out.push_str("No matching local mods found.\n");
        return out;
    }

    for m in &preview.mods {
        let status = if m.needs_update {
            "NEEDS UPDATE"
        } else {
            "UP TO DATE"
        };
        out.push_str(&format!("=== {} [{}] ===\n", m.folder_name, status));
        out.push_str(&format!(
            "  Vanilla changes ({}) | Preserved XP overrides ({}) | Bus economy: {}\n",
            m.vanilla_changes.len(),
            m.preserved_xp_overrides.len(),
            m.bus_economy_status
        ));

        for ch in &m.vanilla_changes {
            match ch.kind {
                ChangeKind::Added => out.push_str(&format!(
                    "    + {}: {}\n",
                    ch.key,
                    ch.new_value.as_deref().unwrap_or("")
                )),
                ChangeKind::Changed => out.push_str(&format!(
                    "    ~ {}: {} -> {}\n",
                    ch.key,
                    ch.old_value.as_deref().unwrap_or(""),
                    ch.new_value.as_deref().unwrap_or("")
                )),
                ChangeKind::Removed => out.push_str(&format!(
                    "    - {}: {}\n",
                    ch.key,
                    ch.old_value.as_deref().unwrap_or("")
                )),
            }
        }

        if !m.new_vanilla_xp_keys.is_empty() {
            out.push_str(&format!(
                "  ! New vanilla XP keys not in mod: {}\n",
                m.new_vanilla_xp_keys.join(", ")
            ));
        }

        if let Some(ref desc) = m.description_change {
            out.push_str(&format!(
                "  description.txt:\n    - {}\n    + {}\n",
                desc.old_line, desc.new_line
            ));
        }

        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const VANILLA_SII: &str = "SiiNunit\r\n{\r\neconomy_data : economy.data.storage\r\n{\r\n\t# XP settings\r\n\tfree_roam_report_limit: 100\r\n\texp_cargo_delivery: 1.0\r\n\texp_free_roam: 0.5\r\n\texp_road_discovery: 0.8\r\n\texp_park_bonus: 15\r\n\texp_park_bonus_medium: 40\r\n\texp_park_bonus_hard: 90\r\n\texp_park_double_bonus: 20\r\n\texp_park_double_bonus_medium: 60\r\n\texp_park_double_bonus_hard: 170\r\n\texp_park_load_bonus: 15\r\n\texp_damaged_cargo: 5\r\n\texp_damaged_cargo_factor: 0.04\r\n\r\n\tcurrency_code[]: \"EUR\"\r\n\tcurrency_ratio[]: 1\r\n\tcurrency_sign1[]: \"\"\r\n\tcurrency_sign2[]: \"€\"\r\n\tcurrency_sign3[]: \"\"\r\n\r\n\tcurrency_code[]: \"TRY\"\r\n\tcurrency_ratio[]: 55.1129\r\n\tcurrency_sign1[]: \"\"\r\n\tcurrency_sign2[]: \"\"\r\n\tcurrency_sign3[]: \" TL\"\r\n\r\n\tcurrency_code[]: \"ISK\"\r\n\tcurrency_ratio[]: 137\r\n\tcurrency_sign1[]: \"\"\r\n\tcurrency_sign2[]: \"\"\r\n\tcurrency_sign3[]: \" kr\"\r\n}\r\n}\r\n";

    const MOD_2X_SII: &str = "SiiNunit\r\n{\r\neconomy_data : economy.data.storage\r\n{\r\n\t# XP settings\r\n\tfree_roam_report_limit: 1000\r\n\texp_cargo_delivery: 2.0\r\n\texp_free_roam: 1.0\r\n\texp_road_discovery: 1.6\r\n\texp_park_bonus: 30\r\n\texp_park_bonus_medium: 80\r\n\texp_park_bonus_hard: 180\r\n\texp_park_double_bonus: 40\r\n\texp_park_double_bonus_medium: 120\r\n\texp_park_double_bonus_hard: 340\r\n\texp_park_load_bonus: 30\r\n\texp_damaged_cargo: 2.5\r\n\texp_damaged_cargo_factor: 0.02\r\n\r\n\tcurrency_code[]: \"EUR\"\r\n\tcurrency_ratio[]: 1\r\n\tcurrency_sign1[]: \"\"\r\n\tcurrency_sign2[]: \"€\"\r\n\tcurrency_sign3[]: \"\"\r\n\r\n\tcurrency_code[]: \"TRY\"\r\n\tcurrency_ratio[]: 51.195\r\n\tcurrency_sign1[]: \"\"\r\n\tcurrency_sign2[]: \"\"\r\n\tcurrency_sign3[]: \" TL\"\r\n}\r\n}\r\n";

    #[test]
    fn diff_separates_currency_changes_and_preserves_13_xp_overrides() {
        let (changes, xp, new_xp) = diff_economy_sii(VANILLA_SII, MOD_2X_SII);
        assert!(new_xp.is_empty());
        assert_eq!(xp.len(), 13);
        assert_eq!(changes.len(), 2);

        assert_eq!(changes[0].kind, ChangeKind::Changed);
        assert_eq!(changes[0].key, "currency_ratio[TRY]");
        assert_eq!(changes[0].old_value.as_deref(), Some("51.195"));
        assert_eq!(changes[0].new_value.as_deref(), Some("55.1129"));

        assert_eq!(changes[1].kind, ChangeKind::Added);
        assert_eq!(changes[1].key, "currency[ISK]");
    }

    #[test]
    fn rebase_brings_in_vanilla_updates_and_preserves_xp_and_crlf() {
        let rebased = rebase_economy_sii(VANILLA_SII, MOD_2X_SII);
        assert!(rebased.contains("\r\n"));
        assert!(rebased.contains("currency_code[]: \"ISK\""));
        assert!(rebased.contains("currency_ratio[]: 55.1129"));
        assert!(rebased.contains("free_roam_report_limit: 1000"));
        assert!(rebased.contains("exp_cargo_delivery: 2.0"));
        assert!(rebased.contains("exp_damaged_cargo_factor: 0.02"));

        // Diffing rebased against vanilla should have 0 vanilla changes and still 13 XP overrides
        let (changes, xp, _) = diff_economy_sii(VANILLA_SII, &rebased);
        assert!(changes.is_empty());
        assert_eq!(xp.len(), 13);
    }

    #[test]
    fn rebase_preserves_custom_inline_comments_on_xp_lines() {
        let mod_with_comments = MOD_2X_SII.replace(
            "\texp_cargo_delivery: 2.0",
            "\texp_cargo_delivery: 100.0\t# 100x of base (1.0)",
        );
        let rebased = rebase_economy_sii(VANILLA_SII, &mod_with_comments);
        assert!(rebased.contains("\texp_cargo_delivery: 100.0\t# 100x of base (1.0)"));
        assert!(rebased.contains("currency_code[]: \"ISK\""));
    }

    #[test]
    fn updates_description_version_line_preserving_crlf() {
        let desc = "2X XP Mod\r\n- Compatible with ETS2 1.61.1.0s\r\nGitHub: https://example.com\r\n";
        let (updated, change) = update_description_text_with_bus(desc, "1.62.4.2s", false);
        let ch = change.expect("should detect version change");
        assert_eq!(ch.old_line, "- Compatible with ETS2 1.61.1.0s");
        assert_eq!(ch.new_line, "- Compatible with ETS2 1.62.4.2s");
        assert!(updated.contains("- Compatible with ETS2 1.62.4.2s\r\n"));

        // Second run should be a no-op
        let (_, change2) = update_description_text_with_bus(&updated, "1.62.4.2s", false);
        assert!(change2.is_none());
    }

    #[test]
    fn preview_and_apply_with_dry_run_and_real_write_in_temp_dir() {
        let base = std::env::temp_dir().join(format!("mod_updater_apply_{}", std::process::id()));
        let ext_def = base.join("extractor").join("def");
        let mod_def = base
            .join("ETS2")
            .join("ETS2-2X-MOD")
            .join("universal")
            .join("def");
        let mod_root = base.join("ETS2").join("ETS2-2X-MOD");
        let mod_uni = mod_root.join("universal");

        fs::create_dir_all(&ext_def).expect("create ext def");
        fs::create_dir_all(&mod_def).expect("create mod def");

        let vanilla_path = ext_def.join("economy_data.sii");
        fs::write(&vanilla_path, VANILLA_SII).expect("write vanilla");
        fs::write(
            mod_root.join("versions.sii"),
            "package_version_info : .universal {\n\tpackage_name: \"universal\"\n}\n",
        )
        .expect("write versions.sii");
        fs::write(
            mod_uni.join("manifest.sii"),
            "mod_package : .pkg {\n\tpackage_version: \"1.1\"\n\tdescription_file: \"description.txt\"\n}\n",
        )
        .expect("write manifest.sii");
        fs::write(
            mod_uni.join("description.txt"),
            "- Compatible with ETS2 1.61.1.0s\r\n",
        )
        .expect("write description.txt");
        fs::write(mod_def.join("economy_data.sii"), MOD_2X_SII).expect("write mod sii");

        // 1. Preview
        let preview = preview_updates(&vanilla_path, &base, "1.62.4.2s", None).expect("preview");
        assert_eq!(preview.mods.len(), 1);
        assert!(preview.mods[0].needs_update);
        assert_eq!(preview.mods[0].vanilla_changes.len(), 2);
        assert_eq!(preview.mods[0].preserved_xp_overrides.len(), 13);

        // 2. Dry-run writes NOTHING
        let dry = apply_updates(&vanilla_path, &base, "1.62.4.2s", None, true).expect("dry run");
        assert!(dry.dry_run);
        assert_eq!(dry.updated_count, 1);
        assert_eq!(
            fs::read_to_string(mod_def.join("economy_data.sii")).unwrap(),
            MOD_2X_SII
        );
        assert!(fs::read_to_string(mod_uni.join("description.txt"))
            .unwrap()
            .contains("1.61.1.0s"));

        // 3. Real apply writes both files
        let real = apply_updates(&vanilla_path, &base, "1.62.4.2s", None, false).expect("apply");
        assert!(!real.dry_run);
        assert_eq!(real.updated_count, 1);
        let new_sii = fs::read_to_string(mod_def.join("economy_data.sii")).unwrap();
        assert!(new_sii.contains("ISK"));
        assert!(new_sii.contains("exp_cargo_delivery: 2.0"));
        assert!(fs::read_to_string(mod_uni.join("description.txt"))
            .unwrap()
            .contains("1.62.4.2s"));

        // 4. Re-running apply skips because already up to date
        let second =
            apply_updates(&vanilla_path, &base, "1.62.4.2s", None, false).expect("second apply");
        assert_eq!(second.updated_count, 0);
        assert_eq!(second.skipped_count, 1);

        let _ = fs::remove_dir_all(&base);
    }

    const VANILLA_BUS_SII: &str = "SiiNunit\n{\nbus_economy_data : bus_economy.data\n{\n\tstops_per_route_max: 10\n\tdepartures_per_city_min: 6\n}\n}\n";

    #[test]
    fn computes_exact_bus_xp_values_for_all_six_multipliers() {
        let cases = [
            (2, "2.0", "0.04"),
            (4, "4.0", "0.10"),
            (5, "5.0", "0.13"),
            (10, "10.0", "0.28"),
            (100, "100.0", "2.98"),
            (1000, "1000.0", "29.98"),
        ];
        for (mult, expected_sat, expected_fac) in cases {
            let (sat, fac) = compute_bus_xp_values(mult);
            assert_eq!(sat, expected_sat, "multiplier {mult} exp_satisfaction");
            assert_eq!(fac, expected_fac, "multiplier {mult} exp_satisfaction_factor");
        }
    }

    #[test]
    fn creates_and_rebases_bus_economy_sii_and_updates_description_with_bus_line() {
        // 1. Create new bus_economy_data.sii for 10X
        let created = rebase_bus_economy_sii(VANILLA_BUS_SII, None, Some(10)).expect("create bus");
        assert!(created.contains("exp_satisfaction: 10.0"));
        assert!(created.contains("exp_satisfaction_factor: 0.28"));
        assert!(created.contains("stops_per_route_max: 10"));

        // 2. Rebase existing mod bus_economy_data.sii onto updated vanilla preserving custom XP values
        let updated_vanilla_bus = VANILLA_BUS_SII.replace("stops_per_route_max: 10", "stops_per_route_max: 12");
        let rebased = rebase_bus_economy_sii(&updated_vanilla_bus, Some(&created), Some(10))
            .expect("rebase bus");
        assert!(rebased.contains("stops_per_route_max: 12"));
        assert!(rebased.contains("exp_satisfaction: 10.0"));
        assert!(rebased.contains("exp_satisfaction_factor: 0.28"));

        // 3. Description bus line insertion (idempotent)
        let desc = "Author: penu\n\n- 10x faster XP gain\n- Compatible with ETS2 1.62.4.2s\n";
        let (d1, ch1) = update_description_text_with_bus(desc, "1.62.4.2s", true);
        assert!(ch1.is_some());
        assert!(d1.contains("- 10x faster XP gain\n- Supports both Truck and Bus (Coaches) XP\n"));
        let (_, ch2) = update_description_text_with_bus(&d1, "1.62.4.2s", true);
        assert!(ch2.is_none());
    }

    #[test]
    fn apply_updates_creates_bus_economy_in_temp_dir_and_respects_dry_run() {
        let base = std::env::temp_dir().join(format!("mod_updater_bus_{}", std::process::id()));
        let ext_def = base.join("extractor").join("def");
        let mod_root = base.join("ETS2").join("ETS2-5X-MOD");
        let mod_uni = mod_root.join("universal");
        let mod_def = mod_uni.join("def");
        fs::create_dir_all(&ext_def).expect("create ext def");
        fs::create_dir_all(&mod_def).expect("create mod def");

        let vanilla_econ = ext_def.join("economy_data.sii");
        fs::write(&vanilla_econ, VANILLA_SII).expect("write vanilla econ");
        fs::write(ext_def.join("bus_economy_data.sii"), VANILLA_BUS_SII).expect("write vanilla bus");
        fs::write(
            mod_root.join("versions.sii"),
            "package_version_info : .universal {\n\tpackage_name: \"universal\"\n}\n",
        )
        .expect("write versions.sii");
        fs::write(
            mod_uni.join("manifest.sii"),
            "mod_package : .pkg {\n\tpackage_version: \"1.1\"\n\tdescription_file: \"description.txt\"\n}\n",
        )
        .expect("write manifest.sii");
        fs::write(
            mod_uni.join("description.txt"),
            "Author: penu\n\n- 5x faster XP gain\n- Compatible with ETS2 1.62.4.2s\n",
        )
        .expect("write desc");
        fs::write(mod_def.join("economy_data.sii"), VANILLA_SII).expect("write mod econ");

        // Preview should detect bus_economy_status == "create"
        let preview = preview_updates(&vanilla_econ, &base, "1.62.4.2s", None).expect("preview");
        assert_eq!(preview.mods[0].bus_economy_status, "create");
        assert_eq!(preview.mods[0].bus_xp_overrides.len(), 2);
        assert_eq!(preview.mods[0].bus_xp_overrides[0].mod_value, "5.0");
        assert_eq!(preview.mods[0].bus_xp_overrides[1].mod_value, "0.13");
        assert!(preview.mods[0].needs_update);

        // Dry run writes nothing
        let dry = apply_updates(&vanilla_econ, &base, "1.62.4.2s", None, true).expect("dry");
        assert!(dry.outcomes[0].bus_economy_updated);
        assert!(!mod_def.join("bus_economy_data.sii").exists());

        // Real apply writes bus_economy_data.sii and adds bus line to description.txt
        let applied = apply_updates(&vanilla_econ, &base, "1.62.4.2s", None, false).expect("apply");
        assert!(applied.outcomes[0].bus_economy_updated);
        assert!(applied.outcomes[0].description_updated);
        let bus_text = fs::read_to_string(mod_def.join("bus_economy_data.sii")).unwrap();
        assert!(bus_text.contains("exp_satisfaction: 5.0"));
        assert!(bus_text.contains("exp_satisfaction_factor: 0.13"));
        let desc_text = fs::read_to_string(mod_uni.join("description.txt")).unwrap();
        assert!(desc_text.contains(BUS_DESCRIPTION_LINE));

        // Second run is a no-op
        let second = apply_updates(&vanilla_econ, &base, "1.62.4.2s", None, false).expect("second");
        assert_eq!(second.updated_count, 0);
        assert_eq!(second.skipped_count, 1);

        let _ = fs::remove_dir_all(&base);
    }
}
