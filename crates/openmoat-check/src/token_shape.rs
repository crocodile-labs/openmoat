//! Token formats with a vendor prefix: what the push check, `check-diff` and
//! `check-repo` refuse, and what openmoat-audit masks. Here, not in the audit
//! crate, so a caller that checks changes links no audit store.

use std::sync::LazyLock;

use regex::Regex;

/// Well-known token formats with a vendor prefix, by name. Rarely anything
/// else, so `moat guard` also refuses a push that adds one ([`token_shape`]), and
/// openmoat-audit masks one before it records a text.
pub const TOKEN_SHAPES: &[(&str, &str)] = &[
    (
        "a GitHub token",
        r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b",
    ),
    ("a GitHub token", r"\bgithub_pat_[A-Za-z0-9_]{20,}\b"),
    (
        "an OpenAI or Anthropic key",
        r"\bsk-(?:[a-z]+-)?[A-Za-z0-9]{16,}\b",
    ),
    // Anthropic (`sk-ant-api03-…`) and OpenAI project, service-account and
    // admin keys, whose body also holds `-` and `_`.
    (
        "an OpenAI or Anthropic key",
        r"\bsk-(?:ant|proj|svcacct|admin)-[A-Za-z0-9_-]{16,}\b",
    ),
    ("an AWS access key id", r"\bAKIA[0-9A-Z]{16}\b"),
    ("a Slack token", r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b"),
    ("a Google API key", r"\bAIza[0-9A-Za-z_-]{30,}\b"),
    ("an npm token", r"\bnpm_[A-Za-z0-9]{30,}\b"),
    (
        "a GitLab token",
        r"\b(?:glpat|gldt|glrt|glptt|glft|glsoat|glcbt|glimt|glagent|gloas)-[A-Za-z0-9_-]{20,}\b",
    ),
];

/// [`TOKEN_SHAPES`] compiled, with their names; `None` when one does not
/// compile, which a test rules out.
static SHAPES: LazyLock<Option<Vec<(Regex, &'static str)>>> = LazyLock::new(|| {
    TOKEN_SHAPES
        .iter()
        .map(|(name, pattern)| Regex::new(pattern).map(|re| (re, *name)))
        .collect::<Result<_, _>>()
        .ok()
});

/// What kind of token `text` holds, if it holds one of [`TOKEN_SHAPES`]. If
/// the shapes could not be compiled, every text counts as holding one.
#[must_use]
pub fn token_shape(text: &str) -> Option<&'static str> {
    let Some(shapes) = SHAPES.as_deref() else {
        return Some("a token (the patterns could not be compiled)");
    };
    shapes
        .iter()
        .find(|(re, _)| re.is_match(text))
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::{SHAPES, TOKEN_SHAPES};

    #[test]
    fn every_shape_compiles() {
        assert!(
            SHAPES
                .as_ref()
                .is_some_and(|p| p.len() == TOKEN_SHAPES.len())
        );
    }
}
