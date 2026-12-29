//! Unix: every folder from `/` to the file is a real folder and the file a
//! regular one, each root's with no write bit for group or others; on macOS
//! no access list lets anyone else change one either.

use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};

#[cfg(target_os = "macos")]
use super::macos::{granted, listed};
use crate::regular_file;

/// Group and other write bits.
const WRITABLE: u32 = 0o022;
const ROOT: u32 = 0;

/// On Linux an access list that grants a write shows in the group bits.
#[cfg(not(target_os = "macos"))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "macOS's asks the system, which can fail"
)]
fn granted(_path: &Path) -> Result<Option<String>> {
    Ok(None)
}
#[cfg(not(target_os = "macos"))]
use granted as listed;

/// By whom and from where paths are judged.
struct Judge<'a> {
    /// The topmost folder looked at.
    top: &'a Path,
    /// The account every step must belong to.
    owner: u32,
    /// Whom a step's access list lets change it, and how.
    granted: Granted,
}

/// Whom a path's access list lets change it, and how; `None` for nobody.
type Granted = fn(&Path) -> Result<Option<String>>;

/// The bytes of the layer's file at `path`, or `None` when there is no such
/// file. Every other answer is an error: one that cannot be read, or that
/// someone other than the administrator could have written, is never "none".
pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    // Tests own their files and keep them under a folder of their own.
    #[cfg(debug_assertions)]
    if let Some(root) = crate::managed::test_root() {
        return Judge::of_tests(&root, |_| Ok(None)).read(path);
    }
    let top = Path::new("/");
    let (owner, granted) = (ROOT, granted);
    Judge {
        top,
        owner,
        granted,
    }
    .read(path)
}

/// Refuse unless only the administrator can change `path`, a file or folder,
/// or any folder above it: by mode or, on macOS, by any entry of an access
/// list, whichever account it names. For what is done as administrator;
/// [`read`] asks of the guard's own account, for which it starts no program.
pub fn only_administrators(path: &Path) -> Result<()> {
    #[cfg(debug_assertions)]
    if let Some(root) = crate::managed::test_root() {
        // Tests put nothing of the system's own under their folder.
        if !path.starts_with(&root) {
            return Ok(());
        }
        return Judge::of_tests(&root, listed).path(path);
    }
    let top = Path::new("/");
    let (owner, granted) = (ROOT, listed);
    Judge {
        top,
        owner,
        granted,
    }
    .path(path)
}

impl Judge<'_> {
    #[cfg(debug_assertions)]
    fn of_tests(top: &Path, granted: Granted) -> Judge<'_> {
        let owner = rustix::process::geteuid().as_raw();
        Judge {
            top,
            owner,
            granted,
        }
    }

    fn read(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        // Asked first: without a layer, nothing above its place is judged.
        match fs::symlink_metadata(path) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        }
        self.folders_above(path)?;
        // Judged as opened, so the bytes checked are the bytes used.
        let (file, meta) = regular_file::open(path)?;
        self.step(path, &meta)?;
        regular_file::read(file, path, super::MAX_BYTES).map(Some)
    }

    fn path(&self, path: &Path) -> Result<()> {
        self.folders_above(path)?;
        let meta =
            fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
        ensure!(
            meta.is_dir() || meta.is_file(),
            "{} is a link or no regular file",
            path.display()
        );
        self.step(path, &meta)
    }

    fn folders_above(&self, path: &Path) -> Result<()> {
        ensure!(
            path.starts_with(self.top),
            "{} is not a full path",
            path.display()
        );
        let mut folders: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .take_while(|folder| folder.starts_with(self.top))
            .collect();
        folders.reverse();
        for folder in folders {
            let meta = fs::symlink_metadata(folder)
                .with_context(|| format!("reading {}", folder.display()))?;
            ensure!(meta.is_dir(), "{} is not a real folder", folder.display());
            self.step(folder, &meta)?;
        }
        Ok(())
    }

    fn step(&self, path: &Path, meta: &Metadata) -> Result<()> {
        if meta.uid() != self.owner {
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
        if let Some(whom) = (self.granted)(path)? {
            bail!("{} has an access list that lets {whom}", path.display());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
