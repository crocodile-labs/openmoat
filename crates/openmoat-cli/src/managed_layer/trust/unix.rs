//! Unix: every folder from `/` to the file is a real folder and the file a
//! regular one, each root's with no write bit for group or others; on macOS
//! no access list lets this account change one either.

use std::fs::{self, File, Metadata};
use std::io::{self, Read as _};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};
use rustix::fs::{Mode, OFlags};

#[cfg(target_os = "macos")]
use super::macos::granted;

/// Group and other write bits.
const WRITABLE: u32 = 0o022;
const ROOT: u32 = 0;

/// On Linux an access list that grants a write shows in the group bits.
#[cfg(not(target_os = "macos"))]
fn granted(_path: &Path) -> Result<Option<&'static str>> {
    Ok(None)
}

/// The bytes of the layer's file at `path`, or `None` when there is no such
/// file. Every other answer is an error: one that cannot be read, or that
/// someone other than the administrator could have written, is never "none".
pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    // Tests own their files and keep them under a folder of their own.
    #[cfg(debug_assertions)]
    if let Some(root) = crate::managed::test_root() {
        let mine = rustix::process::geteuid().as_raw();
        return read_below(&root, path, mine, |_| Ok(None));
    }
    read_below(Path::new("/"), path, ROOT, granted)
}

/// [`read`], judging each folder from `top` down, for files that must be
/// `owner`'s; `granted` names what an access list lets this account do.
fn read_below(
    top: &Path,
    path: &Path,
    owner: u32,
    granted: impl Fn(&Path) -> Result<Option<&'static str>>,
) -> Result<Option<Vec<u8>>> {
    // Asked first: without a layer, nothing above its place is judged.
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    }
    let mut folders: Vec<&Path> = path
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(top))
        .collect();
    folders.reverse();
    for folder in folders {
        let meta = fs::symlink_metadata(folder)
            .with_context(|| format!("reading {}", folder.display()))?;
        ensure!(meta.is_dir(), "{} is not a real folder", folder.display());
        check(folder, &meta, owner, &granted)?;
    }
    // No link is followed, and a FIFO does not hold the call.
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let mut file = rustix::fs::open(path, flags, Mode::empty())
        .map(File::from)
        .with_context(|| format!("opening {} (a link is not followed)", path.display()))?;
    // Judged as opened, so the bytes checked are the bytes used.
    let meta = file
        .metadata()
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(meta.is_file(), "{} is not a regular file", path.display());
    check(path, &meta, owner, &granted)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(super::MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(
        bytes.len() as u64 <= super::MAX_BYTES,
        "{} is larger than {} bytes",
        path.display(),
        super::MAX_BYTES
    );
    Ok(Some(bytes))
}

fn check(
    path: &Path,
    meta: &Metadata,
    owner: u32,
    granted: impl Fn(&Path) -> Result<Option<&'static str>>,
) -> Result<()> {
    if meta.uid() != owner {
        bail!(
            "{} belongs to uid {}, not to the administrator",
            path.display(),
            meta.uid()
        );
    }
    let mode = meta.mode() & 0o777;
    if mode & WRITABLE != 0 {
        bail!(
            "{} has mode {mode:03o}: accounts other than the administrator may change it",
            path.display()
        );
    }
    if let Some(what) = granted(path)? {
        bail!(
            "{} has an access list that lets this account {what}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
