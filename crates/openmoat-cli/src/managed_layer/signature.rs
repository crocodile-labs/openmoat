//! The signature of an installed layer, asked of the system's `ssh-keygen`.
//! The guard never asks: the file's ownership is what it trusts.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use super::{Layer, admin, trust};
use crate::home::write_private;
use crate::signing::{self, Signed};
use crate::team::bundle;

/// Its fixed path: these commands read no person's environment snapshot, and
/// `PATH` may be anyone's.
const SSH_KEYGEN: &str = "/usr/bin/ssh-keygen";

/// The system's `ssh-keygen`, once only the administrator can have changed it.
pub fn ssh_keygen() -> Result<PathBuf> {
    let program = PathBuf::from(SSH_KEYGEN);
    trust::only_administrators(&program)
        .with_context(|| format!("signed policy needs the system's own {SSH_KEYGEN}"))?;
    Ok(program)
}

/// `use_it` with a private folder for the files `ssh-keygen` reads. The
/// administrator's is in the layer's own folder, never in a shared one.
fn staged<T>(use_it: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    let file = super::path();
    match file.as_deref().and_then(Path::parent) {
        Some(folder) if admin::is_administrator() => {
            trust::only_administrators(folder)?;
            bundle::staging_in(folder, use_it)
        }
        _ => bundle::in_staging(use_it),
    }
}

/// Whether the key of `signer`, an allowed-signers line, signed `layer`'s
/// manifest.
pub fn verifies(layer: &Layer, signer: &str) -> Result<bool> {
    let line = signing::team_signer_line(signer)?;
    let program = ssh_keygen()?;
    staged(|dir| {
        let (signers, sig) = (dir.join("signers"), dir.join("sig"));
        write_private(&signers, format!("{line}\n").as_bytes())?;
        write_private(&sig, layer.record.signature.as_bytes())?;
        let manifest = layer.record.manifest.as_bytes();
        signing::verify(&program, &signers, manifest, &sig, Signed::TeamBundle)
            .map(|principal| principal.is_some())
    })
}

/// The fingerprint of the key `layer` was installed with.
pub fn fingerprint(layer: &Layer) -> Result<String> {
    let line = signing::team_signer_line(&layer.record.signer)?;
    let program = ssh_keygen()?;
    staged(|dir| {
        let key = dir.join("key.pub");
        // `<name> <options> <type> <base64>`: a `.pub` file is the last two.
        let public = line.splitn(3, ' ').last().unwrap_or_default();
        write_private(&key, format!("{public}\n").as_bytes())?;
        signing::fingerprint(&program, &key)
    })
}
