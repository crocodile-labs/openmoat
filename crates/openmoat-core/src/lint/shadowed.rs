//! Patterns nothing reaches: one an earlier list matches whole, and one an
//! exclusion of its own list takes out whole.

use super::{HOME, PROJECT, Warning, glob};
use crate::engine::Section;
use crate::kind::Kind;
use crate::paths::expand_pattern;
use crate::pattern::{Built, GlobPattern, ShellPattern, split_negation};
use crate::policy::{Policy, RuleGroup};

/// Warn for every pattern of a later list that the list before it covers.
pub(super) fn by_an_earlier_list(policy: &Policy, out: &mut Vec<Warning>) {
    let deny = (Section::Deny, "deny", policy.deny.as_slice());
    let allow = (Section::Allow, "allow", policy.allow.as_slice());
    let review = (Section::Review, "review", policy.review.as_slice());
    let defer = (Section::Defer, "defer", policy.defer.as_slice());
    shadowed(policy, review, allow, out);
    shadowed(policy, defer, allow, out);
    shadowed(policy, allow, deny, out);
}

type List<'p> = (Section, &'static str, &'p [RuleGroup]);

/// Warn for every pattern in `later` that a pattern in `earlier` (evaluated
/// first) fully covers: one of the same kind, or a `net` pattern for a `fetch`
/// one (`net` lists match fetches too; a `fetch` pattern never covers a `net`
/// one). Lists with `!` exclusions are never assumed to cover anything.
fn shadowed(policy: &Policy, later: List<'_>, earlier: List<'_>, out: &mut Vec<Warning>) {
    let (section, later_name, groups) = later;
    let (earlier_section, earlier_name, earlier) = earlier;
    for group in groups {
        for kind in Kind::ALL {
            for pattern in group.patterns(kind) {
                let hit = earlier.iter().find_map(|e| {
                    kind.rule_kinds().iter().find_map(|by_kind| {
                        let list = e.patterns(*by_kind);
                        if list.iter().any(|p| p.starts_with('!')) {
                            return None;
                        }
                        list.iter().find_map(|by| {
                            let whole = if kind == Kind::Mcp {
                                mcp_covers(
                                    (by, crosses(policy, earlier_section, e, false)),
                                    (pattern, crosses(policy, section, group, false)),
                                )
                            } else {
                                covers(kind, by, pattern)
                            };
                            (whole || covers(kind, by, pattern)).then_some((e, *by_kind, by, whole))
                        })
                    })
                });
                let Some((by_group, by_kind, by_pattern, whole)) = hit else {
                    continue;
                };
                let (reach, what) = if whole {
                    ("unreachable", "everything")
                } else {
                    ("reached only by tool names with a `/`", "every other name")
                };
                out.push(Warning {
                    rule: group.id.clone(),
                    message: format!(
                        "{later_name} {kind} pattern `{pattern}` is {reach}: {earlier_name} rule \
                         `{}` {by_kind} pattern `{by_pattern}` matches {what} it matches and \
                         {earlier_name} is evaluated first",
                        by_group.id
                    ),
                });
            }
        }
    }
}

/// A positive pattern that an exclusion of the same list fully covers matches
/// nothing: exclusions apply whatever their place in the list.
pub(super) fn by_an_exclusion(
    policy: &Policy,
    section: Section,
    group: &RuleGroup,
    out: &mut Vec<Warning>,
) {
    let removes = |kind: Kind, by: &str, target: &str| {
        if kind == Kind::Mcp {
            let of = |negated| crosses(policy, section, group, negated);
            mcp_covers((by, of(true)), (target, of(false)))
        } else {
            covers(kind, by, target)
        }
    };
    for kind in Kind::ALL {
        let list = group.patterns(kind);
        for target in list.iter().filter(|p| !p.starts_with('!')) {
            let by = list.iter().find(|p| {
                let (negated, body) = split_negation(p);
                negated && removes(kind, body, target)
            });
            if let Some(by) = by {
                out.push(Warning {
                    rule: group.id.clone(),
                    message: format!(
                        "{kind} pattern `{target}` is unreachable: exclusion `{by}` in the same \
                         list removes everything it matches, wherever it is placed"
                    ),
                });
            }
        }
    }
}

/// Whether an `mcp` pattern of `group` matches `/` with its wildcards, as the
/// engine compiles it.
fn crosses(policy: &Policy, section: Section, group: &RuleGroup, negated: bool) -> bool {
    let default = policy.defaults.for_kind(Kind::Mcp).0;
    section.crosses(negated, !group.when.is_empty(), default)
}

/// [`covers`] for two `mcp` patterns, each with whether it matches `/`.
fn mcp_covers(by: (&str, bool), target: (&str, bool)) -> bool {
    let of = |(raw, crosses): (&str, bool)| {
        let raw = expand_pattern(raw, HOME, Some(PROJECT))?;
        GlobPattern::compile_with(&raw, false, crosses, &mut Built::default()).ok()
    };
    matches!((of(by), of(target)), (Some(by), Some(target)) if by.covers(&target))
}

/// Does pattern `by` of a `kind` list match everything pattern `target` matches?
/// `~` and `${project}` stand for the same place on both sides. Conservative:
/// `false` whenever it cannot be shown from the two patterns' text, and for an
/// exclusion (`!…`) on either side; compare two exclusions without their `!`.
/// Two `mcp` patterns are compared as patterns of one list: whether a wildcard
/// matches `/` depends on the list (docs/POLICY.md §2).
#[must_use]
pub fn covers(kind: Kind, by: &str, target: &str) -> bool {
    if kind == Kind::Shell {
        match (ShellPattern::compile(by), ShellPattern::compile(target)) {
            (Ok(by), Ok(target)) => by.covers(&target),
            _ => false,
        }
    } else {
        matches!((glob(by), glob(target)), (Some(by), Some(target)) if by.covers(&target))
    }
}

#[cfg(test)]
mod tests {
    use crate::Policy;

    fn warn(yaml: &str) -> Vec<String> {
        super::super::warnings(&Policy::parse(yaml).unwrap())
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// The warnings say what the engine does with a tool name with a `/`.
    #[test]
    fn mcp_patterns_are_compared_as_each_list_reads_them() {
        let deny = "deny:\n  - id: d\n    mcp: ['mcp__s__*']\n";
        let w = warn(&format!(
            "version: 1\n{deny}allow:\n  - id: a\n    mcp: ['mcp__s__a/b', 'mcp__s__*']\n"
        ));
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w.iter().all(|w| w.contains("is unreachable")), "{w:?}");

        let lists = "allow:\n  - id: a\n    mcp: ['mcp__s__*']\n\
                     review:\n  - id: r\n    mcp: ['mcp__s__*', 'mcp__s__x']\n";
        let w = warn(&format!("version: 1\n{lists}"));
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(
            w[0].contains("reached only by tool names with a `/`"),
            "{w:?}"
        );
        assert!(w[1].contains("`mcp__s__x` is unreachable"), "{w:?}");
        let w = warn(&format!("version: 1\ndefaults: deny\n{lists}"));
        assert!(w.iter().all(|w| w.contains("is unreachable")), "{w:?}");

        let w = warn("version: 1\ndeny:\n  - id: d\n    mcp: ['mcp__s__*', '!mcp__s__*']\n");
        assert_eq!(w, Vec::<String>::new());
        let w = warn("version: 1\nallow:\n  - id: a\n    mcp: ['mcp__s__*', '!mcp__s__*']\n");
        assert_eq!(w.len(), 1, "{w:?}");
    }
}
