//! Shared core for zapret2-desktop.
//!
//! This crate deliberately has no Tauri or GUI dependencies. It is used by the
//! privileged daemon, the desktop app and the CLI, so the strategy model,
//! update checker and archive importer stay in one place.

pub mod archive;
pub mod config;
pub mod error;
pub mod flowseal;
pub mod ipc;
pub mod paths;
pub mod probe;
pub mod profile;
pub mod strategy_store;
pub mod updates;

pub use config::AppConfig;
pub use error::{Error, Result};
pub use paths::Paths;
pub use profile::{BypassMode, CaptureSpec, EngineKind, PortRange, Profile, ProfileSource};

/// Human-readable version of the core protocol. Bumped whenever the daemon
/// wire format changes in a way an older client cannot understand.
pub const PROTOCOL_VERSION: u32 = 1;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
