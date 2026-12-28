use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::PathBuf;

use super::*;

/// `<top>/etc/layer/policy.json`, all this account's and only its to write.
struct Tree {
    dir: tempfile::TempDir,
}

impl Tree {
    fn new() -> Self {
        let tree = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(tree.folder()).unwrap();
        fs::write(tree.file(), "layer").unwrap();
        for (path, mode) in [
            (tree.dir.path().to_path_buf(), 0o755),
            (tree.dir.path().join("etc"), 0o755),
            (tree.folder(), 0o755),
            (tree.file(), 0o644),
        ] {
            set_mode(&path, mode);
        }
        tree
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("etc/layer")
    }

    fn file(&self) -> PathBuf {
        self.folder().join("policy.json")
    }

    fn read(&self) -> Result<Option<Vec<u8>>> {
        self.read_as(rustix::process::geteuid().as_raw())
    }

    fn read_as(&self, owner: u32) -> Result<Option<Vec<u8>>> {
        read_below(self.dir.path(), &self.file(), owner, |_| Ok(None))
    }

    fn refused(&self, why: &str) {
        let error = format!("{:#}", self.read().unwrap_err());
        assert!(error.contains(why), "{error}");
    }
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_file_only_its_owner_can_change_is_read() {
    assert_eq!(Tree::new().read().unwrap().unwrap(), b"layer");
}

#[test]
fn link() {
    // The file, then the folder it is in.
    let tree = Tree::new();
    let moved = tree.folder().join("moved");
    fs::rename(tree.file(), &moved).unwrap();
    symlink(&moved, tree.file()).unwrap();
    tree.refused("a link is not followed");

    let tree = Tree::new();
    let moved = tree.dir.path().join("moved");
    fs::rename(tree.folder(), &moved).unwrap();
    symlink(&moved, tree.folder()).unwrap();
    tree.refused("not a real folder");

    // One to nothing is still something at the layer's place.
    let tree = Tree::new();
    fs::remove_file(tree.file()).unwrap();
    symlink("/nowhere", tree.file()).unwrap();
    tree.refused("a link is not followed");
}

#[test]
fn user_owned_parent() {
    let someone_else = rustix::process::geteuid().as_raw() + 1;
    let error = Tree::new().read_as(someone_else).unwrap_err().to_string();
    assert!(error.contains("not to the administrator"), "{error}");
}

#[test]
fn group_or_world_writable() {
    let steps: [fn(&Tree) -> PathBuf; 4] = [
        |t| t.dir.path().to_path_buf(),
        |t| t.dir.path().join("etc"),
        Tree::folder,
        Tree::file,
    ];
    for step in steps {
        for mode in [0o775, 0o757] {
            let tree = Tree::new();
            set_mode(&step(&tree), mode);
            tree.refused(&format!("mode {mode:o}"));
        }
    }
}

#[test]
fn access_list() {
    let tree = Tree::new();
    let owner = rustix::process::geteuid().as_raw();
    for listed in [tree.folder(), tree.file()] {
        let granted = |path: &Path| Ok((path == listed).then_some("add to it"));
        let error = read_below(tree.dir.path(), &tree.file(), owner, granted).unwrap_err();
        assert!(error.to_string().contains("add to it"), "{error}");
    }
}

#[test]
fn not_a_file_and_a_fifo_does_not_block() {
    let tree = Tree::new();
    fs::remove_file(tree.file()).unwrap();
    fs::create_dir(tree.file()).unwrap();
    tree.refused("not a regular file");

    fs::remove_dir(tree.file()).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(tree.file())
        .status()
        .unwrap();
    assert!(made.success());
    tree.refused("not a regular file");
}

#[test]
fn too_large() {
    let tree = Tree::new();
    let file = File::options().write(true).open(tree.file()).unwrap();
    file.set_len(crate::managed_layer::trust::MAX_BYTES)
        .unwrap();
    assert!(tree.read().is_ok());
    file.set_len(crate::managed_layer::trust::MAX_BYTES + 1)
        .unwrap();
    tree.refused("larger than");
}

#[test]
fn not_found_is_none() {
    let tree = Tree::new();
    fs::remove_file(tree.file()).unwrap();
    // Nothing is judged without a file: its folder may be as it likes.
    set_mode(&tree.folder(), 0o777);
    assert_eq!(tree.read().unwrap(), None);
    fs::remove_dir(tree.folder()).unwrap();
    assert_eq!(tree.read().unwrap(), None);
}

#[test]
fn other_errors_are_not_none() {
    // A file where the folder should be.
    let tree = Tree::new();
    fs::remove_dir_all(tree.folder()).unwrap();
    fs::write(tree.folder(), "").unwrap();
    assert!(tree.read().is_err());

    if rustix::process::geteuid().is_root() {
        return;
    }
    // A folder that cannot be entered, a file that cannot be read.
    let tree = Tree::new();
    set_mode(&tree.folder(), 0o600);
    let entered = tree.read();
    set_mode(&tree.folder(), 0o755);
    assert!(entered.is_err());
    set_mode(&tree.file(), 0o200);
    tree.refused("opening");
}
