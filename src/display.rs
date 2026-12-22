use chrono::{DateTime, Utc};
use comfy_table::modifiers::UTF8_ROUND_CORNERS;
use comfy_table::presets::UTF8_FULL;
use comfy_table::{Attribute, Cell, Color, ContentArrangement, Table};

use crate::models::{CliReport, ComparisonStatus, ModComparison, ReportSummary};

pub fn build_summary(mods: &[ModComparison]) -> ReportSummary {
    let mut up_to_date = 0;
    let mut outdated = 0;
    let mut unknown = 0;

    for m in mods {
        match m.status {
            ComparisonStatus::UpToDate => up_to_date += 1,
            ComparisonStatus::Outdated => outdated += 1,
            ComparisonStatus::Unknown => unknown += 1,
        }
    }

    ReportSummary {
        total: mods.len(),
        up_to_date,
        outdated,
        unknown,
    }
}

pub fn format_timestamp(ts: Option<i64>) -> String {
    match ts.and_then(|s| DateTime::<Utc>::from_timestamp(s, 0)) {
        Some(dt) => dt.format("%Y-%m-%d %H:%M UTC").to_string(),
        None => "-".to_string(),
    }
}

fn format_supported_versions(item: &ModComparison) -> String {
    let mut parts = Vec::new();
    if !item.workshop_mod.supported_versions.is_empty() {
        parts.push(item.workshop_mod.supported_versions.join(", "));
    } else if let Some(ref v) = item.workshop_mod.mod_version {
        parts.push(format!("v{v}"));
    } else {
        parts.push("-".to_string());
    }

    if let Some(ref local) = item.local_mod {
        if !local.compatible_versions.is_empty() {
            parts.push(format!("[Local: {}]", local.compatible_versions.join(", ")));
        }
    }

    parts.join(" ")
}

fn status_cell(status: ComparisonStatus) -> Cell {
    match status {
        ComparisonStatus::UpToDate => Cell::new("UP TO DATE")
            .fg(Color::Green)
            .add_attribute(Attribute::Bold),
        ComparisonStatus::Outdated => Cell::new("OUTDATED")
            .fg(Color::Red)
            .add_attribute(Attribute::Bold),
        ComparisonStatus::Unknown => Cell::new("UNKNOWN")
            .fg(Color::Yellow)
            .add_attribute(Attribute::Bold),
    }
}

pub fn render_table(report: &CliReport) -> String {
    let mut out = String::new();

    out.push_str(&format!(
        "ETS2 Current Version : {} (raw: {}, source: {})\n",
        report.game_version.short_version(),
        report.game_version.raw,
        report.game_version.source
    ));
    if let Some(ref user) = report.steam_user {
        out.push_str(&format!("Steam User           : {user}\n"));
    }
    out.push('\n');

    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .apply_modifier(UTF8_ROUND_CORNERS)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("Mod ID").add_attribute(Attribute::Bold),
            Cell::new("Mod Name").add_attribute(Attribute::Bold),
            Cell::new("Supported / Mod Ver").add_attribute(Attribute::Bold),
            Cell::new("ETS2 Ver").add_attribute(Attribute::Bold),
            Cell::new("Status").add_attribute(Attribute::Bold),
            Cell::new("Last Updated").add_attribute(Attribute::Bold),
        ]);

    for item in &report.mods {
        table.add_row(vec![
            Cell::new(&item.workshop_mod.published_file_id),
            Cell::new(&item.workshop_mod.title),
            Cell::new(format_supported_versions(item)),
            Cell::new(item.game_version.short_version()),
            status_cell(item.status),
            Cell::new(format_timestamp(item.workshop_mod.time_updated)),
        ]);
    }

    out.push_str(&table.to_string());
    out.push_str(&format!(
        "\n\nSummary: {} total | {} up-to-date | {} outdated | {} unknown\n",
        report.summary.total,
        report.summary.up_to_date,
        report.summary.outdated,
        report.summary.unknown
    ));

    out
}

pub fn render_json(report: &CliReport) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameVersion, WorkshopMod};

    #[test]
    fn renders_table_and_json() {
        let gv = GameVersion {
            major: 1,
            minor: 53,
            patch: Some(2),
            raw: "1.53.2.1s".to_string(),
            source: "TruckersMP API".to_string(),
            fetched_at: Utc::now(),
        };
        let mods = vec![ModComparison {
            workshop_mod: WorkshopMod {
                published_file_id: "2933707467".to_string(),
                title: "ETS2 2X XP Mod".to_string(),
                description: String::new(),
                supported_versions: vec!["1.53.*".to_string()],
                mod_version: Some("1.53".to_string()),
                time_updated: Some(1735689600),
                tags: vec!["1.53".to_string()],
                url: "https://steamcommunity.com/sharedfiles/filedetails/?id=2933707467"
                    .to_string(),
            },
            local_mod: None,
            game_version: gv.clone(),
            status: ComparisonStatus::UpToDate,
            reason: "Workshop supports 1.53 (matches ETS2 1.53)".to_string(),
        }];
        let summary = build_summary(&mods);
        let report = CliReport {
            game_version: gv,
            steam_user: Some("penu01".to_string()),
            mods,
            summary,
        };

        let table_str = render_table(&report);
        assert!(table_str.contains("2933707467"));
        assert!(table_str.contains("UP TO DATE"));
        assert!(!table_str.contains("UP TO DATE /"));
        assert!(table_str.contains("1 total | 1 up-to-date"));

        let json_str = render_json(&report).expect("json serialization");
        assert!(json_str.contains("\"up_to_date\": 1"));
    }
}
