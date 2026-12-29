//! The layer's folder on Unix: root's, `0755` whatever the umask, with no
//! access list.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use anyhow::{Context as _, Result, ensure};

use super::super::trust;
use crate::home::private_lock_options;
use crate::regular_file;

const FOLDER_MODE: u32 = 0o755;
const FILE_READ: u32 = 0o444;
/// Only root opens it: who can open a lock file can hold every update up.
const LOCK: &str = ".lock";
const LOCK_MODE: u32 = 0o600;

/// Whether this process is the administrator's.
pub fn is_administrator() -> bool {
    // Under the tests' own folder the test's account stands in for root.
    #[cfg(debug_assertions)]
    if crate::managed::test_root().is_some() {
        return true;
    }
    rustix::process::geteuid().is_root()
}

/// Make `folder`, or make it the administrator's again. The folder above it
/// must be theirs alone: whoever can write that one can swap this one.
pub fn prepare(folder: &Path) -> Result<()> {
    let above = folder
        .parent()
        .context("the layer's folder has no folder above it")?;
    trust::only_administrators(above).with_context(|| {
        format!(
            "refusing to put a policy in {}: another account could replace it",
            folder.display()
        )
    })?;
    let making = || format!("making {}", folder.display());
    let is_folder = match fs::symlink_metadata(folder) {
        Ok(meta) if meta.is_dir() => true,
        // A link or file in its place, which only an administrator made.
        Ok(_) => {
            fs::remove_file(folder).with_context(making)?;
            false
        }
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => return Err(e).with_context(making),
    };
    if !is_folder {
        fs::create_dir(folder).with_context(making)?;
    }
    let owner = rustix::process::geteuid().as_raw();
    std::os::unix::fs::chown(folder, Some(owner), None).with_context(making)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(FOLDER_MODE)).with_context(making)?;
    #[cfg(target_os = "macos")]
    trust::macos::remove_list(folder)?;
    trust::only_administrators(folder)
}

/// Refuse unless every account can read `file`: one whose guard cannot is
/// denied every call, which root, who reads anything, does not see.
pub fn everyone_reads(file: &Path) -> Result<()> {
    for (path, wanted) in [(file.parent(), 0o555), (Some(file), FILE_READ)] {
        let Some(path) = path else { continue };
        let meta =
            fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
        let mode = meta.mode() & 0o777;
        ensure!(
            mode & wanted == wanted,
            "{} has mode {mode:03o}: not every account can read it, and one that cannot is denied \
             every call",
            path.display()
        );
    }
    Ok(())
}

/// Wait until no other install or removal is at work in `folder`; the turn
/// ends when the file is dropped, or its process ends.
pub fn take_turn(folder: &Path) -> Result<File> {
    let path = folder.join(LOCK);
    let file = regular_file::as_it_stands(&mut private_lock_options())
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    let meta = file
        .metadata()
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(
        meta.is_file()
            && meta.uid() == rustix::process::geteuid().as_raw()
            && meta.mode() & 0o777 == LOCK_MODE,
        "{} is not a file that only the administrator can open: remove it and run this again",
        path.display()
    );
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

/// Have the names in `folder` survive a power loss.
pub fn flush(folder: &Path) -> Result<()> {
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .with_context(|| format!("flushing {}", folder.display()))
}
