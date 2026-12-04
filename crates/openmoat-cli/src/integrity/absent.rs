//! State files the lock pins as missing (`kept::ABSENT`): one a person
//! accepted as deleted, or never had. A file planted there later is drift,
//! never a file read unpinned from disk.

use std::path::Path;

use anyhow::Result;

use super::{Lock, kept, key};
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
}
