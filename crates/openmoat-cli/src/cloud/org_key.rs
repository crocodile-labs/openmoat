//! Where a machine's organisation key comes from (ADR-156):
//!
//! 1. `openmoat cloud enrol --org-key <file>`, the person's override;
//! 2. the system file an administrator's device management installed
//!    ([`system_path`]): what a `customer_held` organisation (Business,
//!    Enterprise) uses, and what wins over Cloud's key when present;
//! 3. the key Cloud sends in the enrolment answer, for a `cloud_held`
//!    organisation (Personal, Teams).
//!
//! A `customer_held` answer with neither file is refused with the fix. A key
//! is 64 hex digits; the system file must be owner-only in a folder no one
//! else may write (`key_file`), as OpenMoat's own keys are.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use openmoat_hosts::Platform;
use openmoat_protocol::OrgKey;
use openmoat_protocol::enrol::{Enrolled, KeyMode};
use zeroize::Zeroizing;

/// The system file per platform, as `docs/DELIVERY.md` documents it.
const SYSTEM_FILES: [(Platform, &str); 4] = [
    (
        Platform::MacOs,
        "/Library/Application Support/OpenMoat/org.key",
    ),
    (Platform::Linux, "/etc/openmoat/org.key"),
    (Platform::Wsl, "/etc/openmoat/org.key"),
    (Platform::Windows, "C:/ProgramData/OpenMoat/org.key"),
];

/// The fix a person is told when a `customer_held` organisation's key is
/// not on the machine.
pub const MISSING: &str =
    "Ask your admin to install the organisation key, or run with --org-key <file>";

/// Where the key was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// `--org-key <file>`.
    Override,
    /// The administrator's system file.
    System(PathBuf),
    /// The enrolment answer of a `cloud_held` organisation.
    Cloud,
}

/// The organisation key, 64 lowercase hex digits, and where it came from.
#[derive(Debug)]
pub struct Found {
    pub hex: Zeroizing<String>,
    pub source: Source,
}

/// The system file on this platform. Debug builds read it under
/// `MOAT_TEST_SYSTEM_ROOT` when that is set, as for managed hook files, so
/// tests never touch the real one.
#[must_use]
pub fn system_path() -> Option<PathBuf> {
    let platform = crate::os_version::platform();
    let path = SYSTEM_FILES
        .iter()
        .find(|(p, _)| *p == platform)
        .map(|(_, path)| *path)?;
    #[cfg(debug_assertions)]
    if let Some(root) = std::env::var_os("MOAT_TEST_SYSTEM_ROOT").filter(|v| !v.is_empty()) {
        let rel = path.split_once(":/").map_or(path, |(_, rest)| rest);
        return Some(PathBuf::from(root).join(rel.trim_start_matches('/')));
    }
    Some(PathBuf::from(path))
}

/// `text` as a key: trimmed, lower-cased, refused unless 64 hex digits.
pub fn checked(text: &str) -> Result<Zeroizing<String>> {
    let hex = Zeroizing::new(text.trim().to_ascii_lowercase());
    OrgKey::from_hex(&hex)
        .map_err(anyhow::Error::msg)
        .context("the organisation key")?;
    Ok(hex)
}

/// The key in the person's `--org-key` file.
pub fn from_override(path: &Path) -> Result<Zeroizing<String>> {
    let text = Zeroizing::new(
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?,
    );
    checked(&text).with_context(|| format!("reading {}", path.display()))
}

/// The key for `enrolled`: the override, else the system file at `system`
/// when it exists, else Cloud's for `cloud_held`; refused for
/// `customer_held` without either file, and for a `cloud_held` answer that
/// carries no key.
pub fn resolve(
    enrolled: &Enrolled,
    over: Option<&Zeroizing<String>>,
    system: Option<&Path>,
) -> Result<Found> {
    if let Some(hex) = over {
        return Ok(Found {
            hex: hex.clone(),
            source: Source::Override,
        });
    }
    if let Some(path) = system.filter(|p| p.exists()) {
        let text = crate::key_file::read(path)?;
        return Ok(Found {
            hex: checked(&text).with_context(|| format!("reading {}", path.display()))?,
            source: Source::System(path.to_path_buf()),
        });
    }
    match (enrolled.key_mode(), &enrolled.org_key) {
        (KeyMode::CloudHeld, Some(key)) => Ok(Found {
            hex: checked(key.as_str())?,
            source: Source::Cloud,
        }),
        (KeyMode::CloudHeld, None) => bail!(
            "OpenMoat Cloud says it holds the organisation key but sent none; nothing was \
             changed. {MISSING}"
        ),
        (KeyMode::CustomerHeld, _) => bail!(
            "{} keeps its own organisation key and it is not on this machine{}. {MISSING}",
            enrolled.org,
            system.map_or(String::new(), |p| format!(" ({})", p.display()))
        ),
    }
}

/// The privacy screen's line about the key (ADR-156 decision 4).
#[must_use]
pub fn line(mode: KeyMode, source: &Source) -> &'static str {
    match (mode, source) {
        (KeyMode::CloudHeld, Source::Cloud) => {
            "Command hashes use your organisation's key (held by OpenMoat Cloud, encrypted, never \
             used)"
        }
        (KeyMode::CloudHeld, _) => {
            "Command hashes use the key installed on this machine, not the one OpenMoat Cloud \
             holds"
        }
        (KeyMode::CustomerHeld, _) => {
            "Command hashes use your organisation's key (held by your company; Cloud never has \
             it)"
        }
    }
}
