//! The check reads `mcp` patterns as the engine matches them: a `/` in a tool
//! name (`Section::crosses`) is searched like any byte.

use super::*;

fn mcp(old: &str, new: &str) -> Report {
    compare_yaml(&format!("version: 1\n{old}"), &format!("version: 1\n{new}"))
}

/// Each change lets through a tool with a `/` in its name and no other.
#[test]
fn a_change_only_a_slash_reaches_is_a_widening() {
    let deny = "defaults: allow\ndeny:\n  - id: d\n    mcp: ['mcp__s__*'";
    let review = "defaults: allow\nreview:\n  - id: r\n    mcp: ['mcp__s__*']\n";
    let allow = "defaults: review\nallow:\n  - id: a\n    mcp: ['mcp__s__*/x', 'mcp__s__a/b'";
    for (old, new) in [
        (format!("{deny}]\n"), format!("{deny}, '!mcp__s__a/b']\n")),
        (
            review.to_owned(),
            format!("{review}allow:\n  - id: a\n    mcp: ['mcp__s__a/b']\n"),
        ),
        (format!("{allow}, '!mcp__s__a*']\n"), format!("{allow}]\n")),
    ] {
        let report = mcp(&old, &new);
        assert_eq!(outcome(&report, "mcp"), Outcome::Widens, "{old}\n{new}");
        assert!(
            report.widenings.iter().all(|w| w.case.contains('/')),
            "{:#?}",
            report.widenings
        );
    }
}

/// Changes that hold as much are still proven, and the default decides how
/// the same review pattern reads on each side.
#[test]
fn a_change_that_holds_as_much_is_proven() {
    let review = "review:\n  - id: r\n    mcp: ['mcp__s__*']\n";
    let deny = "deny:\n  - id: d\n    mcp: ['mcp__s__*']\n";
    for (was, old, now, new, want) in [
        ("allow", review, "allow", deny, Outcome::Proven),
        ("review", review, "deny", review, Outcome::Proven),
        ("deny", review, "review", review, Outcome::Widens),
        ("allow", deny, "allow", review, Outcome::Widens),
    ] {
        let of = |default, rules| format!("defaults: {default}\n{rules}");
        let report = mcp(&of(was, old), &of(now, new));
        assert_eq!(outcome(&report, "mcp"), want, "{was} {old} {now} {new}");
    }
}
