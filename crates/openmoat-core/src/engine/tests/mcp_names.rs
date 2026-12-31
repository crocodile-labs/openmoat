//! An MCP server chooses its tools' names, so a `/` in one is a character
//! like any other: it takes no tool out of a rule that holds it, and brings
//! none into a rule that lets it through.

use super::*;
use crate::{Arguments, CompiledPolicy};

/// The verdict of the MCP tool `name` under `rules`, where `default` decides
/// what no rule matches.
fn verdict(default: &str, rules: &str, name: &str) -> Verdict {
    let p = policy(&format!("version: 1\ndefaults: {default}\n{rules}"));
    evaluate(&p, &ctx(), &Action::mcp(name)).unwrap().verdict
}

fn list(list: &str, patterns: &str) -> String {
    format!("{list}:\n  - id: r\n    mcp: [{patterns}]\n")
}

/// Plain and excluded patterns, in lists that hold and in the allow list.
#[test]
fn a_slash_never_loosens_a_rule() {
    let plain = "'mcp__s__*', 'mcp__t__?'";
    for (rules, held) in [
        (list("deny", plain), Verdict::Deny),
        (list("review", plain), Verdict::Review),
    ] {
        for name in ["mcp__s__run", "mcp__s__a/b", "mcp__s__/", "mcp__t__/"] {
            assert_eq!(verdict("allow", &rules, name), held, "{name}");
        }
        assert_eq!(verdict("allow", &rules, "mcp__other__a/b"), Verdict::Allow);
    }
    let allow = list("allow", plain);
    assert_eq!(verdict("review", &allow, "mcp__s__run"), Verdict::Allow);
    for name in ["mcp__s__a/b", "mcp__t__/"] {
        assert_eq!(verdict("review", &allow, name), Verdict::Review, "{name}");
    }
    // An exception to a rule that holds lets through no more than it did …
    for (kind, held) in [("deny", Verdict::Deny), ("review", Verdict::Review)] {
        let rules = list(kind, "'mcp__s__*', '!mcp__s__get_*'");
        assert_eq!(verdict("allow", &rules, "mcp__s__get_x"), Verdict::Allow);
        assert_eq!(verdict("allow", &rules, "mcp__s__get_x/drop"), held);
    }
    // … and one to an allow rule takes out what a `/` is in too.
    let rules = list("allow", "'mcp__s__**/x', 'mcp__s__del/x', '!mcp__s__d*'");
    assert_eq!(verdict("review", &rules, "mcp__s__del/x"), Verdict::Review);
}

/// Where no rule means a stricter verdict than the rule's, matching more
/// would loosen: `review` under a `deny` default, `defer` under `review`.
#[test]
fn a_rule_below_the_default_matches_no_more_than_before() {
    for (kind, default, held) in [
        ("review", "deny", Verdict::Deny),
        ("defer", "deny", Verdict::Deny),
        ("defer", "review", Verdict::Review),
    ] {
        let rules = list(kind, "'mcp__s__*'");
        assert_eq!(verdict(default, &rules, "mcp__s__a/b"), held, "{kind}");
        assert!(verdict(default, &rules, "mcp__s__a") < held, "{kind}");
    }
    let defer = list("defer", "'mcp__s__*'");
    assert_eq!(verdict("allow", &defer, "mcp__s__a/b"), Verdict::Defer);
}

/// A repository's review and a group with `when` conditions only add to a
/// decision, so they match whatever the default.
#[test]
fn repository_and_conditional_rules_hold_a_slash_too() {
    let mut p = policy("version: 1\ndefaults: allow\n");
    p.repo_review = policy(&format!("version: 1\n{}", list("review", "'mcp__s__*'"))).review;
    let action = Action::mcp("mcp__s__a/b");
    let decided = |p: &Policy| evaluate(p, &ctx(), &action).unwrap().verdict;
    assert_eq!(decided(&p), Verdict::Review);

    for (kind, default, held) in [
        ("deny", "allow", Verdict::Deny),
        ("review", "allow", Verdict::Review),
        ("review", "deny", Verdict::Deny),
    ] {
        let when = "    when:\n      - { arg: to, in: ['x@example.com'] }\n";
        let rules = list(kind, "'mcp__s__*'");
        let p = policy(&format!("version: 1\ndefaults: {default}\n{rules}{when}"));
        let compiled = CompiledPolicy::compile(&p, &ctx()).unwrap();
        let mut args = Arguments::new();
        args.push(&["to"], "x@example.com");
        let decision = compiled.decide(&action);
        let with = compiled.with_arguments(
            decision,
            &action,
            &crate::NoResolver,
            &args,
            &crate::InjectedMap::default(),
        );
        assert_eq!(with.verdict, held, "{kind} {default}");
    }
}

/// Only `mcp` patterns: a path's, a host's and a variable's wildcards stop
/// at `/` as before.
#[test]
fn other_kinds_keep_their_components() {
    let p = policy(
        "version: 1\ndefaults: allow\ndeny:\n  - id: d\n    fs.read: ['/data/*']\n    \
         env.read: ['A*']\n",
    );
    let decide = |atom| {
        let compiled = CompiledPolicy::compile(&p, &ctx()).unwrap();
        compiled.evaluate_atomic(&atom).unwrap().verdict
    };
    let read = |path: &str| AtomicAction::FsRead {
        path: path.to_owned(),
    };
    assert_eq!(decide(read("/data/a")), Verdict::Deny);
    assert_eq!(decide(read("/data/a/b")), Verdict::Allow);
    let env = |name: &str| AtomicAction::EnvRead {
        name: name.to_owned(),
    };
    assert_eq!(decide(env("AB")), Verdict::Deny);
    assert_eq!(decide(env("A/B")), Verdict::Allow);
}
