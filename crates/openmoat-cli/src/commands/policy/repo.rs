//! `openmoat policy check-repo [<dir>]` (ADR-165): what a working tree already
//! holds that steers a coding agent, checked by the core's `repo_posture`.
//!
//! This module reads the tree (`repo/tree.rs`) and hands each file to the
//! checks that read it; the hosts' own readers find the settings and MCP
//! files their specs name (`repo/hosts.rs`). Nothing in the tree runs, and no
//! link out of it is followed. Exit codes and formats are `check-diff`'s.

mod hosts;
mod tree;

use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use openmoat_core::RepoPolicy;
use openmoat_core::finding::{self, Finding};
use openmoat_core::repo_posture::{self, Posture};

use super::diff::{self, output, source};
use crate::cli::CheckRepoArgs;
use crate::exit::Code;

/// What the report's file count counts.
const FILES_READ: &str = "files read";

pub fn run(args: &CheckRepoArgs) -> Result<Code> {
    let root = args.dir.as_deref().unwrap_or(Path::new("."));
    let (user, policy_source) = match &args.policy {
        Some(path) => (
            crate::context::load_policy(path)?,
            path.display().to_string(),
        ),
        None => source::default_policy()?,
    };
    let repo = read_repo_policy(root)?;
    let policy = match &repo {
        // Not trusted (`openmoat trust`): it only adds deny and review rules (ADR-022).
        Some(repo) => repo.merge(&user, false)?,
        None => user,
    };
    let posture = Posture::new(&policy, openmoat_audit::token_shape)?;
    let (findings, read) = check_tree(root, &posture, repo.as_ref())?;
    let repo_policy = repo.as_ref().map(|_| source::REPO_POLICY);
    let report =
        output::Report::new(&findings, read, &policy_source, repo_policy).counting(FILES_READ);
    output::write(args.format.unwrap_or_else(diff::default_format), &report)?;
    Ok(diff::exit_code(&findings))
}

/// Every finding in the tree at `root`, and how many files were read.
fn check_tree(
    root: &Path,
    posture: &Posture<'_>,
    repo: Option<&RepoPolicy>,
) -> Result<(Vec<Finding>, usize)> {
    let hosts = hosts::Files::of_every_host();
    let mut findings: Vec<Finding> = Vec::new();
    let mut add = |found: Vec<Finding>| {
        for f in found {
            finding::add(&mut findings, f);
        }
    };
    if let Some(repo) = repo {
        add(repo_posture::repo_policy(source::REPO_POLICY, repo)
            .into_iter()
            .collect());
    }
    let read = tree::walk(root, |entry| match entry {
        tree::Entry::File { path, text } => add(check_file(posture, &hosts, &path, &text)),
        tree::Entry::Skipped(found) => add(vec![found]),
    })?;
    Ok((findings, read))
}

/// The tree's own policy, when it has one; an error when it cannot be read,
/// as `check-diff` and the hook treat it (ADR-022). A link is not followed
/// (the walk reports one that leaves the tree), and a policy past the size
/// limit is an error rather than a policy left out.
fn read_repo_policy(root: &Path) -> Result<Option<RepoPolicy>> {
    let path = root.join(source::REPO_POLICY);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        Ok(meta) if !meta.is_file() => return Ok(None),
        Ok(meta) => ensure!(
            meta.len() <= repo_posture::MAX_FILE_BYTES,
            "{} is larger than the check reads",
            path.display()
        ),
    }
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let repo =
        RepoPolicy::parse(&text).with_context(|| format!("invalid {}", source::REPO_POLICY))?;
    Ok(Some(repo))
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
