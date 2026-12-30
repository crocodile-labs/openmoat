//! The policy layer the computer's administrator installs (ADR-177): one file
//! in a folder only the administrator can write, holding a team's signed
//! bundle (ADR-119) for every account of the machine.
//!
//! It only narrows, as a joined team's layer does, and is merged just before
//! it ([`merge`]). The lock does not pin it: that the file and every folder
//! above it are the administrator's is what vouches for it ([`trust`]). The
//! guard reads it once, with the lock, and decides by those bytes; one that
//! is there and cannot be used denies every call.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use openmoat_core::{Policy, RequiredBy};
use openmoat_hosts::{Platform, SystemFile};

use crate::home::Home;
use crate::team;

pub mod admin;
pub mod hooks;
mod record;
pub mod signature;
mod trust;
mod widening;

pub use record::Layer;
pub use trust::only_administrators;

/// Prefix of every rule id the layer contributes, before the team's name and
/// the rule file's: `managed:<team>:<file>:<id>`.
pub const RULE_PREFIX: &str = "managed:";

/// The file per platform; none on Windows yet. Not `org.key`'s folder
/// (ADR-156), which may belong to the person's account.
const FILES: &[SystemFile] = &[
    SystemFile::at(
        "/Library/Application Support/OpenMoat Managed/policy.json",
        &[Platform::MacOs],
    ),
    SystemFile::at(
        "/etc/openmoat-managed/policy.json",
        &[Platform::Linux, Platform::Wsl],
    ),
];

/// What a look at the layer's place found: the layer, or none there.
pub type Found = Arc<Option<Layer>>;

/// Where the layer is on this machine; `None` on a platform that has none.
/// Compiled in: only debug builds move it, under `MOAT_TEST_SYSTEM_ROOT`.
#[must_use]
pub fn path() -> Option<PathBuf> {
    crate::managed::on_this_platform(FILES, crate::os_version::platform())
}

/// `path`, or the first folder above it that is there.
pub fn nearest(path: &Path) -> &Path {
    path.ancestors()
        .find(|step| step.symlink_metadata().is_ok())
        .unwrap_or(path)
}

/// The layer on this machine, read now. A file that anyone but the
/// administrator could have written, that cannot be read or that does not
/// parse is an error, never "none"; and so is none where the administrator
/// installed the hook of every account ([`hook_expects_one`]).
pub fn read() -> Result<Found> {
    let Some(path) = path() else {
        return Ok(Found::default());
    };
    trust::read(&path)
        .and_then(|bytes| {
            if bytes.is_none() && hook_expects_one()? {
                bail!(
                    "there is no {}, but this computer's administrator installed OpenMoat's hook \
                     for every account, which decides only with it",
                    path.display()
                );
            }
            bytes
                .map(|bytes| Layer::parse(&bytes))
                .transpose()
                .with_context(|| format!("reading {}", path.display()))
        })
        .map(Arc::new)
        .context(
            "the policy this computer's administrator installed cannot be used, so every agent \
             call is denied (`openmoat managed status` shows its state)",
        )
}

/// Whether the administrator's hook is on this machine, which is never
/// installed without a layer (ADR-178 §5): this guard was started by it, or
/// its file is in place, so that a person's own hook and `openmoat run` agree
/// with it.
fn hook_expects_one() -> Result<bool> {
    if crate::home::is_account() {
        return Ok(true);
    }
    for (host, path) in crate::managed::every_account_files() {
        if crate::managed::runs_for_every_account(host, &path)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What is wrong, of an error of [`read`]: without the words every command
/// that meets it says first.
pub fn cause(error: &anyhow::Error) -> String {
    let causes: Vec<String> = error.chain().skip(1).map(ToString::to_string).collect();
    causes.join(": ")
}

/// The line `status` and `doctor` show for the layer: what is in force, or
/// why every agent call is denied; `None` without one.
pub fn line() -> Option<Result<String, String>> {
    match read() {
        Ok(found) => found.as_ref().as_ref().map(|layer| {
            let (deny, review) = layer.rule_count();
            Ok(format!(
                "`{}` serial {} · {deny} deny · {review} review rules, installed by this \
                 computer's administrator",
                layer.manifest.name, layer.manifest.serial
            ))
        }),
        Err(error) => Some(Err(format!(
            "{}; every agent call is denied until this computer's administrator repairs it",
            cause(&error)
        ))),
    }
}

/// What a command that takes the person's own setup away says of the layer it
/// leaves in place; `None` without one.
pub fn stays() -> Option<&'static str> {
    line().map(
        |_| "the policy this computer's administrator installed stays; only they can remove it",
    )
}

/// The layer `home` decides by: as the lock check read it, else read now.
fn of(home: &Home) -> Result<Found> {
    home.kept()
        .managed_layer()
        .map_or_else(read, |found| Ok(Arc::clone(found)))
}

/// `policy` with the layer merged in, and its folder held from every write:
/// a person's `policy.yaml` is a copy made at `init`, which may be older than
/// the shipped rule that does the same.
pub fn merge(home: &Home, policy: &mut Policy) -> Result<()> {
    let found = of(home)?;
    let Some(layer) = found.as_ref() else {
        return Ok(());
    };
    team::apply(policy, RULE_PREFIX, &layer.manifest, &layer.files)?;
    if let Some(folder) = path().as_deref().and_then(Path::parent) {
        let folder = crate::context::path_string(folder);
        let below = format!("{folder}/**");
        crate::install::self_paths::protect(policy, &[folder, below]);
    }
    Ok(())
}

/// The policy in force but for the layer: what the sandbox settings in the
/// agents' own files are made from. Each person's lock pins those files, and
/// an update of the layer re-pins nothing: made with it, they would be out of
/// date after every update, and a required level would deny every call.
/// `openmoat run` builds its sandbox from the whole policy.
pub fn personal_policy(home: &Home) -> Result<Policy> {
    home.keeping(home.kept().with_managed_layer(Found::default()))
        .load_policy()
}

/// The layer as the source of `sandbox.strict`, when it asks for it.
pub fn strict_by(home: &Home) -> Option<RequiredBy> {
    let found = of(home).ok()?;
    let layer = found.as_ref().as_ref()?;
    (layer.manifest.settings.sandbox_strict == Some(true))
        .then(|| team::asks(RULE_PREFIX, &layer.manifest.name))
}

#[cfg(test)]
mod tests;
