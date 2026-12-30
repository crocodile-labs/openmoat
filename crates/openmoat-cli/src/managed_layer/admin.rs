//! Installing and removing the layer (ADR-177 decisions 4, 5 and 10).
//!
//! This runs as root, often from a script nobody watches, so it takes nothing
//! from an account that is not the administrator's: no state directory, no
//! policy, no environment variable, no shared temporary folder, and no
//! program but the system's `ssh-keygen` (and, on macOS, `ls`, `chmod` and
//! `ps`) at their fixed paths. The bundle's folder may be anyone's: its bytes
//! count only once the signature and every digest matched.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use openmoat_core::{DEFAULT_POLICY, Policy};

use super::{Layer, RULE_PREFIX, hooks, record, signature, trust, widening};
use crate::home::write_private;
use crate::team::bundle::{self, Bundle};
use crate::{signing, team};

#[cfg(not(unix))]
pub(super) mod other;
#[cfg(unix)]
pub(super) mod unix;

#[cfg(not(unix))]
pub(super) use other as system;
#[cfg(unix)]
pub(super) use unix as system;

pub use system::{everyone_reads, is_administrator};

/// Where to put the program, for a person who must move it.
const PROGRAM_PLACE: &str = "/opt/openmoat/bin";

/// What `managed install` was asked for.
pub struct Request<'a> {
    pub bundle: &'a Path,
    /// An allowed-signers line: the key to trust, given each time.
    pub signer: &'a str,
    pub replace_signer: bool,
    /// The serial of the one bundle that may loosen the installed rules.
    pub allow_widening: Option<u64>,
    /// Whether to install OpenMoat's hook for every account too (ADR-178).
    pub hooks: bool,
}

/// What `managed install` did.
pub struct Installed {
    pub layer: Layer,
    pub change: Change,
    /// What the new bundle no longer holds, let through by its serial.
    pub loosened: Vec<String>,
    /// Each agent's hook; empty when the hooks were not asked for.
    pub hooks: Vec<hooks::Put>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The first layer on this machine.
    First,
    /// This bundle was in force already, and nothing was written.
    Unchanged,
    /// This bundle was installed, but its file was not as it was left.
    Repaired,
    /// The bundle of this serial was in force.
    Updated(u64),
    /// A file was there that is no bundle its signer signed, for this reason:
    /// there was nothing to compare with.
    ReplacedUnverified(String),
}

/// Refuse `command` unless the administrator runs it, with no agent among its
/// parents, from a program nobody else can change; the layer's file.
fn administrators(command: &str) -> Result<PathBuf> {
    let file = super::path().with_context(|| {
        format!("`{command}`: OpenMoat reads no administrator's policy on this system yet")
    })?;
    ensure!(
        is_administrator(),
        "`{command}` changes the policy of every account, so only this computer's administrator \
         runs it: as root, from an administrator's terminal or a device management tool"
    );
    crate::terminal::refuse_agent_parent(command)?;
    own_program()?;
    Ok(file)
}

/// Refuse when someone else could have changed the program that runs. It
/// catches a script that names the wrong one; a program that was changed
/// would not run this.
pub fn own_program() -> Result<()> {
    let program = std::env::current_exe().context("finding this program's own path")?;
    trust::only_administrators(&program).with_context(|| {
        format!(
            "this openmoat is not safe to run as administrator; put one where only the \
             administrator can write, for example in {PROGRAM_PLACE}"
        )
    })
}

/// Install the bundle `request` names, or refuse and leave what is there. The
/// layer comes before the hooks: they deny every call without it (ADR-178 §5).
pub fn install(request: &Request<'_>) -> Result<Installed> {
    let file = administrators("openmoat managed install")?;
    let folder = file.parent().context("the layer's file has no folder")?;
    let signer = signing::team_signer_line(request.signer)?;
    let keygen = signature::ssh_keygen()?;
    // Asked before anything is made right.
    let sound = super::read().is_ok_and(|found| found.is_some())
        && trust::only_administrators(&file).is_ok()
        && everyone_reads(&file).is_ok();
    system::prepare(folder)?;
    let _turn = system::take_turn(folder)?;
    remove_leftovers(folder)?;

    let bundle = bundle::staging_in(folder, |staging| {
        let signers = staging.join("signers");
        write_private(&signers, format!("{signer}\n").as_bytes())?;
        bundle::verify_with(&keygen, staging, &signers, request.bundle)
    })?;
    let (mut change, loosened) = compare(request, &signer, before(&file)?, &bundle)?;
    let bytes = record::Record::of(&bundle, &signer).to_bytes()?;
    let layer = usable(&bytes)?;
    if change == Change::Unchanged && !sound {
        change = Change::Repaired;
    }
    let wanted = if request.hooks {
        hooks::preflight()?
    } else {
        Vec::new()
    };
    if change != Change::Unchanged {
        write(&file, folder, &bytes)?;
    }
    Ok(Installed {
        layer,
        change,
        loosened,
        hooks: hooks::install(&wanted)?,
    })
}

/// How `bundle` stands to what was there `before`, and what it loosens; an error
/// when it may not replace it.
fn compare(
    request: &Request<'_>,
    signer: &str,
    before: Before,
    bundle: &Bundle,
) -> Result<(Change, Vec<String>)> {
    let installed = match before {
        Before::Layer(installed) => installed,
        Before::Nothing => return Ok((Change::First, Vec::new())),
        Before::Unverified(why) => return Ok((Change::ReplacedUnverified(why), Vec::new())),
    };
    let (old, new) = (&installed.manifest, &bundle.manifest);
    ensure!(
        old.name == new.name,
        "refusing the bundle: it is team `{}`'s, and `{}`'s is installed; `openmoat managed \
         remove` first",
        new.name,
        old.name
    );
    let same_signer = signing::same_signer(&installed.record.signer, signer);
    ensure!(
        same_signer || request.replace_signer,
        "refusing the bundle: the installed one was signed by another key, `{}`; if the team \
         changed its key, run this once with --replace-signer",
        installed.record.signer
    );
    if installed.digest() == bundle.digest() {
        let change = if same_signer {
            Change::Unchanged
        } else {
            Change::Repaired
        };
        return Ok((change, Vec::new()));
    }
    ensure!(
        new.serial > old.serial,
        "refusing the bundle: its serial {} is not above the installed {} (a team raises the \
         serial with every bundle it publishes, so an older bundle cannot be installed again)",
        new.serial,
        old.serial
    );
    let lost = widening::lost((old, &installed.files), (new, &bundle.files));
    if !lost.is_empty() && request.allow_widening != Some(new.serial) {
        bail!(
            "refusing the bundle: it loosens the installed policy (serial {}), which holds and \
             the new one does not:\n  {}\nIf that is intended, run this with --allow-widening {}",
            old.serial,
            lost.join("\n  "),
            new.serial
        );
    }
    Ok((Change::Updated(old.serial), lost))
}

/// What an update is compared with.
enum Before {
    Nothing,
    /// A file is there, but not a bundle its signer signed; why.
    Unverified(String),
    Layer(Box<Layer>),
}

/// What is in `file`, whoever may have written it. A file that could not be
/// read or asked about just now is an error, never [`Before::Unverified`]: a
/// full disk must not turn the comparison off.
fn before(file: &Path) -> Result<Before> {
    let unverified = |why: String| Ok(Before::Unverified(why));
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Before::Nothing),
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
        Ok(meta) if !meta.is_file() => return unverified("not a regular file".to_owned()),
        Ok(meta) if meta.len() > trust::MAX_BYTES => return unverified("too large".to_owned()),
        Ok(_) => {}
    }
    let bytes = trust::read_anyones(file)?;
    ensure!(
        !record::is_newer(&bytes),
        "{} was installed by a newer OpenMoat: update this program first",
        file.display()
    );
    let layer = match Layer::parse(&bytes) {
        Ok(layer) => layer,
        Err(error) => return unverified(format!("{error:#}")),
    };
    let signer = &layer.record.signer;
    if signing::team_signer_line(signer).is_err() || !signature::verifies(&layer, signer)? {
        return unverified("its signature does not verify".to_owned());
    }
    Ok(Before::Layer(Box::new(layer)))
}

/// The layer in `bytes`, once it merges into a policy as the guard merges it.
fn usable(bytes: &[u8]) -> Result<Layer> {
    let layer = Layer::parse(bytes)?;
    let mut policy = Policy::parse(DEFAULT_POLICY)?;
    team::apply(&mut policy, RULE_PREFIX, &layer.manifest, &layer.files)?;
    Ok(layer)
}

fn write(file: &Path, folder: &Path, bytes: &[u8]) -> Result<()> {
    if file.is_dir() && !file.is_symlink() {
        fs::remove_dir_all(file).with_context(|| format!("removing {}", file.display()))?;
    }
    put(file, folder, bytes)
}

/// Put `bytes` in `file` of `folder`, whole or not at all: beside it, read
/// back as the guard reads it, then renamed over it.
pub(super) fn put(file: &Path, folder: &Path, bytes: &[u8]) -> Result<()> {
    crate::managed::write_readable(file, bytes, |new| {
        trust::only_administrators(new)?;
        ensure!(
            trust::read(new)?.as_deref() == Some(bytes),
            "{} does not read back as it was written",
            new.display()
        );
        Ok(())
    })?;
    system::flush(folder)
}

/// What `managed remove` took away.
pub struct Removed {
    pub file: PathBuf,
    /// Whether a layer was there and was removed.
    pub was_there: bool,
    /// Each agent's file that held the hook of every account.
    pub hooks: Vec<PathBuf>,
}

/// Remove the hooks of every account, then the layer, which they need; with
/// `hooks_only` the layer stays. Its folder and lock file always stay: another
/// install may be waiting for its turn on that file.
pub fn remove(hooks_only: bool) -> Result<Removed> {
    let file = administrators("openmoat managed remove")?;
    let folder = file.parent().context("the layer's file has no folder")?;
    let there =
        !fs::symlink_metadata(folder).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    // Without its folder there is no layer, and no install at work.
    let _turn = if there {
        system::prepare(folder)?;
        Some(system::take_turn(folder)?)
    } else {
        None
    };
    let hooks = hooks::removable()?;
    hooks::remove(&hooks)?;
    let mut was_there = false;
    if there && !hooks_only {
        remove_leftovers(folder)?;
        was_there = remove_any(&file)?;
        system::flush(folder)?;
    }
    Ok(Removed {
        file,
        was_there,
        hooks,
    })
}

/// Remove what an install that was cut short left: its staging folder and
/// the new file it had not put in place.
fn remove_leftovers(folder: &Path) -> Result<()> {
    let reading = || format!("reading {}", folder.display());
    for entry in fs::read_dir(folder).with_context(reading)? {
        let entry = entry.with_context(reading)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(bundle::STAGING) || name.starts_with(".policy.json.tmp-") {
            remove_any(&entry.path())?;
        }
    }
    Ok(())
}

/// Remove `path`, whatever it is, a link itself and not what it names;
/// whether it was there.
fn remove_any(path: &Path) -> Result<bool> {
    let removed = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        _ => fs::remove_file(path),
    };
    removed
        .map(|()| true)
        .with_context(|| format!("removing {}", path.display()))
}
