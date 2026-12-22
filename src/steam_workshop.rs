use std::collections::HashSet;
use std::sync::OnceLock;

use anyhow::{anyhow, Context, Result};
use regex::Regex;
use serde::Deserialize;

use crate::models::WorkshopMod;

const PUBLISHED_FILE_DETAILS_URL: &str =
    "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/";
const MAX_DISCOVERY_PAGES: u32 = 50;
const DETAILS_BATCH_SIZE: usize = 50;

#[derive(Debug, Deserialize)]
struct PublishedFileDetailsEnvelope {
    response: PublishedFileDetailsResponse,
}

#[derive(Debug, Deserialize)]
struct PublishedFileDetailsResponse {
    #[serde(default)]
    publishedfiledetails: Vec<RawPublishedFileDetail>,
}

#[derive(Debug, Deserialize)]
struct RawPublishedFileDetail {
    publishedfileid: String,
    #[serde(default)]
    result: i32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    time_updated: Option<i64>,
    #[serde(default)]
    tags: Vec<RawWorkshopTag>,
}

#[derive(Debug, Deserialize)]
struct RawWorkshopTag {
    tag: String,
}

/// Discover all published Steam Workshop item IDs for a Steam user (vanity name or 17-digit SteamID64)
/// for a given `app_id` (e.g. `227300` for ETS2) without requiring a Steam Web API key.
pub async fn discover_user_workshop_ids(
    client: &reqwest::Client,
    steam_user: &str,
    app_id: u32,
) -> Result<Vec<String>> {
    let user = validate_steam_user(steam_user)?;
    let base_url = build_user_workshop_base_url(user)?;
    let mut seen = HashSet::new();
    let mut all_ids = Vec::new();

    for page in 1..=MAX_DISCOVERY_PAGES {
        let url = format!("{base_url}?appid={app_id}&numperpage=30&p={page}");
        let html = client
            .get(&url)
            .send()
            .await
            .with_context(|| format!("Failed to fetch Steam Workshop page {page} for '{user}'"))?
            .error_for_status()
            .with_context(|| format!("Steam Workshop page {page} returned error status"))?
            .text()
            .await
            .with_context(|| format!("Failed to read Steam Workshop page {page} body"))?;

        let page_ids = parse_workshop_ids_from_html(&html);
        let mut added_on_page = 0usize;
        for id in page_ids {
            if seen.insert(id.clone()) {
                all_ids.push(id);
                added_on_page += 1;
            }
        }

        if added_on_page == 0 {
            break;
        }

        match parse_paging_info(&html) {
            Some((_, end, total)) if end < total => continue,
            _ => break,
        }
    }

    Ok(all_ids)
}

/// Fetch detailed Steam Workshop metadata for the given item IDs via
/// `ISteamRemoteStorage/GetPublishedFileDetails/v1/` (no API key required).
pub async fn fetch_workshop_mod_details(
    client: &reqwest::Client,
    item_ids: &[String],
) -> Result<Vec<WorkshopMod>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut mods = Vec::with_capacity(item_ids.len());

    for chunk in item_ids.chunks(DETAILS_BATCH_SIZE) {
        let mut form_params = Vec::with_capacity(chunk.len() + 1);
        form_params.push(("itemcount".to_string(), chunk.len().to_string()));
        for (idx, id) in chunk.iter().enumerate() {
            form_params.push((format!("publishedfileids[{idx}]"), id.clone()));
        }

        let body = client
            .post(PUBLISHED_FILE_DETAILS_URL)
            .form(&form_params)
            .send()
            .await
            .context("Failed to call Steam GetPublishedFileDetails API")?
            .error_for_status()
            .context("Steam GetPublishedFileDetails API returned non-success status")?
            .text()
            .await
            .context("Failed to read Steam GetPublishedFileDetails response body")?;

        let batch_mods = parse_published_file_details(&body)?;
        mods.extend(batch_mods);
    }

    Ok(mods)
}

fn validate_steam_user(steam_user: &str) -> Result<&str> {
    let user = steam_user.trim();
    if user.is_empty() {
        return Err(anyhow!("Steam user identifier cannot be empty"));
    }
    if !user
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(anyhow!(
            "Invalid Steam user identifier '{user}': only ASCII letters, digits, '_' and '-' are allowed"
        ));
    }
    Ok(user)
}

fn build_user_workshop_base_url(steam_user: &str) -> Result<String> {
    let user = validate_steam_user(steam_user)?;
    if is_steam_id64(user) {
        Ok(format!(
            "https://steamcommunity.com/profiles/{user}/myworkshopfiles/"
        ))
    } else {
        Ok(format!(
            "https://steamcommunity.com/id/{user}/myworkshopfiles/"
        ))
    }
}

fn is_steam_id64(value: &str) -> bool {
    value.len() == 17 && value.chars().all(|c| c.is_ascii_digit())
}

/// Extract unique Workshop item IDs from a Steam Community `myworkshopfiles` HTML page.
pub fn parse_workshop_ids_from_html(html: &str) -> Vec<String> {
    static PRIMARY_RE: OnceLock<Regex> = OnceLock::new();
    static FALLBACK_RE: OnceLock<Regex> = OnceLock::new();

    let primary_re = PRIMARY_RE
        .get_or_init(|| Regex::new(r#"data-publishedfileid="(\d+)""#).expect("valid attr regex"));
    let fallback_re = FALLBACK_RE.get_or_init(|| {
        Regex::new(r#"sharedfiles/filedetails/\?id=(\d+)"#).expect("valid filedetails regex")
    });

    let mut seen = HashSet::new();
    let mut ids = Vec::new();

    for caps in primary_re.captures_iter(html) {
        let id = caps[1].to_string();
        if seen.insert(id.clone()) {
            ids.push(id);
        }
    }

    if ids.is_empty() {
        for caps in fallback_re.captures_iter(html) {
            let id = caps[1].to_string();
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
    }

    ids
}

/// Parse pagination bounds `(start, end, total)` from Steam Workshop HTML, e.g.
/// `workshopBrowsePagingInfo">Showing 1-6 of 6 entries<`.
pub fn parse_paging_info(html: &str) -> Option<(u32, u32, u32)> {
    static PAGING_RE: OnceLock<Regex> = OnceLock::new();
    let re = PAGING_RE.get_or_init(|| {
        Regex::new(
            r#"workshopBrowsePagingInfo">\s*Showing\s+([\d,]+)\s*-\s*([\d,]+)\s+of\s+([\d,]+)\s+entries"#,
        )
        .expect("valid paging regex")
    });

    let caps = re.captures(html)?;
    let parse_num = |s: &str| s.replace(',', "").parse::<u32>().ok();
    Some((
        parse_num(&caps[1])?,
        parse_num(&caps[2])?,
        parse_num(&caps[3])?,
    ))
}

/// Parse a `GetPublishedFileDetails/v1/` JSON response into `WorkshopMod` items.
pub fn parse_published_file_details(json_body: &str) -> Result<Vec<WorkshopMod>> {
    let envelope: PublishedFileDetailsEnvelope = serde_json::from_str(json_body)
        .context("Failed to deserialize GetPublishedFileDetails JSON")?;

    let mut mods = Vec::new();
    for item in envelope.response.publishedfiledetails {
        // Steam API returns result == 1 for valid, accessible items.
        if item.result != 1 {
            continue;
        }

        let tags: Vec<String> = item.tags.into_iter().map(|t| t.tag).collect();
        let supported_versions =
            extract_supported_versions(&item.description, &tags, &item.title);
        let mod_version = extract_mod_version(&item.description);
        let url = format!(
            "https://steamcommunity.com/sharedfiles/filedetails/?id={}",
            item.publishedfileid
        );

        mods.push(WorkshopMod {
            published_file_id: item.publishedfileid,
            title: item.title,
            description: item.description,
            supported_versions,
            mod_version,
            time_updated: item.time_updated.filter(|&ts| ts > 0),
            tags,
            url,
        });
    }

    Ok(mods)
}

/// Extract supported ETS2 game versions using the verified priority cascade:
/// 1. `description` ("Compatible with ETS2 X.Y...", fallback "ETS2 X.Y...")
/// 2. `tags` matching version strings
/// 3. `title` matching version strings (avoiding XP multipliers like "2X" / "1000X")
pub fn extract_supported_versions(
    description: &str,
    tags: &[String],
    title: &str,
) -> Vec<String> {
    let mut versions = Vec::new();
    let mut seen = HashSet::new();

    static DESC_COMPAT_RE: OnceLock<Regex> = OnceLock::new();
    static DESC_ETS2_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();

    // 1a. Primary description pattern: "Compatible with ETS2 1.61.1.0s" or "Compatible with 1.61.*"
    let desc_compat_re = DESC_COMPAT_RE.get_or_init(|| {
        Regex::new(r"(?i)compatible\s+with\s+(?:ets2\s+)?v?(\d+\.\d+(?:\.(?:\d+|\*|x))*s?)")
            .expect("valid description compat regex")
    });
    for caps in desc_compat_re.captures_iter(description) {
        push_unique_version(&mut versions, &mut seen, &caps[1]);
    }

    // 1b. Secondary description fallback: "ETS2 1.61.1.0s"
    if versions.is_empty() {
        let desc_ets2_re = DESC_ETS2_RE.get_or_init(|| {
            Regex::new(r"(?i)\bets2\s+v?(\d+\.\d+(?:\.(?:\d+|\*|x))*s?)").expect("valid ets2 regex")
        });
        for caps in desc_ets2_re.captures_iter(description) {
            push_unique_version(&mut versions, &mut seen, &caps[1]);
        }
    }

    // 2. Workshop tags matching version patterns
    if versions.is_empty() {
        let tag_re = TAG_RE.get_or_init(|| {
            Regex::new(r"(?i)^v?(\d+\.\d+(?:\.(?:\d+|\*|x))*s?)$").expect("valid tag regex")
        });
        for tag in tags {
            if let Some(caps) = tag_re.captures(tag.trim()) {
                push_unique_version(&mut versions, &mut seen, &caps[1]);
            }
        }
    }

    // 3. Mod title fallback (e.g. "[1.62] My Mod" or "My Mod v1.61")
    if versions.is_empty() {
        let title_re = TITLE_RE.get_or_init(|| {
            Regex::new(r"(?i)(?:\[|\b)v?(\d+\.\d+(?:\.(?:\d+|\*|x))*s?)(?:\]|\b)")
                .expect("valid title regex")
        });
        for caps in title_re.captures_iter(title) {
            push_unique_version(&mut versions, &mut seen, &caps[1]);
        }
    }

    versions
}

fn push_unique_version(versions: &mut Vec<String>, seen: &mut HashSet<String>, value: &str) {
    let trimmed = value.trim().to_string();
    if !trimmed.is_empty() && seen.insert(trimmed.clone()) {
        versions.push(trimmed);
    }
}

fn extract_mod_version(description: &str) -> Option<String> {
    static MOD_VERSION_RE: OnceLock<Regex> = OnceLock::new();
    let re = MOD_VERSION_RE.get_or_init(|| {
        Regex::new(r"(?i)\bmod\s+version\s*[:=]\s*v?(\d+\.\d+(?:\.\d+)*)")
            .expect("valid mod version regex")
    });
    re.captures(description).map(|caps| caps[1].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_vanity_and_steamid64_urls() {
        assert_eq!(
            build_user_workshop_base_url("penu01").expect("valid vanity"),
            "https://steamcommunity.com/id/penu01/myworkshopfiles/"
        );
        assert_eq!(
            build_user_workshop_base_url("my_user-1").expect("valid vanity with _ and -"),
            "https://steamcommunity.com/id/my_user-1/myworkshopfiles/"
        );
        assert_eq!(
            build_user_workshop_base_url("76561198830579715").expect("valid steamid64"),
            "https://steamcommunity.com/profiles/76561198830579715/myworkshopfiles/"
        );
    }

    #[test]
    fn rejects_invalid_steam_user_identifiers() {
        for bad in [
            "",
            "   ",
            "../other",
            "penu01/../../admin",
            "penu01?appid=1",
            "penu01#frag",
            "penu 01",
            "penu@01",
        ] {
            assert!(
                build_user_workshop_base_url(bad).is_err(),
                "expected '{bad}' to be rejected"
            );
        }
    }

    #[test]
    fn parses_workshop_ids_and_paging_from_html() {
        let html = r#"
            <div class="workshopBrowsePagingInfo">Showing 1-6 of 6 entries</div>
            <div class="workshopItem">
                <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=2974901730" data-publishedfileid="2974901730"></a>
            </div>
            <div class="workshopItem">
                <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=2965105819" data-publishedfileid="2965105819"></a>
            </div>
            <div class="workshopItem">
                <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=2974901730" data-publishedfileid="2974901730"></a>
            </div>
        "#;

        let ids = parse_workshop_ids_from_html(html);
        assert_eq!(ids, vec!["2974901730", "2965105819"]);
        assert_eq!(parse_paging_info(html), Some((1, 6, 6)));
    }

    #[test]
    fn parses_workshop_ids_with_link_fallback() {
        let html = r#"
            <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=2933707467">2X XP</a>
            <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=2965081731">4X XP</a>
        "#;

        let ids = parse_workshop_ids_from_html(html);
        assert_eq!(ids, vec!["2933707467", "2965081731"]);
    }

    #[test]
    fn parses_published_file_details_response() {
        let fixture = r#"{
            "response": {
                "result": 1,
                "resultcount": 2,
                "publishedfiledetails": [
                    {
                        "publishedfileid": "2933707467",
                        "result": 1,
                        "title": "2X XP",
                        "description": "2X XP Mod\r\n- Compatible with ETS2 1.61.1.0s\r\nGitHub: https://github.com/penu01/ETS2-ATS-XP-Mods",
                        "time_updated": 1789673711,
                        "tags": [{"tag": "Other types"}]
                    },
                    {
                        "publishedfileid": "9999999999",
                        "result": 9
                    }
                ]
            }
        }"#;

        let mods = parse_published_file_details(fixture).expect("should parse Steam API JSON");
        assert_eq!(mods.len(), 1);
        let item = &mods[0];
        assert_eq!(item.published_file_id, "2933707467");
        assert_eq!(item.title, "2X XP");
        assert_eq!(item.supported_versions, vec!["1.61.1.0s"]);
        assert_eq!(item.time_updated, Some(1789673711));
        assert_eq!(item.tags, vec!["Other types"]);
        assert_eq!(
            item.url,
            "https://steamcommunity.com/sharedfiles/filedetails/?id=2933707467"
        );
    }

    #[test]
    fn extracts_versions_across_cascade() {
        // 1. Description wins over tags and title
        assert_eq!(
            extract_supported_versions(
                "- Compatible with ETS2 1.61.1.0s",
                &["1.50".to_string()],
                "[1.49] 1000X XP"
            ),
            vec!["1.61.1.0s"]
        );

        // 2. Fallback to tags when description has no version
        assert_eq!(
            extract_supported_versions(
                "Simple truck skin",
                &["Trucks".to_string(), "1.62.*".to_string()],
                "Cool Skin"
            ),
            vec!["1.62.*"]
        );

        // 3. Fallback to title when description and tags have no version
        assert_eq!(
            extract_supported_versions("No version here", &["Other".to_string()], "[1.62] My Mod"),
            vec!["1.62"]
        );

        // 4. Does not falsely match XP multipliers like "2X" or "1000X"
        assert!(extract_supported_versions(
            "Gives 1000X XP on every delivery",
            &["Other types".to_string()],
            "1000X XP"
        )
        .is_empty());
    }
}
