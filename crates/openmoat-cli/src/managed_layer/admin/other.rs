//! Not Unix: the layer has no path here ([`super::super::path`]), so nothing
//! is installed and nothing below is reached.

use std::fs::File;
use std::path::Path;

use anyhow::{Result, bail};

pub fn is_administrator() -> bool {
    false
}

pub fn prepare(folder: &Path) -> Result<()> {
    bail!("{}: not supported on this system", folder.display())
}

pub fn everyone_reads(file: &Path) -> Result<()> {
    bail!("{}: not supported on this system", file.display())
}

pub fn everyone_runs(program: &Path) -> Result<()> {
    bail!("{}: not supported on this system", program.display())
}

pub fn everyone_enters(file: &Path) -> Result<()> {
    bail!("{}: not supported on this system", file.display())
}

pub fn make_folders(folder: &Path) -> Result<()> {
    bail!("{}: not supported on this system", folder.display())
}

pub fn take_turn(folder: &Path) -> Result<File> {
    bail!("{}: not supported on this system", folder.display())
}

pub fn flush(folder: &Path) -> Result<()> {
    bail!("{}: not supported on this system", folder.display())
}
