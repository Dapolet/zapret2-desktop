use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::sanitize_port_spec;

/// Which engine binary a profile is written for.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EngineKind {
    /// bol-van/zapret2 on Windows (WinDivert).
    Winws2,
    /// bol-van/zapret2 on Linux (nftables/NFQUEUE).
    Nfqws2,
    /// bol-van/zapret v1 tpws on macOS (transparent TCP proxy).
    Tpws,
}

impl EngineKind {
    pub fn current() -> Self {
        #[cfg(windows)]
        {
            Self::Winws2
        }
        #[cfg(target_os = "linux")]
        {
            Self::Nfqws2
        }
        #[cfg(target_os = "macos")]
        {
            Self::Tpws
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            Self::Tpws
        }
    }

    pub fn binary_name(self) -> &'static str {
        match self {
            Self::Winws2 => "winws2",
            Self::Nfqws2 => "nfqws2",
            Self::Tpws => "tpws",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Winws2 => "winws2 (zapret2)",
            Self::Nfqws2 => "nfqws2 (zapret2)",
            Self::Tpws => "tpws (zapret v1, macOS)",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BypassMode {
    #[default]
    Full,
    Strict,
    Gaming,
}

impl BypassMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Strict => "strict",
            Self::Gaming => "gaming",
        }
    }
}

/// Where a profile came from. Imported Flowseal profiles keep the upstream
/// version and file name so the UI can explain what is installed and offer a
/// one-click rollback.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ProfileSource {
    Builtin,
    Flowseal { version: String, file: String },
    Custom,
}

impl ProfileSource {
    pub fn label(&self) -> String {
        match self {
            Self::Builtin => "Built-in".into(),
            Self::Flowseal { version, .. } => format!("Flowseal {version}"),
            Self::Custom => "Custom".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortRange {
    pub from: u16,
    pub to: u16,
}

impl PortRange {
    pub fn new(from: u16, to: u16) -> Self {
        Self {
            from: from.min(to),
            to: from.max(to),
        }
    }

    pub fn contains(self, port: u16) -> bool {
        (self.from..=self.to).contains(&port)
    }
}

/// Ports that should be intercepted for a profile. The platform layer turns
/// this into PF/NFT/WinDivert filters.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaptureSpec {
    pub tcp: Vec<PortRange>,
    pub udp: Vec<PortRange>,
}

impl Default for CaptureSpec {
    fn default() -> Self {
        Self {
            tcp: vec![PortRange::new(80, 80), PortRange::new(443, 443)],
            udp: vec![PortRange::new(443, 443)],
        }
    }
}

impl CaptureSpec {
    pub fn tcp_ports_csv(&self) -> String {
        ranges_csv(&self.tcp)
    }

    pub fn udp_ports_csv(&self) -> String {
        ranges_csv(&self.udp)
    }
}

fn ranges_csv(ranges: &[PortRange]) -> String {
    ranges
        .iter()
        .map(|r| {
            if r.from == r.to {
                r.from.to_string()
            } else {
                format!("{}-{}", r.from, r.to)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Parse `80,443,19294-19344` into ranges. Returns an empty list for garbage;
/// callers should fall back to a safe default.
pub fn parse_port_ranges(raw: &str) -> Vec<PortRange> {
    let sanitized = sanitize_port_spec(raw, "");
    if sanitized.is_empty() {
        return Vec::new();
    }
    sanitized
        .split(',')
        .filter_map(|item| {
            if let Some((from, to)) = item.split_once('-') {
                let from = from.parse::<u16>().ok()?;
                let to = to.parse::<u16>().ok()?;
                Some(PortRange::new(from, to))
            } else {
                let port = item.parse::<u16>().ok()?;
                Some(PortRange::new(port, port))
            }
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: ProfileSource,
    pub engine: EngineKind,
    pub mode: BypassMode,
    /// Engine arguments. For tpws these are tpws options; for winws2/nfqws2
    /// they are zapret2 options.
    pub args: Vec<String>,
    pub capture: CaptureSpec,
    /// Absolute paths to host lists (one domain per line, `#` comments).
    pub hostlists: Vec<String>,
    /// Absolute paths to IP/CIDR lists.
    pub ipsets: Vec<String>,
    /// Hosts/IPs that must never be touched (banks, government, local LAN).
    pub exclusions: Vec<String>,
    pub builtin: bool,
}

impl Profile {
    pub fn validate(&self) -> crate::Result<()> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err(crate::Error::bundle(
                "profile id and name must not be empty",
            ));
        }
        if self.args.len() > 512 {
            return Err(crate::Error::bundle("profile has too many arguments"));
        }
        for arg in &self.args {
            if arg.contains('\0') || arg.len() > 8192 {
                return Err(crate::Error::bundle("profile contains an invalid argument"));
            }
            if !arg.starts_with("--") {
                return Err(crate::Error::bundle(format!(
                    "profile argument does not start with --: {arg}"
                )));
            }
        }
        Ok(())
    }
}

/// Extra validation before a *root* daemon launches an engine with arguments
/// supplied by a desktop client. This keeps a buggy or compromised GUI from
/// turning `--lua-init=@/etc/shadow` into a root file read.
pub fn validate_runtime_profile(
    profile: &Profile,
    allowed_roots: &[std::path::PathBuf],
) -> crate::Result<()> {
    profile.validate()?;
    for arg in &profile.args {
        let Some((key, value)) = arg.split_once('=') else {
            continue;
        };
        if !is_path_bearing(key) {
            continue;
        }
        let value = value.strip_prefix('@').unwrap_or(value);
        if value.is_empty() {
            continue;
        }
        let path = std::path::Path::new(value);
        let looks_like_path = path.is_absolute() || value.contains('/') || value.contains('\\');
        if !looks_like_path {
            continue;
        }
        if path.is_absolute() {
            let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            let allowed = allowed_roots.iter().any(|root| {
                let root = root.canonicalize().unwrap_or_else(|_| root.clone());
                canonical.starts_with(&root)
            });
            if !allowed {
                return Err(crate::Error::permission(format!(
                    "profile path is outside the app directories: {value}"
                )));
            }
        } else if path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err(crate::Error::permission(format!(
                "profile path may not contain '..': {value}"
            )));
        }
    }
    Ok(())
}

fn is_path_bearing(key: &str) -> bool {
    matches!(
        key,
        "--lua-init"
            | "--hostlist"
            | "--hostlist-exclude"
            | "--ipset"
            | "--ipset-exclude"
            | "--hostlist-auto"
            | "--hostlist-auto-debug"
            | "--writable"
            | "--pidfile"
            | "--debug"
    )
}

/// Resolve resource-relative paths in a profile against the caller's resource
/// directory. Absolute paths (for example an imported Flowseal bundle) are left
/// untouched. This is what lets the .app and the installed helper share the
/// same built-in profiles even though their resources live in different places.
pub fn resolve_resource_paths(paths: &[String], base: &std::path::Path) -> Vec<String> {
    paths
        .iter()
        .map(|value| {
            let path = std::path::Path::new(value);
            if path.is_absolute() {
                value.clone()
            } else {
                base.join(path).display().to_string()
            }
        })
        .collect()
}

/// Resolve path-bearing `--key=value` arguments. Non-path values such as
/// `--debug=1` or `--debug=syslog` are preserved.
pub fn resolve_profile_args(args: &[String], base: &std::path::Path) -> Vec<String> {
    args.iter()
        .map(|arg| {
            let Some((key, value)) = arg.split_once('=') else {
                return arg.clone();
            };
            if !is_path_bearing(key) || value.is_empty() {
                return arg.clone();
            }
            let at_prefix = value.starts_with('@');
            let raw = value.strip_prefix('@').unwrap_or(value);
            let should_resolve = at_prefix
                || std::path::Path::new(raw).is_absolute()
                || raw.contains('/')
                || raw.contains('\\')
                || matches!(
                    key,
                    "--lua-init"
                        | "--hostlist"
                        | "--hostlist-exclude"
                        | "--ipset"
                        | "--ipset-exclude"
                        | "--hostlist-auto"
                        | "--hostlist-auto-debug"
                        | "--pidfile"
                        | "--writable"
                );
            if !should_resolve {
                return arg.clone();
            }
            let path = std::path::Path::new(raw);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                base.join(path)
            };
            let mut out = String::with_capacity(arg.len() + 32);
            out.push_str(key);
            out.push('=');
            if at_prefix {
                out.push('@');
            }
            out.push_str(&resolved.display().to_string());
            out
        })
        .collect()
}

/// Built-in profiles. These are the "just works" presets shown on first run.
///
/// Windows/Linux use the bundled zapret2 Lua presets; macOS uses tpws because
/// zapret2 has no macOS engine. The macOS defaults are deliberately
/// conservative: one or two split positions and `--disorder`, which is the
/// combination bol-van documents as most reliable on BSD/macOS.
pub fn builtin_profiles(engine: EngineKind, _resources: &Path) -> Vec<Profile> {
    // Resource paths are stored relative to the resource root. The GUI and the
    // installed helper resolve them against their own copies, so a profile works
    // both from the .app bundle and from the helper's private resources.
    let general = Some("lists/list-general.txt".to_string());
    let exclude = Some("lists/list-exclude.txt".to_string());
    let google = Some("lists/list-google.txt".to_string());

    match engine {
        EngineKind::Tpws => {
            let mut profiles = vec![
                tpws_profile(
                    "builtin-macos-balanced",
                    "YouTube & Discord (balanced)",
                    "One split at the start of the request plus disorder. The safest default on macOS.",
                    vec!["--split-pos=1,midsld", "--disorder"],
                    [general.clone(), google.clone()].into_iter().flatten().collect(),
                    exclude.clone().into_iter().collect(),
                ),
                tpws_profile(
                    "builtin-macos-tlsrec",
                    "Aggressive (TLS record split)",
                    "Adds a TLS record split at the SNI boundary. Faster on some ISPs, but a few middleboxes reject it.",
                    vec![
                        "--split-pos=1,midsld",
                        "--disorder",
                        "--tlsrec=sniext",
                    ],
                    [general, google].into_iter().flatten().collect(),
                    exclude.into_iter().collect(),
                ),
                tpws_profile(
                    "builtin-macos-simple",
                    "Simple split",
                    "A single split with no disorder. Try this if the balanced preset causes warnings or stalls.",
                    vec!["--split-pos=1"],
                    Vec::new(),
                    Vec::new(),
                ),
            ];
            for profile in &mut profiles {
                profile.description = profile.description.trim().to_string();
            }
            profiles
        }
        EngineKind::Winws2 => vec![
            Profile {
                id: "builtin-winws2-flowseal".into(),
                name: "zapret2 (Lua preset)".into(),
                description:
                    "Uses the bundled zapret2 Lua presets. Import a Flowseal release for tuned, per-service profiles."
                        .into(),
                source: ProfileSource::Builtin,
                engine,
                mode: BypassMode::Full,
                args: vec![
                    "--wf-tcp-out=80,443,2053,2083,2087,2096,8443".into(),
                    "--wf-udp-out=443,19294-19344,50000-50100".into(),
                    "--lua-init=@lua/zapret-lib.lua".to_string(),
                    "--lua-init=@lua/zapret-antidpi.lua".to_string(),
                    "--filter-tcp=443".into(),
                    "--payload=tls_client_hello".into(),
                    "--lua-desync=multisplit:pos=1:seqovl=681:seqovl_pattern=tls_google".into(),
                ],
                capture: capture_default(),
                hostlists: general.into_iter().collect(),
                ipsets: Vec::new(),
                exclusions: exclude.into_iter().collect(),
                builtin: true,
            },
        ],
        EngineKind::Nfqws2 => vec![
            Profile {
                id: "builtin-nfqws2-flowseal".into(),
                name: "zapret2 (Lua preset)".into(),
                description:
                    "Uses the bundled zapret2 Lua presets through nftables/NFQUEUE. Import a Flowseal release for tuned profiles."
                        .into(),
                source: ProfileSource::Builtin,
                engine,
                mode: BypassMode::Full,
                args: vec![
                    "--qnum=200".into(),
                    "--lua-init=@lua/zapret-lib.lua".to_string(),
                    "--lua-init=@lua/zapret-antidpi.lua".to_string(),
                    "--filter-tcp=443".into(),
                    "--payload=tls_client_hello".into(),
                    "--lua-desync=multisplit:pos=1:seqovl=681:seqovl_pattern=tls_google".into(),
                ],
                capture: capture_default(),
                hostlists: general.into_iter().collect(),
                ipsets: Vec::new(),
                exclusions: exclude.into_iter().collect(),
                builtin: true,
            },
        ],
    }
}

fn capture_default() -> CaptureSpec {
    CaptureSpec {
        tcp: vec![
            PortRange::new(80, 80),
            PortRange::new(443, 443),
            PortRange::new(2053, 2053),
            PortRange::new(2083, 2083),
            PortRange::new(2087, 2087),
            PortRange::new(2096, 2096),
            PortRange::new(8443, 8443),
        ],
        udp: vec![
            PortRange::new(443, 443),
            PortRange::new(19294, 19344),
            PortRange::new(50000, 50100),
        ],
    }
}

fn tpws_profile(
    id: &str,
    name: &str,
    description: &str,
    args: Vec<&str>,
    hostlists: Vec<String>,
    exclusions: Vec<String>,
) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        source: ProfileSource::Builtin,
        engine: EngineKind::Tpws,
        mode: BypassMode::Full,
        args: args.into_iter().map(str::to_string).collect(),
        capture: CaptureSpec {
            tcp: vec![PortRange::new(80, 80), PortRange::new(443, 443)],
            udp: Vec::new(),
        },
        hostlists,
        ipsets: Vec::new(),
        exclusions,
        builtin: true,
    }
}

/// The profile shown as the default action. Kept in one place so the tray,
/// dashboard and "Enable bypass" button agree on what "start" means.
pub fn recommended_profile(profiles: &[Profile]) -> Option<&Profile> {
    for id in [
        "builtin-macos-balanced",
        "builtin-winws2-flowseal",
        "builtin-nfqws2-flowseal",
    ] {
        if let Some(profile) = profiles.iter().find(|profile| profile.id == id) {
            return Some(profile);
        }
    }
    profiles
        .iter()
        .find(|profile| profile.builtin)
        .or_else(|| profiles.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_port_ranges() {
        let ranges = parse_port_ranges("80,443,19294-19344");
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[2], PortRange::new(19294, 19344));
        assert!(ranges[2].contains(19300));
        assert!(!ranges[2].contains(19345));
    }

    #[test]
    fn rejects_inverted_ranges() {
        assert!(parse_port_ranges("500-400").is_empty());
    }

    #[test]
    fn builtin_macos_profiles_are_valid() {
        let profiles = builtin_profiles(EngineKind::Tpws, Path::new("/nonexistent"));
        assert!(!profiles.is_empty());
        for profile in profiles {
            profile.validate().unwrap();
            assert_eq!(profile.engine, EngineKind::Tpws);
        }
    }

    #[test]
    fn resolves_relative_resource_paths() {
        let base = Path::new("/opt/z2/resources");
        let absolute = if cfg!(windows) {
            Path::new(r"C:\absolute\b.txt")
        } else {
            Path::new("/absolute/b.txt")
        };
        let resolved = resolve_resource_paths(
            &["lists/a.txt".into(), absolute.display().to_string()],
            base,
        );
        assert_eq!(resolved[0], base.join("lists/a.txt").display().to_string());
        assert_eq!(resolved[1], absolute.display().to_string());
    }

    #[test]
    fn resolves_only_path_bearing_arguments() {
        let base = Path::new("/opt/z2/resources");
        let absolute = if cfg!(windows) {
            r"C:\absolute\list.txt"
        } else {
            "/absolute/list.txt"
        };
        let args = vec![
            "--lua-init=@lua/a.lua".to_string(),
            "--debug=1".to_string(),
            format!("--hostlist={absolute}"),
            "--split-pos=1,midsld".to_string(),
        ];
        let resolved = resolve_profile_args(&args, base);
        assert_eq!(
            resolved[0],
            format!("--lua-init=@{}", base.join("lua/a.lua").display())
        );
        assert_eq!(resolved[1], "--debug=1");
        assert_eq!(resolved[2], format!("--hostlist={absolute}"));
        assert_eq!(resolved[3], "--split-pos=1,midsld");
    }

    #[test]
    fn engine_kind_matches_platform() {
        let kind = EngineKind::current();
        #[cfg(target_os = "macos")]
        assert_eq!(kind, EngineKind::Tpws);
        #[cfg(target_os = "linux")]
        assert_eq!(kind, EngineKind::Nfqws2);
        #[cfg(windows)]
        assert_eq!(kind, EngineKind::Winws2);
    }
}
