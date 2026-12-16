//! The checks behind `openmoat policy check-diff` (ADR-050) and `check-repo`
//! (ADR-165), as a library: bytes and paths in, findings out. Reading git,
//! stdin and the output formats stay with the caller.

use std::path::PathBuf;

use openmoat_core::PolicyError;

pub mod diff;
pub mod mcp;
pub mod repo;
pub mod token_shape;

pub use diff::{DiffReport, MAX_DIFF_BYTES, check_diff};
pub use openmoat_core::finding::{Finding, Level};
pub use repo::{TreeReport, check_tree, read_repo_policy};

/// Why a check could not run; what it could run but not read in full is a
/// `diff-unchecked` or `repo-unchecked` finding instead.
#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    /// The policy, or the repository policy merged into it, does not compile.
    #[error(transparent)]
    Policy(#[from] PolicyError),
    /// The text is not a unified diff the parser reads in full.
    #[error("reading the diff")]
    Diff(#[source] diff::ParseError),
    /// The diff is larger than [`MAX_DIFF_BYTES`].
    #[error("the diff is larger than {} MiB, more than OpenMoat reads", MAX_DIFF_BYTES / (1024 * 1024))]
    DiffTooLarge,
    /// The tree's root is not a directory.
    #[error("{} is not a directory", .0.display())]
    NotADirectory(PathBuf),
    /// A file the check must read could not be.
    #[error("reading {}", .path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// The repository policy is larger than the check reads.
    #[error("{} is larger than the check reads", .0.display())]
    RepoPolicyTooLarge(PathBuf),
    /// The repository policy is not a valid one.
    #[error("invalid {}", repo::POLICY_FILE)]
    RepoPolicy(#[source] PolicyError),
}
