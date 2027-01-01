//! A path pattern compiled once for [`covers`](super::covers): code that compares many
//! patterns with each other (a directory grant's exclusions) compiles each one
//! once instead of on every comparison.

use super::glob;
use crate::pattern::GlobPattern;

/// A path pattern compiled once. Answers as [`covers`](super::covers) does for any kind but
/// `shell`.
#[derive(Debug, Clone)]
pub struct PathCover(Option<GlobPattern>);

impl PathCover {
    /// `raw` compiled; a pattern that does not compile covers nothing and is
    /// covered by nothing, as in [`covers`](super::covers).
    #[must_use]
    pub fn new(raw: &str) -> Self {
        Self(glob(raw))
    }

    /// [`covers`](super::covers) of a path kind, `self` as `by` and `other` as `target`.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        matches!((&self.0, &other.0), (Some(by), Some(target)) if by.covers(target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Kind;
    use crate::lint::covers;

    /// The compiled form answers as `covers` does, for every pair.
    #[test]
    fn a_path_cover_answers_as_covers_does() {
        let patterns = [
            "~/.config/git/**",
            "~/.config/**",
            "${project}/.git/**",
            "${project}/.git/hooks/**",
            "**/.vscode/**",
            "/a/**/.vscode/**",
            "/a/b",
            "/a/b/**",
            "/a/*.yml",
            "/a/x.yml",
            "!/a/b/**",
            "[bad",
            "/usr/**",
            "/usr/local/**",
        ];
        for by in patterns {
            for target in patterns {
                assert_eq!(
                    PathCover::new(by).covers(&PathCover::new(target)),
                    covers(Kind::FsWrite, by, target),
                    "{by} covers {target}"
                );
            }
        }
    }
}
