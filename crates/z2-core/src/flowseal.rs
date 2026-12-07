//! Flowseal `zapret-discord-youtube` bundle importer.
//!
//! A release is a zip containing `general*.bat` launchers, `lua/`, `lists/`
//! and `bin/`. The launchers are ordinary Windows batch files that eventually
//! run `winws2.exe` with a long argument list. We parse that list into
//! structured profiles instead of executing the batch file.
//!
//! The parser is intentionally conservative: it never runs batch code, never
//! expands environment variables other than the ones defined in the bundle
//! itself, and rejects profiles whose arguments contain NULs.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::error::{Error, Result};
use crate::profile::{
    parse_port_ranges, BypassMode, CaptureSpec, EngineKind, PortRange, Profile, ProfileSource,
};

/// Parse every profile-bearing `.bat` in an installed Flowseal bundle.
pub fn parse_bundle(bundle_dir: &Path, version: &str) -> Result<Vec<Profile>> {
    let mut shared = HashMap::new();
    let service = bundle_dir.join("service.bat");
    if let Ok(text) = fs::read_to_string(&service) {
        collect_set_variables(&text, bundle_dir, None, &mut shared);
    }

    let mut profiles = Vec::new();
    let mut files: Vec<PathBuf> = fs::read_dir(bundle_dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("bat"))
                .unwrap_or(false)
        })
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(|n| !n.eq_ignore_ascii_case("service.bat"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();

    for file in files {
        let Some(file_name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let text = fs::read_to_string(&file)?;
        let parsed = parse_bat(&text, bundle_dir, version, file_name, &shared)?;
        profiles.extend(parsed);
    }

    if profiles.is_empty() {
        return Err(Error::bundle(
            "no runnable profiles found in the Flowseal bundle",
        ));
    }
    Ok(profiles)
}

/// Parse one batch file. `shared` holds variables defined in `service.bat`.
pub fn parse_bat(
    text: &str,
    bundle_dir: &Path,
    version: &str,
    file_name: &str,
    shared: &HashMap<String, String>,
) -> Result<Vec<Profile>> {
    let mut vars = shared.clone();
    collect_set_variables(text, bundle_dir, Some(file_name), &mut vars);

    let lines = join_continuations(text);
    let command = lines
        .iter()
        .find_map(|line| find_engine_token(line))
        .ok_or_else(|| Error::bundle(format!("{file_name}: no winws2/winws command found")))?;

    let args = split_windows_args(&command);
    let engine_index = args
        .iter()
        .position(|arg| {
            let lower = arg.to_ascii_lowercase();
            lower.ends_with("winws2.exe") || lower.ends_with("winws.exe")
        })
        .ok_or_else(|| Error::bundle(format!("{file_name}: engine executable not found")))?;

    let raw_args: Vec<String> = args
        .into_iter()
        .skip(engine_index + 1)
        .map(|arg| expand_vars(&arg, &vars))
        .collect();

    let (globals, segments) = split_profiles(&raw_args);
    let slug = slugify(file_name);
    let mut out = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        let mut profile_args = globals.clone();
        profile_args.extend(segment.iter().cloned());
        profile_args.retain(|arg| !arg.trim().is_empty());

        let name = find_arg_value(&profile_args, "--name")
            .unwrap_or_else(|| profile_display_name(file_name, index));
        let capture = capture_from_args(&profile_args);
        let hostlists = collect_paths(&profile_args, "--hostlist");
        let ipsets = collect_paths(&profile_args, "--ipset");
        let mut exclusions = collect_paths(&profile_args, "--hostlist-exclude");
        exclusions.extend(collect_paths(&profile_args, "--ipset-exclude"));

        let profile = Profile {
            id: format!("flowseal-{}-{}-{}", slugify(version), slug, index),
            name,
            description: format!("Imported from Flowseal {version} ({file_name})"),
            source: ProfileSource::Flowseal {
                version: version.to_string(),
                file: file_name.to_string(),
            },
            engine: EngineKind::Winws2,
            mode: BypassMode::Full,
            args: profile_args,
            capture,
            hostlists,
            ipsets,
            exclusions,
            builtin: false,
        };
        profile.validate()?;
        out.push(profile);
    }
    Ok(out)
}

fn join_continuations(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("::")
            || trimmed.to_ascii_lowercase().starts_with("rem ")
        {
            continue;
        }
        if let Some(stripped) = line.strip_suffix('^') {
            current.push_str(stripped);
            current.push(' ');
        } else {
            current.push_str(line);
            if !current.trim().is_empty() {
                out.push(current.trim().to_string());
            }
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn find_engine_token(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    if !lower.contains("winws2.exe") && !lower.contains("winws.exe") {
        return None;
    }
    // Ignore `call service.bat ...` helpers and echo statements.
    if lower.trim_start().starts_with("echo ")
        || lower.trim_start().starts_with("call ")
        || lower.trim_start().starts_with("set ")
    {
        return None;
    }
    Some(line.to_string())
}

fn collect_set_variables(
    text: &str,
    bundle_dir: &Path,
    file_name: Option<&str>,
    vars: &mut HashMap<String, String>,
) {
    let re = Regex::new(r#"(?i)^\s*set\s+"?([A-Za-z_][A-Za-z0-9_]*)=(.*?)"?\s*$"#).unwrap();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if let Some(captures) = re.captures(line) {
            let key = captures[1].to_string();
            let mut value = captures[2].to_string();
            // `set "X=value"` leaves a trailing quote if the line is quoted;
            // strip a single wrapping quote pair.
            if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
                value = value[1..value.len() - 1].to_string();
            }
            value = expand_special_paths(&value, bundle_dir, file_name);
            vars.insert(key, value);
        }
    }
}

fn expand_special_paths(value: &str, bundle_dir: &Path, file_name: Option<&str>) -> String {
    let mut out = value.to_string();
    let dir = format!("{}/", bundle_dir.display());
    out = out.replace("%~dp0", &dir);
    if let Some(name) = file_name {
        let stem = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name);
        out = out.replace("%~n0", stem);
        out = out.replace("%~f0", &bundle_dir.join(name).display().to_string());
    }
    out
}

fn expand_vars(value: &str, vars: &HashMap<String, String>) -> String {
    let mut current = value.to_string();
    for _ in 0..10 {
        let mut changed = false;
        let mut next = String::with_capacity(current.len());
        let mut rest = current.as_str();
        while let Some(start) = rest.find('%') {
            next.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            if let Some(end) = after.find('%') {
                let key = &after[..end];
                if let Some(value) = vars.get(key) {
                    next.push_str(value);
                    changed = true;
                } else {
                    next.push('%');
                    next.push_str(key);
                    next.push('%');
                }
                rest = &after[end + 1..];
            } else {
                next.push_str(&rest[start..]);
                rest = "";
            }
        }
        next.push_str(rest);
        current = next;
        if !changed {
            break;
        }
    }
    current
}

/// Split a Windows command line into arguments, honouring double quotes.
/// Quotes are removed; spaces inside quotes become part of the argument.
pub fn split_windows_args(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

fn split_profiles(args: &[String]) -> (Vec<String>, Vec<Vec<String>>) {
    let first_new = args.iter().position(|arg| arg == "--new");
    let Some(first_new) = first_new else {
        return (Vec::new(), vec![args.to_vec()]);
    };
    let globals = args[..first_new].to_vec();
    let mut segments = Vec::new();
    let mut current = Vec::new();
    for arg in &args[first_new + 1..] {
        if arg == "--new" {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        } else {
            current.push(arg.clone());
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }
    if segments.is_empty() {
        segments.push(Vec::new());
    }
    (globals, segments)
}

fn find_arg_value(args: &[String], key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    args.iter()
        .find_map(|arg| {
            arg.strip_prefix(&prefix)
                .map(|v| v.trim_matches('"').to_string())
        })
        .filter(|v| !v.is_empty())
}

fn collect_paths(args: &[String], key: &str) -> Vec<String> {
    let prefix = format!("{key}=");
    args.iter()
        .filter_map(|arg| arg.strip_prefix(&prefix))
        .map(|v| v.trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

fn capture_from_args(args: &[String]) -> CaptureSpec {
    let mut tcp = Vec::new();
    let mut udp = Vec::new();
    for arg in args {
        if let Some(value) = arg
            .strip_prefix("--wf-tcp-out=")
            .or_else(|| arg.strip_prefix("--wf-tcp="))
            .or_else(|| arg.strip_prefix("--filter-tcp="))
        {
            tcp.extend(parse_port_ranges(value));
        }
        if let Some(value) = arg
            .strip_prefix("--wf-udp-out=")
            .or_else(|| arg.strip_prefix("--wf-udp="))
            .or_else(|| arg.strip_prefix("--filter-udp="))
        {
            udp.extend(parse_port_ranges(value));
        }
    }
    if tcp.is_empty() {
        tcp.push(PortRange::new(80, 80));
        tcp.push(PortRange::new(443, 443));
    }
    dedupe(&mut tcp);
    dedupe(&mut udp);
    CaptureSpec { tcp, udp }
}

fn dedupe(ranges: &mut Vec<PortRange>) {
    ranges.sort_by_key(|r| (r.from, r.to));
    ranges.dedup();
}

fn profile_display_name(file_name: &str, index: usize) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    if index == 0 {
        stem.to_string()
    } else {
        format!("{stem} #{index}")
    }
}

fn slugify(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAT: &str = r#"
@echo off
set "BIN=%~dp0bin\"
set "LISTS=%~dp0lists\"
set "GameFilterTCP=1024-65535"
cd /d %BIN%
start "zapret" /min "%BIN%winws2.exe" --wf-tcp-out=80,443,%GameFilterTCP% --wf-udp-out=443,19294-19344 ^
--lua-init=@"%LUA%zapret-lib.lua" ^
--template=i --ipset-exclude="%LISTS%ipset-exclude.txt" ^
--new ^
--name="Domain TLS" ^
--filter-tcp=80,443 --hostlist="%LISTS%list-general.txt" ^
--payload=tls_client_hello --lua-desync=multisplit:pos=1 ^
--new ^
--name="Discord Voice" --filter-udp=19294-19344
"#;

    #[test]
    fn splits_windows_arguments() {
        assert_eq!(
            split_windows_args(r#"winws2 --name="Domain TLS" --x=1"#),
            vec!["winws2", "--name=Domain TLS", "--x=1"]
        );
    }

    #[test]
    fn parses_profiles_with_globals_and_variables() {
        let dir = tempfile::tempdir().unwrap();
        let profiles = parse_bat(BAT, dir.path(), "2.0.0", "general.bat", &HashMap::new()).unwrap();
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].name, "Domain TLS");
        assert_eq!(profiles[1].name, "Discord Voice");
        assert!(profiles[0]
            .args
            .iter()
            .any(|a| a == "--wf-tcp-out=80,443,1024-65535"));
        assert!(profiles[0].hostlists.iter().any(
            |p| p.ends_with("lists/list-general.txt") || p.ends_with("lists\\list-general.txt")
        ));
        assert!(profiles[0].capture.tcp.iter().any(|r| r.contains(443)));
        assert!(profiles[1].capture.udp.iter().any(|r| r.contains(19300)));
    }

    #[test]
    fn ignores_service_bat_helpers() {
        let text = "call service.bat check_updates\nstart \"\" winws2.exe --name=x\n";
        let dir = tempfile::tempdir().unwrap();
        let profiles = parse_bat(text, dir.path(), "1", "general.bat", &HashMap::new()).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "x");
    }

    #[test]
    fn expands_shared_variables() {
        let mut shared = HashMap::new();
        shared.insert("LISTS".into(), "C:/pkg/lists/".into());
        let text = r#"start "" winws2.exe --hostlist="%LISTS%list.txt""#;
        let dir = tempfile::tempdir().unwrap();
        let profiles = parse_bat(text, dir.path(), "1", "general.bat", &shared).unwrap();
        assert!(profiles[0]
            .args
            .iter()
            .any(|a| a.contains("C:/pkg/lists/list.txt")));
    }
}
