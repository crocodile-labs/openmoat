//! macOS keeps accounts in Open Directory, not in `/etc/passwd`; `id`, on the
//! sealed system volume, asks it.

use std::path::PathBuf;

use anyhow::Result;

use super::database::{ID_P, ask};

pub(super) fn home() -> Result<PathBuf> {
    let uid = rustix::process::getuid().as_raw();
    ask("/usr/bin/id", &["-P"], &ID_P, uid)
}
