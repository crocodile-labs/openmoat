//! The home directory of the account this process runs as, from the system's
//! account database (ADR-178 §3), for the hook an administrator installs for
//! every account: neither `HOME` nor `MOAT_HOME`, which a project or the agent
//! can set, chooses whose policy decides.
//!
//! Not `getpwuid`: it needs `unsafe`, and the static Linux build's own does not
//! see a directory service's accounts, which `getent` does. The programs run at
//! fixed paths with an empty environment. Nothing here waits for a set time:
//! the guard's deadline, which runs already, denies the call.

use std::path::PathBuf;

use anyhow::{Context as _, Result};

#[cfg(unix)]
mod database;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use unsupported as system;

/// Debug builds take the account's home from this variable, so end-to-end
/// tests stay out of the real one. Release builds do not contain the check.
#[cfg(debug_assertions)]
const TEST_HOME: &str = "MOAT_TEST_ACCOUNT_HOME";

/// The home directory of the account this process belongs to (its real uid).
pub(super) fn home() -> Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(home) = std::env::var_os(TEST_HOME) {
        return Ok(PathBuf::from(home));
    }
    system::home().context("looking up this account's home directory")
}
