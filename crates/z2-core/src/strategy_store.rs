use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::archive;
use crate::error::{Error, Result};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstalledBundle {
    pub source_id: String,
    pub version: String,
    pub path: PathBuf,
    pub installed_at: String,
    pub files: usize,
    pub bytes: u64,
    /// Number of parseable profiles found in the bundle (filled by the
    /// importer after parsing).
    #[serde(default)]
    pub profile_count: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ActiveMap {
    active: BTreeMap<String, String>,
}

/// Versioned on-disk store for imported strategy bundles.
///
/// Layout:
/// ```text
/// strategies/
///   flowseal/
///     2.0.0/
///       bundle.json
///       lua/...
///       lists/...
///     2.0.1/
///   active.json
/// ```
pub struct StrategyStore {
    root: PathBuf,
}

impl StrategyStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn install_archive(
        &self,
        source_id: &str,
        version: &str,
        filename: &str,
        bytes: &[u8],
    ) -> Result<InstalledBundle> {
        let source_id = sanitize_component(source_id, "source id")?;
        let version = sanitize_component(version, "version")?;
        fs::create_dir_all(&self.root)?;

        let temp = self
            .root
            .join(format!(".tmp-{}-{}", source_id, Uuid::new_v4()));
        fs::create_dir_all(&temp)?;

        let extracted = archive::extract_auto(bytes, filename, &temp);
        if let Err(err) = extracted {
            let _ = fs::remove_dir_all(&temp);
            return Err(err);
        }

        let (files, size) = measure(&temp)?;
        if files == 0 {
            let _ = fs::remove_dir_all(&temp);
            return Err(Error::bundle("archive was empty"));
        }

        let bundle_dir = self.root.join(&source_id).join(&version);
        if bundle_dir.exists() {
            // Re-importing the same version replaces it atomically enough:
            // the new copy is already complete in `temp`.
            let backup = self
                .root
                .join(format!(".old-{}-{}", source_id, Uuid::new_v4()));
            fs::rename(&bundle_dir, &backup)?;
            if let Err(err) = fs::rename(&temp, &bundle_dir) {
                let _ = fs::rename(&backup, &bundle_dir);
                let _ = fs::remove_dir_all(&temp);
                return Err(err.into());
            }
            let _ = fs::remove_dir_all(backup);
        } else {
            fs::create_dir_all(bundle_dir.parent().unwrap_or(&self.root))?;
            fs::rename(&temp, &bundle_dir)?;
        }

        let bundle = InstalledBundle {
            source_id: source_id.clone(),
            version: version.clone(),
            path: bundle_dir.clone(),
            installed_at: Utc::now().to_rfc3339(),
            files,
            bytes: size,
            profile_count: 0,
        };
        write_json(&bundle_dir.join("bundle.json"), &bundle)?;
        self.set_active(&source_id, &version)?;
        Ok(bundle)
    }

    pub fn list(&self) -> Vec<InstalledBundle> {
        let mut out = Vec::new();
        let Ok(sources) = fs::read_dir(&self.root) else {
            return out;
        };
        for source in sources.flatten() {
            if !source.path().is_dir() {
                continue;
            }
            let name = source.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(versions) = fs::read_dir(source.path()) else {
                continue;
            };
            for version in versions.flatten() {
                if !version.path().is_dir() {
                    continue;
                }
                let manifest = version.path().join("bundle.json");
                if let Ok(text) = fs::read_to_string(&manifest) {
                    if let Ok(bundle) = serde_json::from_str::<InstalledBundle>(&text) {
                        out.push(bundle);
                    }
                }
            }
        }
        out.sort_by(|a, b| {
            a.source_id
                .cmp(&b.source_id)
                .then_with(|| a.version.cmp(&b.version))
        });
        out
    }

    pub fn active(&self, source_id: &str) -> Option<InstalledBundle> {
        let map = self.active_map().ok()?;
        let version = map.active.get(source_id)?;
        let manifest = self.root.join(source_id).join(version).join("bundle.json");
        let text = fs::read_to_string(manifest).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn set_active(&self, source_id: &str, version: &str) -> Result<()> {
        let source_id = sanitize_component(source_id, "source id")?;
        let version = sanitize_component(version, "version")?;
        if !self.root.join(&source_id).join(&version).is_dir() {
            return Err(Error::bundle(format!(
                "bundle {source_id}/{version} is not installed"
            )));
        }
        let mut map = self.active_map().unwrap_or_default();
        map.active.insert(source_id, version);
        write_json(&self.root.join("active.json"), &map)
    }

    pub fn remove(&self, source_id: &str, version: &str) -> Result<()> {
        let source_id = sanitize_component(source_id, "source id")?;
        let version = sanitize_component(version, "version")?;
        let dir = self.root.join(&source_id).join(&version);
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        let mut map = self.active_map().unwrap_or_default();
        if map.active.get(&source_id) == Some(&version) {
            map.active.remove(&source_id);
            write_json(&self.root.join("active.json"), &map)?;
        }
        Ok(())
    }

    fn active_map(&self) -> Result<ActiveMap> {
        let path = self.root.join("active.json");
        if !path.exists() {
            return Ok(ActiveMap::default());
        }
        let text = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }
}

fn sanitize_component(value: &str, what: &str) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.len() > 128
        || trimmed
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+')))
    {
        return Err(Error::bundle(format!("invalid {what}: {value}")));
    }
    Ok(trimmed.to_string())
}

fn measure(root: &Path) -> Result<(usize, u64)> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir)?.flatten() {
            let path = entry.path();
            let meta = entry.metadata()?;
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    Ok((files, bytes))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value)?;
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
    use std::io::Write;

    fn zip_with(files: &[(&str, &str)]) -> Vec<u8> {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default();
            for (name, content) in files {
                zip.start_file(*name, options).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        buffer.into_inner()
    }

    #[test]
    fn installs_and_activates_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let store = StrategyStore::new(dir.path());
        let bytes = zip_with(&[("pkg-2.0.0/lua/a.lua", "x"), ("pkg-2.0.0/lists/l.txt", "y")]);
        let bundle = store
            .install_archive("flowseal", "2.0.0", "bundle.zip", &bytes)
            .unwrap();
        assert_eq!(bundle.files, 2);
        assert!(bundle.path.join("lua/a.lua").exists());
        assert_eq!(store.active("flowseal").unwrap().version, "2.0.0");
    }

    #[test]
    fn rejects_bad_component_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = StrategyStore::new(dir.path());
        let bytes = zip_with(&[("a", "x")]);
        assert!(store
            .install_archive("../evil", "1", "bundle.zip", &bytes)
            .is_err());
    }
}
