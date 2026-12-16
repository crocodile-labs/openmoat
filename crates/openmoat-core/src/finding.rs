//! What `openmoat policy check-diff` (ADR-050) and `openmoat policy check-repo`
//! (ADR-165) report: one finding per path (and line), in one JSON shape both
//! commands write, so CI and OpenMoat Cloud read either the same way.

use serde::Serialize;

use crate::Verdict;

/// How much a finding holds up a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// A person should look before it is merged: the policy holds it for review.
    Review,
    /// The policy denies it.
    Deny,
}

impl Level {
    /// `review` or `deny`, as the report writes it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Deny => "deny",
        }
    }

    /// The level of a decision's verdict; `None` for one nobody needs to look at.
    #[must_use]
    pub fn of(verdict: Verdict) -> Option<Self> {
        match verdict {
            Verdict::Deny => Some(Self::Deny),
            Verdict::Review => Some(Self::Review),
            _ => None,
        }
    }
}

/// One thing a change or a repository holds that the policy protects. It never
/// holds the text it was found in: a reason says what was found, not the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The strictest level of its rules.
    pub level: Level,
    /// The path in the repository, `/`-separated; empty for the whole input.
    pub path: String,
    /// The line in the file, where the finding is on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The rule ids that found it.
    pub rules: Vec<String>,
    /// One reason per rule, at least.
    pub reasons: Vec<String>,
}

impl Finding {
    /// A finding of one rule on `path`, with no line.
    #[must_use]
    pub fn new(level: Level, path: &str, rule: &str, reason: String) -> Self {
        Self {
            level,
            path: path.to_owned(),
            line: None,
            rules: vec![rule.to_owned()],
            reasons: vec![reason],
        }
    }

    /// Add `other`, about the same path: the stricter level, every rule and reason.
    pub fn absorb(&mut self, other: Self) {
        self.level = self.level.max(other.level);
        for rule in other.rules {
            if !self.rules.contains(&rule) {
                self.rules.push(rule);
            }
        }
        for reason in other.reasons {
            if !self.reasons.contains(&reason) {
                self.reasons.push(reason);
            }
        }
    }
}

/// `finding` added to `findings`: merged into the one on the same path and
/// line, when there is one.
pub fn add(findings: &mut Vec<Finding>, finding: Finding) {
    match findings
        .iter_mut()
        .find(|f| f.path == finding.path && f.line == finding.line)
    {
        Some(found) => found.absorb(finding),
        None => findings.push(finding),
    }
}

/// The strictest level among `findings`.
#[must_use]
pub fn worst(findings: &[Finding]) -> Option<Level> {
    findings.iter().map(|f| f.level).max()
}
