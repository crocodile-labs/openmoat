//! The policy layer the computer's administrator installs (ADR-177): one file
//! in a folder only the administrator can write, holding a team's signed
//! bundle (ADR-119) for every account of the machine.

use std::path::PathBuf;

use anyhow::Result;
use openmoat_hosts::{Platform, SystemFile};

mod trust;

/// The file per platform; none on Windows yet. Not `org.key`'s folder
/// (ADR-156), which may belong to the person's account.
const FILES: &[SystemFile] = &[
    SystemFile::at(
        "/Library/Application Support/OpenMoat Managed/policy.json",
        &[Platform::MacOs],
    ),
    SystemFile::at(
        "/etc/openmoat-managed/policy.json",
        &[Platform::Linux, Platform::Wsl],
    ),
];

/// Where the layer is on this machine; `None` on a platform that has none.
/// Compiled in: only debug builds move it, under `MOAT_TEST_SYSTEM_ROOT`.
#[must_use]
pub fn path() -> Option<PathBuf> {
    crate::managed::on_this_platform(FILES, crate::os_version::platform())
}

/// The bytes of the layer's file, or `None` without one. A file that anyone
/// but the administrator could have written, or that cannot be read, is an
/// error, never "none".
fn bytes() -> Result<Option<Vec<u8>>> {
    path().map_or(Ok(None), |path| trust::read(&path))
}
