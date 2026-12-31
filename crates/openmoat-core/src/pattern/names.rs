//! Globs over names, whose `*` and `?` may match `/`.
//!
//! In a path a `/` ends a component, and `*` stops at it. An MCP tool's name
//! has no components, and its server chooses it: a `/` there is a character
//! like any other. So where matching more can only hold more
//! ([`crate::engine::Section::crosses`]), an `mcp` pattern is compiled here.

use std::sync::Arc;

use super::lazy::{self, LazyGlob};
use super::{Built, GlobPattern, split_negation};
use crate::policy::PolicyError;

impl GlobPattern {
    /// [`GlobPattern::compile_in`] for a name pattern, compared by case:
    /// with `crosses`, its wildcards match `/` too.
    pub(crate) fn compile_name(
        raw: &str,
        crosses: bool,
        built: &mut Built,
    ) -> Result<Self, PolicyError> {
        Self::compile_with(raw, false, crosses, built)
    }

    pub(super) fn compile_with(
        raw: &str,
        case_insensitive: bool,
        crosses: bool,
        built: &mut Built,
    ) -> Result<Self, PolicyError> {
        let (negated, body) = split_negation(raw);
        if body.is_empty() {
            return Err(PolicyError::EmptyPattern);
        }
        let options = lazy::Options {
            literal_separator: !crosses,
            case_insensitive,
            backslash_escape: None,
        };
        let mut glob_of = |glob: &str| -> Result<Arc<LazyGlob>, PolicyError> {
            built.glob(glob, case_insensitive, crosses, |defer| {
                LazyGlob::build(glob, options, defer).map_err(|e| PolicyError::BadGlob {
                    pattern: raw.to_owned(),
                    error: e,
                })
            })
        };
        let dir = match body.strip_suffix("/**") {
            Some(dir) if !dir.is_empty() => Some(glob_of(dir)?),
            _ => None,
        };
        Ok(Self {
            source: raw.to_owned(),
            matcher: glob_of(body)?,
            dir,
            negated,
        })
    }

    /// Whether its wildcards match `/`.
    pub(super) fn crosses(&self) -> bool {
        !self.matcher.separates()
    }
}

#[cfg(test)]
mod tests {
    use super::{Built, GlobPattern};

    /// One text compiled both ways in one compile gives two globs, whichever
    /// came first, and each keeps its own answer.
    #[test]
    fn a_shared_compile_keeps_the_two_modes_apart() {
        for first in [true, false] {
            let mut built = Built::default();
            let mut of =
                |crosses| GlobPattern::compile_name("mcp__shell__*", crosses, &mut built).unwrap();
            let (a, b) = (of(first), of(!first));
            let path = GlobPattern::compile_in("mcp__shell__*", false, &mut built).unwrap();
            for glob in [&a, &b, &path] {
                assert!(glob.is_match("mcp__shell__run"));
                assert!(!glob.is_match("mcp__shell2__run"));
            }
            for (glob, crosses) in [(&a, first), (&b, !first), (&path, false)] {
                assert_eq!(glob.crosses(), crosses);
                assert_eq!(glob.is_match("mcp__shell__a/b"), crosses);
            }
        }
    }

    /// What a crossing glob matches holds what the other does.
    #[test]
    fn crossing_only_matches_more() {
        let names = [
            "", "a", "a/", "/a", "a/b", "a/b/c", "a//b", "ab", "a\nb", "a\\b", "\u{e9}/x",
        ];
        for raw in [
            "a*", "a?b", "*", "a/**", "**/b", "a/**/c", "a[!x]b", "{a,a/*}", "a**b",
        ] {
            let of =
                |crosses| GlobPattern::compile_name(raw, crosses, &mut Built::default()).unwrap();
            let (wide, narrow) = (of(true), of(false));
            for name in names {
                assert!(
                    wide.is_match(name) || !narrow.is_match(name),
                    "{raw} {name:?}"
                );
            }
            assert!(wide.covers(&narrow), "{raw}");
            assert!(!narrow.covers(&wide), "{raw}");
        }
    }
}
