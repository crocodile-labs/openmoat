//! One state file pinned on its own by a person's command, every other pin
//! left as it is: as missing (`kept::ABSENT`), one a person accepted as
//! deleted, or never had, so a file planted there later is drift, never a file
//! read unpinned from disk; or as the bytes the command just wrote.

use std::path::Path;

use anyhow::{Result, bail};

use super::{Lock, kept, key, sha256_hex};
use crate::home::Home;

impl Lock {
    /// Whether the lock pins `path` as missing.
    pub fn pins_absent(&self, path: &Path) -> bool {
        self.entries
            .get(&key(path))
            .is_some_and(|digest| digest == kept::ABSENT)
    }
}

/// Pin the state file `path`, which a person's command just deleted, as
/// missing (`openmoat cloud leave` removing the last sink); every other pin
/// stays as it is.
pub fn pin_absent(home: &Home, path: &Path) -> Result<()> {
    let lock_path = home.lock_path();
    if !lock_path.is_file() {
        return Ok(());
    }
    let mut lock = Lock::load(&lock_path)?;
    let stored = key(path);
    lock.keys.remove(&stored);
    lock.entries.insert(stored, kept::ABSENT.to_owned());
    lock.save(&lock_path)
}

/// Pin the state file `path` as `written`, the bytes a person's command just
/// wrote there (`openmoat cloud enrol --pair` adding the Cloud sink); every
/// other pin stays as it is, so no other drift is accepted. The file is read
/// back and refused unless it still holds exactly `written`: a change made
/// after the command wrote it is never pinned. The new lock.
pub fn pin_written(home: &Home, path: &Path, written: &[u8]) -> Result<Lock> {
    let lock_path = home.lock_path();
    let mut lock = Lock::load(&lock_path)?;
    let fresh = Lock::pin_owned(Path::new(&lock.binary), &[path.to_path_buf()], &[])?;
    let stored = key(path);
    let Some(digest) = fresh.entries.get(&stored) else {
        bail!("{} is gone; nothing was pinned", path.display());
    };
    if *digest != sha256_hex(written) {
        bail!(
            "{} changed after it was written; nothing was pinned",
            path.display()
        );
    }
    lock.entries.insert(stored.clone(), digest.clone());
    match fresh.keys.get(&stored) {
        Some(keys) => lock.keys.insert(stored, keys.clone()),
        None => lock.keys.remove(&stored),
    };
    lock.save(&lock_path)?;
    Ok(lock)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The deleted file is pinned as missing, and a file planted there later
    /// is drift again.
    #[test]
    fn a_deleted_state_file_is_pinned_as_missing() {
        let dir = tempfile::tempdir().unwrap();
        let home = Home::at(dir.path().join("state"));
        std::fs::create_dir_all(home.root()).unwrap();
        let file = home.delivery_config_path();
        std::fs::write(&file, "version: 1\n").unwrap();
        let lock = Lock::pin(Path::new("/x/openmoat"), std::slice::from_ref(&file)).unwrap();
        lock.save(&home.lock_path()).unwrap();
        std::fs::remove_file(&file).unwrap();
        pin_absent(&home, &file).unwrap();
        let lock = Lock::load(&home.lock_path()).unwrap();
        assert!(lock.pins_absent(&file));
        assert_eq!(lock.verify_one(&file), None);
        std::fs::write(&file, "planted\n").unwrap();
        assert!(lock.verify_one(&file).is_some());
    }

    /// Only the written file's pin moves, to exactly the bytes written: other
    /// drift stays drift, and a file changed after the write is not pinned.
    #[test]
    fn a_written_state_file_is_pinned_alone_and_only_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let home = Home::at(dir.path().join("state"));
        std::fs::create_dir_all(home.root()).unwrap();
        let (file, policy) = (home.delivery_config_path(), home.policy_path());
        std::fs::write(&file, "version: 1\n").unwrap();
        std::fs::write(&policy, "version: 1\n").unwrap();
        let lock = Lock::pin(Path::new("/x/openmoat"), &[file.clone(), policy.clone()]).unwrap();
        lock.save(&home.lock_path()).unwrap();
        std::fs::write(&policy, "version: 1\nrules: []\n").unwrap();

        std::fs::write(&file, "version: 1\nsinks: []\n").unwrap();
        let pinned = pin_written(&home, &file, b"version: 1\nsinks: []\n").unwrap();
        assert_eq!(pinned.verify_one(&file), None);
        assert!(pinned.verify_one(&policy).is_some(), "other drift stays");
        assert_eq!(Lock::load(&home.lock_path()).unwrap(), pinned);

        std::fs::write(&file, "planted\n").unwrap();
        let error = pin_written(&home, &file, b"version: 2\n").unwrap_err();
        assert!(
            error.to_string().contains("changed after it was written"),
            "{error}"
        );
        assert_eq!(Lock::load(&home.lock_path()).unwrap(), pinned, "unchanged");
    }
}
