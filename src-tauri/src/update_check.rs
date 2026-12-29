//! Manual, read-only update check for the Linux V1 release.
//!
//! This module never runs on startup. It is invoked only when the reader
//! explicitly presses "Check for Updates" in Settings, keeping Read Directly's
//! zero-external-socket offline guarantee intact.

use reqwest::redirect::Policy;
use serde::Serialize;
use std::cmp::Ordering;
use std::time::Duration;

const RELEASES_URL: &str = "https://github.com/plicanop/graceread/releases";
const LATEST_API: &str = "https://api.github.com/repos/plicanop/graceread/releases/latest";
const MAX_RELEASE_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub status: String,
}

fn unavailable() -> UpdateInfo {
    UpdateInfo {
        current_version: env!("CARGO_PKG_VERSION").to_owned(),
        latest_version: None,
        update_available: false,
        release_url: RELEASES_URL.to_owned(),
        status: "unavailable".to_owned(),
    }
}

fn parse_version(version: &str) -> Option<[u64; 3]> {
    let trimmed = version.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = trimmed
        .split(['-', '+'])
        .next()
        .filter(|core| !core.is_empty())?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([major, minor, patch])
}

pub fn compare_versions(current: &str, latest: &str) -> Option<Ordering> {
    Some(parse_version(current)?.cmp(&parse_version(latest)?))
}

pub fn valid_release_url(url: &str) -> bool {
    if url.is_empty() || url.len() > 512 || url.contains([' ', '\\', '@']) {
        return false;
    }
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.port().is_none()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path().starts_with("/plicanop/graceread/")
}

fn api_url() -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(LATEST_API).ok()?;
    if url.scheme() == "https"
        && url.host_str() == Some("api.github.com")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/repos/plicanop/graceread/releases/latest"
    {
        Some(url)
    } else {
        None
    }
}

#[tauri::command]
pub async fn check_for_updates() -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_owned();
    let fallback = unavailable();
    let Some(url) = api_url() else {
        return fallback;
    };
    let Ok(client) = reqwest::Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .user_agent(format!("GraceRead/{current}"))
        .build()
    else {
        return fallback;
    };
    let Ok(response) = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    else {
        return fallback;
    };
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|length| length > MAX_RELEASE_BYTES as u64)
    {
        return fallback;
    }
    let Ok(bytes) = response.bytes().await else {
        return fallback;
    };
    if bytes.len() > MAX_RELEASE_BYTES {
        return fallback;
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return fallback;
    };
    let Some(tag) = value
        .get("tag_name")
        .and_then(|tag| tag.as_str())
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
    else {
        return fallback;
    };
    let latest = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag)
        .to_owned();
    let Some(ordering) = compare_versions(&current, &latest) else {
        return fallback;
    };
    let release_url = value
        .get("html_url")
        .and_then(|url| url.as_str())
        .filter(|url| valid_release_url(url))
        .unwrap_or(RELEASES_URL)
        .to_owned();
    let update_available = ordering == Ordering::Less;
    UpdateInfo {
        current_version: current,
        latest_version: Some(latest),
        update_available,
        release_url,
        status: if update_available {
            "update_available".to_owned()
        } else {
            "up_to_date".to_owned()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_prefix_and_numeric_ordering() {
        assert_eq!(compare_versions("1.0.0", "1.0.1"), Some(Ordering::Less));
        assert_eq!(compare_versions("1.0.0", "v1.0.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("1.2.0", "1.10.0"), Some(Ordering::Less));
        assert_eq!(compare_versions("2.0.0", "1.9.9"), Some(Ordering::Greater));
        assert_eq!(compare_versions("1.0.0", "1.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("1.0.0", "not-a-version"), None);
    }

    #[test]
    fn release_urls_are_strictly_allowlisted() {
        assert!(valid_release_url(
            "https://github.com/plicanop/graceread/releases/tag/v1.0.0"
        ));
        for bad in [
            "http://github.com/plicanop/graceread/releases/tag/v1.0.0",
            "https://evil.example/plicanop/graceread/releases/tag/v1.0.0",
            "https://github.com/other/graceread/releases/tag/v1.0.0",
            "https://github.com/plicanop/graceread.evil/releases",
            "https://user@github.com/plicanop/graceread/releases",
            "",
        ] {
            assert!(!valid_release_url(bad), "must reject {bad}");
        }
    }

    #[test]
    fn unavailable_falls_back_to_the_public_releases_page() {
        let info = unavailable();
        assert_eq!(info.status, "unavailable");
        assert!(!info.update_available);
        assert_eq!(info.release_url, RELEASES_URL);
        assert_eq!(info.latest_version, None);
    }
}
