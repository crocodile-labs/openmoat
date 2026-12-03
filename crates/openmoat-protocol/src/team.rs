//! Team bundles (ADR-119) as a machine fetches them from Cloud (ADR-152
//! decision 8): `openmoat team update --from <url>`.
//!
//! A bundle is a folder: a manifest, its OpenSSH signature, and the rule files
//! the manifest names with their SHA-256. The team signs it on its own side
//! with its own key, which Cloud never holds; Cloud stores and serves the
//! files. A [`TeamBundleDescriptor`] lists them, so the machine can fetch
//! each one; the machine then verifies the signature and the digests and
//! takes the bundle through `team update`'s never-widen and accept path. The
//! descriptor itself is not trusted: a file whose digest the signed manifest
//! does not state is refused.

use serde::{Deserialize, Serialize};

use crate::ids::{PackName, Sha256Hex};
use crate::shaped::{chars, shaped};
use crate::version::Version;

/// The manifest's `format`; a new manifest shape gets a new value.
pub const FORMAT: &str = "openmoat-team-bundle-v1";
/// The manifest's file name in the bundle's folder.
pub const MANIFEST: &str = "openmoat-team.yaml";
/// Its signature's file name.
pub const SIGNATURE: &str = "openmoat-team.yaml.sig";

shaped!(
    /// A file's path inside a bundle: relative, `/`-separated, plain names,
    /// no `..`, ending in `.yaml` or `.sig`.
    BundlePath,
    "a path in a bundle: `/`-separated names of lowercase letters, digits, `-` and `_`, ending in `.yaml` or `.sig`",
    "^([a-z0-9_-]{1,64}/)*[a-z0-9_-]{1,64}(\\.[a-z0-9_-]{1,64})*\\.(yaml|sig)$",
    |s| {
        let name = |n: &str| {
            chars(n, 1, 64, |c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_')
            })
        };
        let mut segments: Vec<&str> = s.split('/').collect();
        let file = segments.pop().unwrap_or_default();
        let parts: Vec<&str> = file.split('.').collect();
        segments.iter().all(|d| name(d))
            && parts.len() >= 2
            && parts.iter().all(|p| name(p))
            && parts.last().is_some_and(|ext| matches!(*ext, "yaml" | "sig"))
    }
);

/// One file of a bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BundleFile {
    /// Its path, relative to the descriptor's URL.
    pub path: BundlePath,
    /// SHA-256 of its bytes.
    pub sha256: Sha256Hex,
}

/// What Cloud serves for a team's current bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TeamBundleDescriptor {
    /// The protocol version.
    pub v: Version,
    /// The team's name, as the manifest states it.
    pub team: PackName,
    /// The manifest's serial: an update to a lower one is refused.
    pub serial: u64,
    /// The manifest ([`MANIFEST`]).
    pub manifest: BundleFile,
    /// Its signature ([`SIGNATURE`]).
    pub signature: BundleFile,
    /// The rule files the manifest names.
    pub files: Vec<BundleFile>,
}

#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    vec![("BundlePath", BundlePath::PATTERN, |s| {
        BundlePath::checked(s.to_owned()).is_ok()
    })]
}
