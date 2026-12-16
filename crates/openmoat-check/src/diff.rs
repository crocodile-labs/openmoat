//! `check-diff`'s checks (ADR-050): what a change touches that the policy
//! protects, from the text of a unified diff. Where the diff comes from (git,
//! stdin, a pull request's API) is the caller's.

pub mod gate;
pub mod parse;

use openmoat_core::finding::Finding;
use openmoat_core::{Policy, RepoPolicy};

pub use gate::{Gate, unchecked, widenings};
pub use parse::{FileChange, ParseError};

use crate::CheckError;

/// At most this much of a diff is read. A larger change is still checked
/// path by path from git's list of files; its added lines are not searched.
pub const MAX_DIFF_BYTES: usize = 64 * 1024 * 1024;

/// What checking one diff found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    /// Every finding, merged on path and line, in the order of the diff.
    pub findings: Vec<Finding>,
    /// How many files the diff changes.
    pub files: usize,
}

/// The findings of the unified diff `patch` under `policy`, with the
/// repository's own policy merged as untrusted (it only adds deny and review
/// rules, ADR-022). `policy_files` are the repository paths of the policy
/// files the caller read, whose change is reported.
pub fn check_diff(
    policy: &Policy,
    repo_policy: Option<&RepoPolicy>,
    policy_files: &[String],
    patch: &[u8],
) -> Result<DiffReport, CheckError> {
    if patch.len() > MAX_DIFF_BYTES {
        return Err(CheckError::DiffTooLarge);
    }
    let files = parse::parse(&String::from_utf8_lossy(patch)).map_err(CheckError::Diff)?;
    let merged = repo_policy
        .map(|repo| repo.merge(policy, false))
        .transpose()?;
    let gate = Gate::new(merged.as_ref().unwrap_or(policy), policy_files)?;
    Ok(DiffReport {
        findings: gate.check(&files),
        files: files.len(),
    })
}

#[cfg(test)]
mod tests {
    use openmoat_core::rule_id::{DIFF_PATH, DIFF_SECRET};
    use openmoat_core::{DEFAULT_POLICY, Policy};

    use super::{CheckError, MAX_DIFF_BYTES, check_diff};

    #[test]
    fn a_diff_is_checked_from_its_bytes() {
        let policy = Policy::parse(DEFAULT_POLICY).unwrap();
        let token = format!("gh{}_{}", "p", "Zq3x".repeat(9));
        let patch = format!(
            "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-x\n\
             +let t = \"{token}\";\ndiff --git a/../x b/../x\n--- a/../x\n+++ b/../x\n\
             @@ -1 +1 @@\n-a\n+b\n"
        );
        let report = check_diff(&policy, None, &[], patch.as_bytes()).unwrap();
        assert_eq!(report.files, 2);
        let rules: Vec<&str> = report
            .findings
            .iter()
            .flat_map(|f| f.rules.iter().map(String::as_str))
            .collect();
        assert_eq!(rules, [DIFF_SECRET, DIFF_PATH]);
        assert!(
            report
                .findings
                .iter()
                .all(|f| !f.reasons.concat().contains(&token))
        );
    }

    #[test]
    fn what_is_not_a_diff_or_is_too_large_is_an_error() {
        let policy = Policy::parse(DEFAULT_POLICY).unwrap();
        assert!(matches!(
            check_diff(&policy, None, &[], b"hello\n"),
            Err(CheckError::Diff(_))
        ));
        let large = vec![b' '; MAX_DIFF_BYTES + 1];
        assert!(matches!(
            check_diff(&policy, None, &[], &large),
            Err(CheckError::DiffTooLarge)
        ));
    }
}
