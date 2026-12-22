use std::sync::OnceLock;

use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use regex::Regex;
use serde::Deserialize;

use crate::models::{GameVersion, ETS2_APP_ID};

const TRUCKERSMP_VERSION_URL: &str = "https://api.truckersmp.com/v2/version";
const STEAM_NEWS_URL: &str = "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/";

#[derive(Debug, Deserialize)]
struct TruckersMpVersionResponse {
    supported_game_version: String,
}

#[derive(Debug, Deserialize)]
struct SteamNewsEnvelope {
    appnews: SteamAppNews,
}

#[derive(Debug, Deserialize)]
struct SteamAppNews {
    #[serde(default)]
    newsitems: Vec<SteamNewsItem>,
}

#[derive(Debug, Deserialize)]
struct SteamNewsItem {
    #[serde(default)]
    title: String,
}

/// Fetch the latest live ETS2 game version using TruckersMP API as the primary source,
/// falling back to the official Steam News API if the primary source fails.
pub async fn fetch_latest_ets2_version(client: &reqwest::Client) -> Result<GameVersion> {
    match fetch_from_truckersmp(client).await {
        Ok(version) => Ok(version),
        Err(primary_err) => match fetch_from_steam_news(client).await {
            Ok(version) => Ok(version),
            Err(fallback_err) => Err(anyhow!(
                "Failed to fetch latest ETS2 version from both sources.\n  Primary (TruckersMP): {primary_err:#}\n  Fallback (Steam News): {fallback_err:#}"
            )),
        },
    }
}

async fn fetch_from_truckersmp(client: &reqwest::Client) -> Result<GameVersion> {
    let body = client
        .get(TRUCKERSMP_VERSION_URL)
        .send()
        .await
        .context("TruckersMP API request failed")?
        .error_for_status()
        .context("TruckersMP API returned non-success status")?
        .text()
        .await
        .context("Failed to read TruckersMP API response body")?;

    parse_truckersmp_version(&body)
}

async fn fetch_from_steam_news(client: &reqwest::Client) -> Result<GameVersion> {
    let body = client
        .get(STEAM_NEWS_URL)
        .query(&[
            ("appid", ETS2_APP_ID.to_string()),
            ("count", "50".to_string()),
            ("maxlength", "1".to_string()),
            ("feeds", "steam_community_announcements".to_string()),
        ])
        .send()
        .await
        .context("Steam News API request failed")?
        .error_for_status()
        .context("Steam News API returned non-success status")?
        .text()
        .await
        .context("Failed to read Steam News API response body")?;

    parse_steam_news_version(&body)
}

/// Parse a TruckersMP `/v2/version` JSON payload into a `GameVersion`.
pub fn parse_truckersmp_version(json_body: &str) -> Result<GameVersion> {
    let parsed: TruckersMpVersionResponse =
        serde_json::from_str(json_body).context("Failed to deserialize TruckersMP version JSON")?;

    let raw = parsed.supported_game_version.trim().to_string();
    if raw.is_empty() {
        return Err(anyhow!(
            "TruckersMP API returned empty supported_game_version"
        ));
    }

    let (major, minor, patch) = parse_version_numbers(&raw)?;
    Ok(GameVersion {
        major,
        minor,
        patch,
        raw,
        source: "TruckersMP API".to_string(),
        fetched_at: Utc::now(),
    })
}

/// Parse a Steam `ISteamNews/GetNewsForApp/v2` JSON payload and extract the latest
/// non-beta ETS2 update release version.
pub fn parse_steam_news_version(json_body: &str) -> Result<GameVersion> {
    let parsed: SteamNewsEnvelope =
        serde_json::from_str(json_body).context("Failed to deserialize Steam News JSON")?;

    static NEWS_TITLE_RE: OnceLock<Regex> = OnceLock::new();
    let re = NEWS_TITLE_RE.get_or_init(|| {
        Regex::new(
            r"(?i)Euro\s+Truck\s+Simulator\s+2[:\s-]+v?(\d+\.\d+(?:\.\d+)*)\s+Update\s+Release",
        )
        .expect("valid ETS2 news title regex")
    });

    for item in &parsed.appnews.newsitems {
        let lower_title = item.title.to_ascii_lowercase();
        if lower_title.contains("open beta") || lower_title.contains("beta") {
            continue;
        }
        if let Some(caps) = re.captures(&item.title) {
            let raw = caps[1].trim().to_string();
            let (major, minor, patch) = parse_version_numbers(&raw)?;
            return Ok(GameVersion {
                major,
                minor,
                patch,
                raw,
                source: "Steam News API".to_string(),
                fetched_at: Utc::now(),
            });
        }
    }

    Err(anyhow!(
        "No matching ETS2 Update Release announcement found in Steam News response"
    ))
}

/// Parse leading numeric version components `(major, minor, patch)` from a version string
/// such as `"1.62.4.2s"`, `"1.53.2"`, or `"1.62"`.
pub fn parse_version_numbers(raw: &str) -> Result<(u32, u32, Option<u32>)> {
    static VERSION_RE: OnceLock<Regex> = OnceLock::new();
    let re = VERSION_RE
        .get_or_init(|| Regex::new(r"(?i)^v?(\d+)\.(\d+)(?:\.(\d+))?").expect("valid version regex"));
    let caps = re
        .captures(raw.trim())
        .ok_or_else(|| anyhow!("Could not parse version numbers from '{raw}'"))?;

    let major: u32 = caps[1]
        .parse()
        .with_context(|| format!("Invalid major version in '{raw}'"))?;
    let minor: u32 = caps[2]
        .parse()
        .with_context(|| format!("Invalid minor version in '{raw}'"))?;
    let patch: Option<u32> = caps
        .get(3)
        .map(|m| m.as_str().parse::<u32>())
        .transpose()
        .with_context(|| format!("Invalid patch version in '{raw}'"))?;

    Ok((major, minor, patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_truckersmp_full_version() {
        let fixture = r#"{
            "time": "2026-12-19 00:29:03",
            "supported_game_version": "1.62.4.2s",
            "supported_ats_game_version": "1.62.3.2s"
        }"#;

        let version = parse_truckersmp_version(fixture).expect("should parse TruckersMP JSON");
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 62);
        assert_eq!(version.patch, Some(4));
        assert_eq!(version.raw, "1.62.4.2s");
        assert_eq!(version.short_version(), "1.62");
        assert_eq!(version.source, "TruckersMP API");
    }

    #[test]
    fn parses_truckersmp_short_version() {
        let fixture = r#"{"supported_game_version": "1.53"}"#;
        let version = parse_truckersmp_version(fixture).expect("should parse short version");
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 53);
        assert_eq!(version.patch, None);
        assert_eq!(version.raw, "1.53");
    }

    #[test]
    fn rejects_empty_truckersmp_version() {
        let fixture = r#"{"supported_game_version": "   "}"#;
        assert!(parse_truckersmp_version(fixture).is_err());
    }

    #[test]
    fn parses_steam_news_skipping_open_beta() {
        let fixture = r#"{
            "appnews": {
                "appid": 227300,
                "newsitems": [
                    { "title": "Euro Truck Simulator 2: 1.63 Open Beta Update Release" },
                    { "title": "Winterland Event 2026" },
                    { "title": "Euro Truck Simulator 2: 1.62 Update Release" },
                    { "title": "Euro Truck Simulator 2: 1.61 Update Release" }
                ]
            }
        }"#;

        let version = parse_steam_news_version(fixture).expect("should parse Steam News JSON");
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 62);
        assert_eq!(version.patch, None);
        assert_eq!(version.raw, "1.62");
        assert_eq!(version.source, "Steam News API");
    }

    #[test]
    fn errors_when_steam_news_has_no_release() {
        let fixture = r#"{
            "appnews": {
                "appid": 227300,
                "newsitems": [
                    { "title": "Euro Truck Simulator 2: 1.63 Open Beta" },
                    { "title": "Community Spotlight" }
                ]
            }
        }"#;

        assert!(parse_steam_news_version(fixture).is_err());
    }
}
