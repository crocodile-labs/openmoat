//! A regular file opened as it stands: no link followed as its last step, no
//! FIFO waited for, and judged by what was opened, not by its name.

use std::fs::{File, Metadata, OpenOptions};
use std::io::Read as _;
use std::path::Path;

use anyhow::{Context as _, Result, ensure};

/// `options` that open no link (Unix) and wait for no FIFO.
#[cfg(unix)]
pub fn as_it_stands(options: &mut OpenOptions) -> &mut OpenOptions {
    use std::os::unix::fs::OpenOptionsExt as _;

    use rustix::fs::OFlags;
    options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed())
}

/// Windows: a link there needs a right accounts do not have by default, and
/// the callers check the path before.
#[cfg(not(unix))]
pub fn as_it_stands(options: &mut OpenOptions) -> &mut OpenOptions {
    options
}

/// The regular file `path`, open for reading, and its metadata as opened.
pub fn open(path: &Path) -> Result<(File, Metadata)> {
    let file = as_it_stands(OpenOptions::new().read(true))
        .open(path)
        .with_context(|| format!("opening {} (a link is not followed)", path.display()))?;
    let meta = file
        .metadata()
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(meta.is_file(), "{} is not a regular file", path.display());
    Ok((file, meta))
}

/// All of `file`, opened from `path`; an error past `max` bytes.
pub fn read(file: File, path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .with_context(|| format!("reading {}", path.display()))?;
    ensure!(
        bytes.len() as u64 <= max,
        "{} is larger than {max} bytes",
        path.display()
    );
    Ok(bytes)
}
