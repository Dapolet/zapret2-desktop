use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Utc;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::{UpdateSource, UpdateSourceKind, UpdatesConfig};
use crate::error::{Error, Result};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub size: u64,
    pub download_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub html_url: String,
    pub body: String,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// Prefer a zip (streamable and supported by the built-in extractor), then
    /// a tar.gz. RAR is intentionally ignored: pulling in a RAR decoder is not
    /// worth the attack surface for a release asset that is also published as
    /// zip/tar.gz.
    pub fn preferred_asset(&self) -> Option<&ReleaseAsset> {
        for suffix in [".zip", ".tar.gz", ".tgz"] {
            if let Some(asset) = self
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(suffix))
            {
                return Some(asset);
            }
        }
        None
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateCheck {
    pub source_id: String,
    pub source_label: String,
    pub repo: String,
    pub kind: UpdateSourceKind,
    pub latest_tag: String,
    pub current_tag: Option<String>,
    pub update_available: bool,
    pub release: ReleaseInfo,
    pub checked_at: String,
    pub from_cache: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct CacheEntry {
    etag: Option<String>,
    release: Option<ReleaseInfo>,
    checked_at: Option<String>,
}

pub struct UpdateChecker {
    client: reqwest::Client,
    cache_dir: PathBuf,
}

impl UpdateChecker {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Result<Self> {
        let cache_dir = cache_dir.into();
        fs::create_dir_all(&cache_dir)?;
        let client = reqwest::Client::builder()
            .user_agent(format!(
                "zapret2-desktop/{} (+https://github.com/zapret2-desktop)",
                crate::version()
            ))
            .timeout(Duration::from_secs(20))
            .build()?;
        Ok(Self { client, cache_dir })
    }

    pub async fn check(
        &self,
        source: &UpdateSource,
        current_tag: Option<&str>,
        include_prerelease: bool,
    ) -> UpdateCheck {
        let checked_at = Utc::now().to_rfc3339();
        match self.check_inner(source, include_prerelease).await {
            Ok((release, from_cache)) => {
                let update_available = is_newer(current_tag, &release.tag);
                UpdateCheck {
                    source_id: source.id.clone(),
                    source_label: source.label.clone(),
                    repo: source.repo.clone(),
                    kind: source.kind.clone(),
                    latest_tag: release.tag.clone(),
                    current_tag: current_tag.map(str::to_string),
                    update_available,
                    release,
                    checked_at,
                    from_cache,
                    error: None,
                }
            }
            Err(err) => UpdateCheck {
                source_id: source.id.clone(),
                source_label: source.label.clone(),
                repo: source.repo.clone(),
                kind: source.kind.clone(),
                latest_tag: String::new(),
                current_tag: current_tag.map(str::to_string),
                update_available: false,
                release: ReleaseInfo {
                    tag: String::new(),
                    name: String::new(),
                    published_at: String::new(),
                    html_url: format!("https://github.com/{}/releases", source.repo),
                    body: String::new(),
                    prerelease: false,
                    assets: Vec::new(),
                },
                checked_at,
                from_cache: false,
                error: Some(err.to_string()),
            },
        }
    }

    pub async fn check_all(
        &self,
        config: &UpdatesConfig,
        installed: &HashMap<String, String>,
    ) -> Vec<UpdateCheck> {
        let mut out = Vec::new();
        for source in config.sources.iter().filter(|s| s.enabled) {
            let current = installed.get(&source.id).map(String::as_str);
            out.push(self.check(source, current, config.include_prerelease).await);
        }
        out
    }

    async fn check_inner(
        &self,
        source: &UpdateSource,
        include_prerelease: bool,
    ) -> Result<(ReleaseInfo, bool)> {
        let cache_path = self.cache_path(&source.id);
        let cached = read_cache(&cache_path).unwrap_or_default();

        let mut request = self
            .client
            .get(format!(
                "https://api.github.com/repos/{}/releases/latest",
                source.repo
            ))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = &cached.etag {
            request = request.header("If-None-Match", etag);
        }

        let response = request.send().await?;
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            if let Some(release) = cached.release {
                return Ok((release, true));
            }
        }

        if response.status().is_success() {
            let etag = response
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let release = parse_release(response.json::<serde_json::Value>().await?)?;
            if release.prerelease && !include_prerelease {
                // /releases/latest should already exclude prereleases. If a
                // repository marks a release oddly, fall through to the list.
                if let Some(stable) = self.latest_stable(&source.repo).await? {
                    write_cache(
                        &cache_path,
                        &CacheEntry {
                            etag,
                            release: Some(stable.clone()),
                            checked_at: Some(Utc::now().to_rfc3339()),
                        },
                    )?;
                    return Ok((stable, false));
                }
            }
            write_cache(
                &cache_path,
                &CacheEntry {
                    etag,
                    release: Some(release.clone()),
                    checked_at: Some(Utc::now().to_rfc3339()),
                },
            )?;
            return Ok((release, false));
        }

        // 403 (unauthenticated rate limit), 5xx, or a transient network error:
        // fall back to the Atom feed, which has no API quota.
        if let Ok(release) = self.atom_fallback(&source.repo).await {
            write_cache(
                &cache_path,
                &CacheEntry {
                    etag: None,
                    release: Some(release.clone()),
                    checked_at: Some(Utc::now().to_rfc3339()),
                },
            )?;
            return Ok((release, false));
        }

        if let Some(release) = cached.release {
            return Ok((release, true));
        }

        Err(Error::Network(format!(
            "GitHub returned {} for {}",
            response.status(),
            source.repo
        )))
    }

    async fn latest_stable(&self, repo: &str) -> Result<Option<ReleaseInfo>> {
        let response = self
            .client
            .get(format!(
                "https://api.github.com/repos/{repo}/releases?per_page=10"
            ))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await?;
        if !response.status().is_success() {
            return Ok(None);
        }
        let values = response.json::<Vec<serde_json::Value>>().await?;
        for value in values {
            if value
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                continue;
            }
            return parse_release(value).map(Some);
        }
        Ok(None)
    }

    /// Very small Atom reader. GitHub publishes the release tag as the entry
    /// title and the release page as the entry link; that is all we need when
    /// the API is rate-limited.
    async fn atom_fallback(&self, repo: &str) -> Result<ReleaseInfo> {
        let response = self
            .client
            .get(format!("https://github.com/{repo}/releases.atom"))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(Error::Network(format!(
                "Atom feed returned {} for {repo}",
                response.status()
            )));
        }
        let text = response.text().await?;
        parse_atom_entry(&text)
            .ok_or_else(|| Error::Network(format!("could not parse the release feed for {repo}")))
    }

    fn cache_path(&self, source_id: &str) -> PathBuf {
        let safe: String = source_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.cache_dir.join(format!("{safe}.json"))
    }
}

fn parse_release(value: serde_json::Value) -> Result<ReleaseInfo> {
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| Error::Network("release has no tag_name".into()))?
        .to_string();
    let assets = value
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|asset| {
                    Some(ReleaseAsset {
                        name: asset.get("name")?.as_str()?.to_string(),
                        size: asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
                        download_url: asset.get("browser_download_url")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(ReleaseInfo {
        tag,
        name: value
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        published_at: value
            .get("published_at")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        html_url: value
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        body: value
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        prerelease: value
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        assets,
    })
}

fn parse_atom_entry(text: &str) -> Option<ReleaseInfo> {
    let entry = Regex::new(r"(?s)<entry>.*?</entry>")
        .ok()?
        .find(text)?
        .as_str();
    let title = Regex::new(r"(?s)<title>(.*?)</title>")
        .ok()?
        .captures(entry)?[1]
        .trim()
        .to_string();
    let link = Regex::new(r#"<link[^>]*href="([^"]+)""#)
        .ok()?
        .captures(entry)?[1]
        .to_string();
    let published = Regex::new(r"(?s)<updated>(.*?)</updated>")
        .ok()
        .and_then(|re| re.captures(entry))
        .map(|c| c[1].to_string())
        .unwrap_or_default();
    Some(ReleaseInfo {
        tag: xml_unescape(&title),
        name: xml_unescape(&title),
        published_at: published,
        html_url: xml_unescape(&link),
        body: String::new(),
        prerelease: false,
        assets: Vec::new(),
    })
}

fn xml_unescape(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// Compare tags loosely. `2.0.0`, `v2.0.0`, `release-2.0.0` are all accepted.
pub fn is_newer(current: Option<&str>, latest: &str) -> bool {
    let latest = normalize_version(latest);
    let Some(current) = current else {
        return !latest.is_empty();
    };
    let current = normalize_version(current);
    if current.is_empty() || latest.is_empty() {
        return current != latest;
    }
    match (
        semver::Version::parse(&current),
        semver::Version::parse(&latest),
    ) {
        (Ok(current), Ok(latest)) => latest > current,
        _ => latest != current,
    }
}

fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_prefix = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    // Keep the leading numeric dotted section; ignore suffixes like -beta.1
    // only if semver cannot parse it (semver handles them fine).
    without_prefix.to_string()
}

fn read_cache(path: &Path) -> Option<CacheEntry> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_cache(path: &Path, entry: &CacheEntry) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(entry)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text)?;
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_tags() {
        assert!(is_newer(Some("2.0.0"), "2.0.1"));
        assert!(is_newer(Some("v2.0.0"), "v2.0.1"));
        assert!(!is_newer(Some("2.0.1"), "2.0.1"));
        assert!(!is_newer(Some("2.1.0"), "2.0.9"));
        assert!(is_newer(None, "1.0.0"));
    }

    #[test]
    fn parses_atom_entry() {
        let xml = r#"<feed><entry>
            <title>2.0.1</title>
            <updated>2026-12-01T00:00:00Z</updated>
            <link rel="alternate" href="https://github.com/x/y/releases/tag/2.0.1"/>
        </entry></feed>"#;
        let release = parse_atom_entry(xml).unwrap();
        assert_eq!(release.tag, "2.0.1");
        assert_eq!(
            release.html_url,
            "https://github.com/x/y/releases/tag/2.0.1"
        );
    }

    #[test]
    fn prefers_zip_assets() {
        let release = ReleaseInfo {
            tag: "1".into(),
            name: "1".into(),
            published_at: String::new(),
            html_url: String::new(),
            body: String::new(),
            prerelease: false,
            assets: vec![
                ReleaseAsset {
                    name: "x.rar".into(),
                    size: 1,
                    download_url: String::new(),
                },
                ReleaseAsset {
                    name: "x.zip".into(),
                    size: 2,
                    download_url: String::new(),
                },
            ],
        };
        assert_eq!(release.preferred_asset().unwrap().name, "x.zip");
    }
}
