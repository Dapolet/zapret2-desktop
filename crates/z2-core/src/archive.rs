use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 32;

/// Extract a release archive into `dest`, rejecting traversal, absolute paths,
/// symlinks, devices and oversized payloads.
pub fn extract_auto(bytes: &[u8], filename: &str, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        extract_zip(bytes, dest)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        extract_tar_gz(bytes, dest)
    } else {
        Err(Error::bundle(format!(
            "unsupported archive format: {filename}"
        )))
    }
}

pub fn extract_zip(bytes: &[u8], dest: &Path) -> Result<()> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| Error::bundle(format!("invalid zip archive: {e}")))?;
    if archive.len() > MAX_FILES {
        return Err(Error::bundle("archive contains too many files"));
    }

    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|e| Error::bundle(format!("cannot read zip entry: {e}")))?;
        if file.is_symlink() {
            return Err(Error::bundle("archive contains a symbolic link"));
        }
        let Some(relative) = file.enclosed_name() else {
            return Err(Error::bundle("archive entry escapes the destination"));
        };
        let target = safe_join(dest, relative.as_ref())?;

        if file.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if file.size() > MAX_TOTAL_BYTES.saturating_sub(total) {
            return Err(Error::bundle("archive is larger than the extraction limit"));
        }
        total += file.size();

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&target)?;
        std::io::copy(&mut file, &mut out)?;
        #[cfg(unix)]
        if let Some(mode) = file.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target, fs::Permissions::from_mode(mode & 0o755));
        }
    }
    strip_single_root(dest)?;
    Ok(())
}

pub fn extract_tar_gz(bytes: &[u8], dest: &Path) -> Result<()> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    let mut total = 0u64;
    let mut count = 0usize;

    for entry in archive
        .entries()
        .map_err(|e| Error::bundle(format!("invalid tar archive: {e}")))?
    {
        let mut entry = entry.map_err(|e| Error::bundle(format!("cannot read tar entry: {e}")))?;
        count += 1;
        if count > MAX_FILES {
            return Err(Error::bundle("archive contains too many files"));
        }
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err(Error::bundle(
                "archive contains a link or special file, which is not allowed",
            ));
        }
        let path = entry
            .path()
            .map_err(|e| Error::bundle(format!("invalid tar path: {e}")))?
            .to_path_buf();
        let target = safe_join(dest, &path)?;
        if kind.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        let size = entry.header().size().unwrap_or(0);
        if size > MAX_TOTAL_BYTES.saturating_sub(total) {
            return Err(Error::bundle("archive is larger than the extraction limit"));
        }
        total += size;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&target)?;
        let mut limited = entry.by_ref().take(size);
        std::io::copy(&mut limited, &mut out)?;
        #[cfg(unix)]
        if let Ok(mode) = entry.header().mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target, fs::Permissions::from_mode(mode & 0o755));
        }
    }
    strip_single_root(dest)?;
    Ok(())
}

/// Many release archives wrap everything in a single version directory. After
/// extraction, move that directory's children up so the on-disk layout is
/// stable (`lua/`, `lists/`, `bin/`, ...).
pub fn strip_single_root(dest: &Path) -> Result<()> {
    let entries: Vec<_> = fs::read_dir(dest)?.filter_map(|e| e.ok()).collect();
    if entries.len() != 1 {
        return Ok(());
    }
    let root = entries[0].path();
    if !root.is_dir() {
        return Ok(());
    }
    let children: Vec<_> = fs::read_dir(&root)?.filter_map(|e| e.ok()).collect();
    for child in children {
        let from = child.path();
        let name = child.file_name();
        let to = dest.join(name);
        if to.exists() {
            // Collision (for example a hidden top-level file): leave the
            // wrapper in place rather than overwriting user data.
            return Ok(());
        }
        fs::rename(&from, &to)?;
    }
    let _ = fs::remove_dir(&root);
    Ok(())
}

fn safe_join(base: &Path, relative: &Path) -> Result<PathBuf> {
    let mut depth = 0usize;
    for component in relative.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(Error::bundle("archive path escapes the destination"));
            }
        }
    }
    if depth > MAX_DEPTH {
        return Err(Error::bundle("archive path is too deep"));
    }
    Ok(base.join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal() {
        let dir = tempfile::tempdir().unwrap();
        assert!(safe_join(dir.path(), Path::new("../etc/passwd")).is_err());
        assert!(safe_join(dir.path(), Path::new("/etc/passwd")).is_err());
        assert!(safe_join(dir.path(), Path::new("lua/file.lua")).is_ok());
    }

    #[test]
    fn strips_a_single_wrapper_directory() {
        let dir = tempfile::tempdir().unwrap();
        let wrapper = dir.path().join("pkg-1.0");
        fs::create_dir_all(wrapper.join("lua")).unwrap();
        fs::write(wrapper.join("lua/a.lua"), "x").unwrap();
        strip_single_root(dir.path()).unwrap();
        assert!(dir.path().join("lua/a.lua").exists());
    }
}
