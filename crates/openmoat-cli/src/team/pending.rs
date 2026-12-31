//! The verified newer bundle that `openmoat team update --from <url>
//! --fetch-only` found (ADR-155 decision 2), under `~/.moat/team/pending/` until
//! a person runs `openmoat team update`. No rule is read from it, the lock does
//! not pin it, and installing it verifies it again from the start.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use super::Joined;
use super::bundle::{self, Bundle, MANIFEST, Manifest, Refused, SIGNATURE};
use crate::home::{Home, create_private_dir, write_private};
use crate::integrity::sha256_hex;

/// The file with the address the bundle came from; no file of a bundle has
/// this name, they end in `.yaml` or `.sig`.
const SOURCE: &str = "source";

/// A bundle that waits for a person.
pub struct Pending {
    pub manifest: Manifest,
    pub manifest_sha256: String,
    /// The address it was fetched from.
    pub url: String,
}

/// The folder it is kept in, laid out as the team publishes it.
pub fn dir(home: &Home) -> PathBuf {
    home.team_dir().join("pending")
}

/// The bundle that waits, when it is newer than the installed one of `joined`
/// and the same team's.
pub fn waiting(home: &Home, joined: &Joined) -> Option<Pending> {
    let text = fs::read_to_string(dir(home).join(MANIFEST)).ok()?;
    let url = fs::read_to_string(dir(home).join(SOURCE)).ok()?;
    let manifest = Manifest::parse(&text).ok()?;
    (manifest.name == joined.name && manifest.serial > joined.serial).then(|| Pending {
        manifest_sha256: sha256_hex(text.as_bytes()),
        manifest,
        url,
    })
}

/// The bundle that waits, verified as any other against `signers`. One that is
/// refused is removed, so that the next fetch gets it anew.
pub fn verify(home: &Home, signers: &Path) -> Result<Bundle> {
    bundle::verify(home, signers, &dir(home)).inspect_err(|e| {
        if e.is::<Refused>() {
            let _ = remove(home);
        }
    })
}

/// Keep `bundle`, fetched from `url`, in place of any other. The manifest is
/// written last: without it nothing waits, so a write cut short leaves none.
pub fn keep(home: &Home, bundle: &Bundle, url: &str) -> Result<()> {
    remove(home)?;
    let dir = dir(home);
    create_private_dir(&dir)?;
    for (file, (_, path, _)) in bundle.files.iter().zip(bundle.manifest.files()) {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            create_private_dir(parent)?;
        }
        write_private(&path, file.text.as_bytes())?;
    }
    write_private(&dir.join(SIGNATURE), &bundle.signature)?;
    write_private(&dir.join(SOURCE), url.as_bytes())?;
    write_private(&dir.join(MANIFEST), &bundle.manifest_bytes)
}

/// Remove the bundle that waits, if there is one.
pub fn remove(home: &Home) -> Result<()> {
    let dir = dir(home);
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", dir.display()))
        }
        _ => Ok(()),
    }
}
