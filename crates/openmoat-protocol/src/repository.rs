//! Repository hashes (ADR-153 decision 6): which repository a call ran in,
//! as an HMAC under the **repository key**, never under the organisation key
//! itself, so CI can make the same hash without holding the organisation key.
//!
//! ```text
//! repository key  = HKDF-SHA-256(input key = organisation key,
//!                                salt = the organisation's repository salt,
//!                                info = "openmoat/ci/repository/v1")
//! repository hash = HMAC-SHA-256(repository key,
//!                                "openmoat-cloud-repository-v1\n" || identity)
//! identity        = the `origin` remote's host and path, lower-cased, without
//!                   scheme, user, password, port or `.git` (`github.com/acme/api`)
//! ```
//!
//! The working directory's path is never hashed: a path names the person.

use ring::hmac;

use crate::ProtocolError;
use crate::keyed::{OrgKey, tag};
use crate::shaped::{chars, lower_hex, shaped, unhex};

/// HKDF's `info`: binds the derived key to repository hashes, version 1.
pub const REPOSITORY_INFO: &[u8] = b"openmoat/ci/repository/v1";
/// Put in front of every repository identity hashed.
const REPOSITORY_DOMAIN: &[u8] = b"openmoat-cloud-repository-v1\n";

/// HKDF-SHA-256 (RFC 5869) with one block of output: what every key here
/// needs.
pub(crate) fn hkdf_sha256(input_key: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, salt), input_key);
    let mut context = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, prk.as_ref()));
    context.update(info);
    context.update(&[1]);
    let mut out = [0u8; 32];
    out.copy_from_slice(context.sign().as_ref());
    out
}

shaped!(
    /// The organisation's repository salt: 32 random bytes, hex, made with
    /// its key. Not secret; a setting of the Cloud sink on a machine.
    RepositorySalt,
    "a repository salt: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl RepositorySalt {
    /// The salt `hex`, lower-cased.
    pub fn new(hex: &str) -> Result<Self, ProtocolError> {
        Self::checked(hex.to_ascii_lowercase())
    }
}

/// The key repository hashes are made under: derived on a machine from the
/// organisation key and the salt, or handed to CI as is. It makes
/// repository hashes and nothing else; `Debug` shows none of it.
pub struct RepositoryKey(hmac::Key);

impl RepositoryKey {
    /// The repository key a machine derives from `org` and `salt`. A salt that
    /// does not decode is an error, never a stand-in value: a fixed fallback
    /// salt would give every such organisation the same derivation.
    pub fn derive(org: &OrgKey, salt: &RepositorySalt) -> Result<Self, ProtocolError> {
        let salt = unhex::<32>(salt.as_str()).ok_or(ProtocolError::Invalid {
            what: "RepositorySalt",
            why: "64 hex digits",
        })?;
        Ok(Self::from_bytes(&hkdf_sha256(
            org.input_key(),
            &salt,
            REPOSITORY_INFO,
        )))
    }

    /// A derived key's bytes, as CI holds them.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        Self(hmac::Key::new(hmac::HMAC_SHA256, bytes))
    }

    /// A derived key written as 64 hex digits, as a CI secret store holds
    /// it (`openmoat policy check-diff --deliver`, ADR-153 decision 9).
    pub fn from_hex(text: &str) -> Result<Self, ProtocolError> {
        let bytes = unhex::<32>(text.trim()).ok_or(ProtocolError::Invalid {
            what: "RepositoryKey",
            why: "64 hex digits",
        })?;
        Ok(Self::from_bytes(&bytes))
    }
}

impl std::fmt::Debug for RepositoryKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RepositoryKey(..)")
    }
}

shaped!(
    /// The keyed hash of a repository's identity under the repository key.
    RepositoryHash,
    "HMAC-SHA-256 of the repository's remote host and path under the repository key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl RepositoryHash {
    /// The hash of the repository whose `origin` remote is `remote`;
    /// refused for a remote with no host (a local path, `file://`).
    pub fn of_remote(key: &RepositoryKey, remote: &str) -> Result<Self, ProtocolError> {
        let identity = identity(remote).ok_or(ProtocolError::Invalid {
            what: "repository remote",
            why: "a remote with a host and a path",
        })?;
        Self::checked(tag(&key.0, REPOSITORY_DOMAIN, identity.as_bytes()))
    }
}

/// `remote`'s host and path, lower-cased, without scheme, user, password,
/// port, surrounding `/` or `.git`: `https://u:p@GitHub.com:443/Acme/API.git`
/// and `git@github.com:acme/api` are both `github.com/acme/api`. `None` for
/// a remote without a host: a path names the person.
#[must_use]
pub fn identity(remote: &str) -> Option<String> {
    let remote = remote.trim();
    if remote.is_empty()
        || remote
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let (authority, path) = if let Some((scheme, rest)) = remote.split_once("://") {
        if scheme.eq_ignore_ascii_case("file") {
            return None;
        }
        rest.split_once('/')?
    } else {
        // `user@host:path`, as scp and git write an SSH remote.
        let (authority, path) = remote.split_once(':')?;
        // A `/` before the `:` is a local path; one letter is a Windows
        // drive (`C:repo`), which git reads as a path too.
        if authority.contains('/') || authority.len() == 1 {
            return None;
        }
        (authority, path)
    };
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match host_port.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => host_port,
    };
    let path = path.trim_matches('/');
    let path = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .trim_end_matches('/');
    if host.is_empty() || path.is_empty() || path.split('/').any(|p| p.is_empty() || p == "..") {
        return None;
    }
    Some(format!("{host}/{path}").to_ascii_lowercase())
}

#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    vec![
        ("RepositorySalt", RepositorySalt::PATTERN, |s| {
            RepositorySalt::checked(s.to_owned()).is_ok()
        }),
        ("RepositoryHash", RepositoryHash::PATTERN, |s| {
            RepositoryHash::checked(s.to_owned()).is_ok()
        }),
    ]
}
