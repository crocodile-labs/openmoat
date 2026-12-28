//! Not Unix: no check is written yet, so no file is trusted. The layer has no
//! path here ([`super::super::path`]), so nothing asks.

use std::path::Path;

use anyhow::{Result, bail};

pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    bail!("{}: not supported on this system", path.display())
}
