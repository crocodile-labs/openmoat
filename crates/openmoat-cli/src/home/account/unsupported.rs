//! No hook for every account here yet, so no account is looked up.

use std::path::PathBuf;

use anyhow::{Result, bail};

pub(super) fn home() -> Result<PathBuf> {
    bail!("not supported on this system")
}
