//! macOS's extended access lists, which mode bits do not show: the system is
//! asked whether this account may change a path in any way.

use std::path::Path;

use anyhow::{Context as _, Result};
use rustix::fs::Access;
use rustix::io::Errno;

/// The rights of `sys/unistd.h`'s extended `access(2)`, each with what it
/// lets an account do. Asked one at a time: a call for several answers yes
/// only when every one is granted.
const RIGHTS: [(i32, &str); 6] = [
    (1 << 10, "write to it"),            // _WRITE_OK
    (1 << 12, "delete it"),              // _DELETE_OK
    (1 << 13, "add to it"),              // _APPEND_OK
    (1 << 14, "delete what is in it"),   // _RMFILE_OK
    (1 << 20, "change its permissions"), // _WPERM_OK
    (1 << 21, "change its owner"),       // _CHOWN_OK
];

/// What this account may do to change `path`, or `None`; never anything as
/// root, who may do everything.
pub(super) fn granted(path: &Path) -> Result<Option<&'static str>> {
    if rustix::process::getuid().is_root() {
        return Ok(None);
    }
    for (bit, what) in RIGHTS {
        match rustix::fs::access(path, Access::from_bits_retain(bit)) {
            Ok(()) => return Ok(Some(what)),
            Err(Errno::ACCESS | Errno::PERM | Errno::ROFS) => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("asking who may change {}", path.display()));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_accounts_rights_are_asked_of_the_system() {
        if rustix::process::getuid().is_root() {
            return;
        }
        let own = tempfile::tempdir().unwrap();
        assert!(granted(own.path()).unwrap().is_some());
        // Folders above the layer's on every Mac, one on the read-only volume.
        for system in ["/", "/Library", "/Library/Application Support"] {
            assert_eq!(granted(Path::new(system)).unwrap(), None, "{system}");
        }
        assert!(granted(&own.path().join("none")).is_err());
    }
}
