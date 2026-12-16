//! `openmoat policy check-repo [<dir>]` (ADR-165): what a working tree already
//! holds that steers a coding agent. The checks are `openmoat-check`'s
//! (`check_tree`); this command loads the policy and writes the report.
//! Exit codes and formats are `check-diff`'s.

use std::path::Path;

use anyhow::Result;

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
    let repo = openmoat_check::read_repo_policy(root)?;
    let checked = openmoat_check::check_tree(root, &user, repo.as_ref())?;
    let repo_policy = repo.as_ref().map(|_| source::REPO_POLICY);
    let report = output::Report::new(
        &checked.findings,
        checked.files_read,
        &policy_source,
        repo_policy,
    )
    .counting(FILES_READ);
    output::write(args.format.unwrap_or_else(diff::default_format), &report)?;
    Ok(diff::exit_code(&checked.findings))
}
