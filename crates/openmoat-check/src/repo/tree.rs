//! Reading a working tree for `check-repo`: every regular file up to the
//! limits, `.git` left out. A symbolic link is never followed; one that
//! points out of the tree is a finding. What is past a limit, or cannot be
//! read, is a `repo-unchecked` finding, never a clean result.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use openmoat_core::change_path::{Placed, place};
use openmoat_core::finding::Finding;
use openmoat_core::repo_posture::{MAX_FILE_BYTES, MAX_FILES, link_outside, unchecked};

use crate::CheckError;

/// git's own directory: its objects are the history, not the tree.
const GIT_DIR: &str = ".git";
/// Where GitHub reads a repository's workflows, and their extensions.
const WORKFLOWS_DIR: &str = ".github/workflows/";
const WORKFLOW_EXTENSIONS: &[&str] = &[".yml", ".yaml"];
const MIB: u64 = 1024 * 1024;

/// What the walk hands on.
pub enum Entry {
    /// A text file and its repository path.
    File { path: String, text: String },
    /// A finding about a file or link that was not read.
    Skipped(Finding),
}

/// Whether `path` is a workflow GitHub runs.
pub fn is_workflow(path: &str) -> bool {
    path.strip_prefix(WORKFLOWS_DIR).is_some_and(|name| {
        !name.contains('/') && WORKFLOW_EXTENSIONS.iter().any(|e| name.ends_with(e))
    })
}

/// Visit every file of the tree at `root`, sorted by path; how many were read.
pub fn walk(root: &Path, mut visit: impl FnMut(Entry)) -> Result<usize, CheckError> {
    if !root.is_dir() {
        return Err(CheckError::NotADirectory(root.to_path_buf()));
    }
    let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
    let (mut read, mut past_limit) = (0_usize, 0_usize);
    while let Some((dir, prefix)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            visit(Entry::Skipped(unchecked(&prefix, cannot_read())));
            continue;
        };
        let (entries, failed): (Vec<_>, Vec<_>) = entries.partition(Result::is_ok);
        if !failed.is_empty() {
            visit(Entry::Skipped(unchecked(&prefix, cannot_read())));
        }
        let mut entries: Vec<fs::DirEntry> = entries.into_iter().filter_map(Result::ok).collect();
        // Reversed, so the stack pops the first name first.
        entries.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                visit(Entry::Skipped(unchecked(&path, cannot_read())));
                continue;
            };
            if kind.is_symlink() {
                if points_outside(&entry.path(), &prefix) {
                    visit(Entry::Skipped(link_outside(&path)));
                }
            } else if kind.is_dir() {
                if name != GIT_DIR {
                    stack.push((entry.path(), path));
                }
            } else if kind.is_file() {
                if read >= MAX_FILES {
                    past_limit += 1;
                    continue;
                }
                read += 1;
                if let Some(entry) = read_file(&entry.path(), path) {
                    visit(entry);
                }
            }
        }
    }
    if past_limit > 0 {
        visit(Entry::Skipped(unchecked(
            "",
            format!(
                "the tree holds {past_limit} more files than the {MAX_FILES} the check reads; \
                 they were not checked"
            ),
        )));
    }
    Ok(read)
}

/// Whether the link at `link`, in the tree's directory `dir`, points outside
/// the tree; one whose target cannot be read counts as outside.
fn points_outside(link: &Path, dir: &str) -> bool {
    match fs::read_link(link) {
        Ok(target) => place(&target.to_string_lossy(), dir) == Placed::Outside,
        Err(_) => true,
    }
}

/// The file at `full` as an entry; `None` for a binary file, which no check reads.
fn read_file(full: &Path, path: String) -> Option<Entry> {
    let mut bytes = Vec::new();
    let opened =
        fs::File::open(full).and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes));
    if opened.is_err() {
        return Some(Entry::Skipped(unchecked(&path, cannot_read())));
    }
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Some(Entry::Skipped(unchecked(
            &path,
            format!(
                "is larger than {} MiB, more than the check reads; it was not checked",
                MAX_FILE_BYTES / MIB
            ),
        )));
    }
    if bytes.contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(Entry::File { path, text })
}

fn cannot_read() -> String {
    "could not be read; it was not checked".to_owned()
}
