//! macOS's extended access lists, which mode bits do not show: the system is
//! asked whether this account may change a path in any way ([`granted`]),
//! and, for what is done as administrator, `/bin/ls` what the list says of
//! every account ([`listed`]).

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};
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
pub(super) fn granted(path: &Path) -> Result<Option<String>> {
    if rustix::process::getuid().is_root() {
        return Ok(None);
    }
    for (bit, what) in RIGHTS {
        match rustix::fs::access(path, Access::from_bits_retain(bit)) {
            Ok(()) => return Ok(Some(format!("this account {what}"))),
            Err(Errno::ACCESS | Errno::PERM | Errno::ROFS) => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("asking who may change {}", path.display()));
            }
        }
    }
    Ok(None)
}

/// On the sealed system volume, like `/bin/ps` (`terminal/ancestry/macos.rs`).
const LS: &str = "/bin/ls";
const CHMOD: &str = "/bin/chmod";

/// The rights of an access list's entry that change nothing, and the marks
/// of what inherits it, as `ls` writes them.
const HARMLESS: [&str; 11] = [
    "list",
    "read",
    "search",
    "execute",
    "readattr",
    "readextattr",
    "readsecurity",
    "file_inherit",
    "directory_inherit",
    "limit_inherit",
    "only_inherit",
];

/// The first entry of `path`'s access list that lets any account change it,
/// or `None`. Root reads this too, for whom [`granted`] has no answer.
pub(super) fn listed(path: &Path) -> Result<Option<String>> {
    let out = Command::new(LS)
        .env_clear()
        .arg("-lde")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {LS}"))?;
    ensure!(
        out.status.success(),
        "{LS} cannot list {}: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(changing(&String::from_utf8_lossy(&out.stdout)))
}

/// The first entry of `ls -lde`'s `listing` that is neither a `deny` nor an
/// `allow` of [`HARMLESS`] rights alone, as `others change it (<entry>)`. An
/// entry is ` <n>: <who> [inherited] allow|deny <right>,<right>`, on a line of
/// its own after the file's.
fn changing(listing: &str) -> Option<String> {
    listing
        .lines()
        .skip(1)
        .find(|line| {
            let mut words = line.rsplit(' ');
            let (rights, rule) = (words.next().unwrap_or_default(), words.next());
            match rule {
                Some("deny") => false,
                Some("allow") => !rights.split(',').all(|right| HARMLESS.contains(&right)),
                _ => true,
            }
        })
        .map(|line| format!("others change it ({})", line.trim()))
}

/// Take `path`'s access list away.
pub fn remove_list(path: &Path) -> Result<()> {
    let out = Command::new(CHMOD)
        .env_clear()
        .arg("-N")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {CHMOD}"))?;
    ensure!(
        out.status.success(),
        "{CHMOD} cannot remove the access list of {}: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(())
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

    /// What the system's own `ls` prints for entries its `chmod` made.
    #[test]
    fn a_list_that_lets_anyone_change_a_path_is_found_and_removed() {
        let own = tempfile::tempdir().unwrap();
        let path = own.path();
        let add = |entry: &str| {
            let made = Command::new(CHMOD).args(["+a", entry]).arg(path).status();
            assert!(made.unwrap().success(), "{entry}");
        };
        assert_eq!(listed(path).unwrap(), None);
        add("everyone allow list,search,readattr,readextattr,readsecurity,file_inherit");
        add("everyone deny delete");
        assert_eq!(listed(path).unwrap(), None);
        for right in [
            "add_file",
            "add_subdirectory",
            "delete",
            "delete_child",
            "writeattr",
            "writeextattr",
            "writesecurity",
            "chown",
            "add_file,only_inherit,file_inherit",
        ] {
            add(&format!("everyone allow {right}"));
            let found = listed(path).unwrap();
            assert!(found.is_some_and(|w| w.contains("everyone")), "{right}");
            remove_list(path).unwrap();
            assert_eq!(listed(path).unwrap(), None);
        }
        assert!(listed(&path.join("none")).is_err());
        for system in ["/", "/Library", "/Library/Application Support", LS, CHMOD] {
            assert_eq!(listed(Path::new(system)).unwrap(), None, "{system}");
        }
    }

    #[test]
    fn a_line_it_does_not_know_counts_as_a_change() {
        let file = "drwxr-xr-x+ 2 root  wheel  64 Dec 28 10:00 /x\n";
        for (entries, harmless) in [
            ("", true),
            (" 0: group:domain users inherited allow list,search\n", true),
            (" 0: user:bob allow list,something_new\n", false),
            (" 0: user:bob permits list\n", false),
            (" 0: group:x allow read allow write\n", false),
        ] {
            let found = changing(&format!("{file}{entries}"));
            assert_eq!(found.is_none(), harmless, "{entries}: {found:?}");
        }
    }
}
