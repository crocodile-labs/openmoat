//! Whether only the administrator can have written the layer's file, and its
//! bytes when so (ADR-177 decision 2).

use std::path::Path;

use anyhow::Result;

use crate::regular_file;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(not(unix))]
mod other;
#[cfg(unix)]
mod unix;

#[cfg(not(unix))]
pub use other::{only_administrators, read};
#[cfg(unix)]
pub use unix::{only_administrators, read};

/// Largest layer file read.
pub const MAX_BYTES: u64 = 4 << 20;

/// The bytes of the layer's file, whoever may have written it: for the
/// administrator, who trusts them only once their signature verifies.
pub fn read_anyones(path: &Path) -> Result<Vec<u8>> {
    let (file, _) = regular_file::open(path)?;
    regular_file::read(file, path, MAX_BYTES)
}
