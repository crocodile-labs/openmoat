//! `check-repo`'s checks (ADR-165): what a working tree already holds that
//! steers a coding agent, checked by the core's `repo_posture`.
//!
//! This module reads the tree (`repo/tree.rs`) and hands each file to the
//! checks that read it; the hosts' own readers find the settings and MCP
//! files their specs name (`repo/hosts.rs`). Nothing in the tree runs, and no
//! link out of it is followed.

mod hosts;
mod tree;

use std::path::{Path, PathBuf};

use openmoat_core::finding::{self, Finding};
use openmoat_core::repo_posture::{self, Posture};
use openmoat_core::{Policy, RepoPolicy};

use crate::CheckError;

/// The repository policy's path in a repository (ADR-022).
pub const POLICY_FILE: &str = ".moat/policy.yaml";

/// What checking one tree found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeReport {
    /// Every finding, merged on path and line, in the order of the walk.
    pub findings: Vec<Finding>,
    /// How many files were read.
    pub files_read: usize,
}

/// Every finding in the tree at `root` under `policy`, with the tree's own
/// policy `repo` (from [`read_repo_policy`]) merged as untrusted: it only adds
/// deny and review rules (ADR-022).
pub fn check_tree(
    root: &Path,
    policy: &Policy,
    repo: Option<&RepoPolicy>,
) -> Result<TreeReport, CheckError> {
    let merged = repo.map(|repo| repo.merge(policy, false)).transpose()?;
    let posture = Posture::new(
        merged.as_ref().unwrap_or(policy),
        crate::token_shape::token_shape,
    )?;
    let hosts = hosts::Files::of_every_host();
    let mut findings: Vec<Finding> = Vec::new();
    let mut add = |found: Vec<Finding>| {
        for f in found {
            finding::add(&mut findings, f);
        }
    };
    if let Some(repo) = repo {
        add(repo_posture::repo_policy(POLICY_FILE, repo)
            .into_iter()
            .collect());
    }
    let files_read = tree::walk(root, |entry| match entry {
        tree::Entry::File { path, text } => add(check_file(&posture, &hosts, &path, &text)),
        tree::Entry::Skipped(found) => add(vec![found]),
    })?;
    Ok(TreeReport {
        findings,
        files_read,
    })
}

/// The tree's own policy, when it has one; an error when it cannot be read,
/// as `check-diff` and the hook treat it (ADR-022). A link is not followed
/// (the walk reports one that leaves the tree), and a policy past the size
/// limit is an error rather than a policy left out.
pub fn read_repo_policy(root: &Path) -> Result<Option<RepoPolicy>, CheckError> {
    let path = root.join(POLICY_FILE);
    let failed = |path: &PathBuf| {
        let path = path.clone();
        move |source| CheckError::Read { path, source }
    };
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(failed(&path)(e)),
        Ok(meta) if !meta.is_file() => return Ok(None),
        Ok(meta) if meta.len() > repo_posture::MAX_FILE_BYTES => {
            return Err(CheckError::RepoPolicyTooLarge(path));
        }
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(&path).map_err(failed(&path))?;
    RepoPolicy::parse(&text)
        .map(Some)
        .map_err(CheckError::RepoPolicy)
}

/// Every check that reads the file `path` of the tree, whose text is `text`.
fn check_file(posture: &Posture<'_>, hosts: &hosts::Files, path: &str, text: &str) -> Vec<Finding> {
    let mut found = posture.secrets(path, text);
    if posture.is_instruction(path) {
        found.extend(posture.instructions(path, text));
    }
    if tree::is_workflow(path) {
        found.extend(posture.workflow(path, text));
    }
    found.extend(hosts.check(posture, path, text));
    found
}

#[cfg(test)]
mod tests;
