use std::collections::BTreeSet;

use super::*;
use crate::rule_id::{BUILTIN_RULES, DEFAULT_PREFIX};
use crate::{DEFAULT_POLICY, Defaults, Policy};

/// Every rule id a person meets without writing a rule: the default policy's
/// groups and defaults, OpenMoat's own rules and both checks' rules.
fn shipped_ids() -> BTreeSet<String> {
    let policy = Policy::parse(DEFAULT_POLICY).unwrap();
    let mut ids: BTreeSet<String> = [&policy.deny, &policy.allow, &policy.review, &policy.defer]
        .into_iter()
        .flatten()
        .map(|g| g.id.clone())
        .collect();
    match &policy.defaults {
        Defaults::All(_) => {
            ids.insert(DEFAULT.to_owned());
        }
        Defaults::PerKind(map) => {
            ids.extend(map.keys().map(|kind| {
                if kind == "*" {
                    DEFAULT.to_owned()
                } else {
                    format!("{DEFAULT_PREFIX}{kind}")
                }
            }));
        }
    }
    ids.extend(BUILTIN_RULES.iter().map(|r| r.id.to_owned()));
    ids.extend(crate::diffscan::RULES.iter().map(|r| r.id.to_owned()));
    ids.extend(crate::repo_posture::RULES.iter().map(|r| r.id.to_owned()));
    ids
}

/// A rule added without a reviewed severity fails here, rather than falling
/// back to its verdict's.
#[test]
fn every_shipped_rule_has_an_explicit_entry() {
    let missing: Vec<String> = shipped_ids()
        .into_iter()
        .filter(|id| meta(id).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "rules with no severity and category in rule_id/meta.rs: {missing:?}"
    );
}

/// An entry for a rule that no longer ships is a stale review.
#[test]
fn every_entry_is_a_shipped_rule() {
    let shipped = shipped_ids();
    let stale: Vec<&str> = TABLE
        .iter()
        .map(|(id, _, _)| *id)
        .filter(|id| !shipped.contains(*id))
        .collect();
    assert!(
        stale.is_empty(),
        "entries for rules that do not ship: {stale:?}"
    );
}

#[test]
fn every_entry_is_written_once() {
    let ids: Vec<&str> = TABLE.iter().map(|(id, _, _)| *id).collect();
    let unique: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "an id repeats in the table");
}

#[test]
fn the_closed_sets_serialise_as_their_lowercase_names() {
    for severity in Severity::ALL {
        let json = serde_json::to_string(&severity).unwrap();
        assert_eq!(json, format!("\"{}\"", severity.as_str()));
        assert_eq!(serde_json::from_str::<Severity>(&json).unwrap(), severity);
    }
    for category in Category::ALL {
        let json = serde_json::to_string(&category).unwrap();
        assert_eq!(json, format!("\"{}\"", category.as_str()));
        assert_eq!(serde_json::from_str::<Category>(&json).unwrap(), category);
        assert!(
            category
                .as_str()
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-')
        );
    }
    assert_eq!(
        serde_json::to_string(&Category::SupplyChain).unwrap(),
        "\"supply-chain\""
    );
}

#[test]
fn severities_order_from_info_to_critical() {
    assert!(Severity::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(Severity::ALL.iter().max(), Some(&Severity::Critical));
}

#[test]
fn every_category_is_used_by_a_shipped_rule() {
    for category in Category::ALL {
        assert!(
            TABLE.iter().any(|(_, _, c)| *c == category),
            "{} names no rule",
            category.as_str()
        );
    }
}

#[test]
fn the_reviewed_spot_checks_hold() {
    let cases = [
        (KERNEL_SELF, Severity::Critical, Category::Tampering),
        (AGENT_CREDENTIALS, Severity::Critical, Category::Credentials),
        (CANARY, Severity::Critical, Category::Credentials),
        ("data-egress", Severity::High, Category::Exfiltration),
        ("destructive", Severity::High, Category::Destruction),
        ("project-fs", Severity::Info, Category::Workspace),
        (diff::CI_UNPINNED, Severity::Low, Category::SupplyChain),
        (SESSION_START, Severity::Info, Category::Operations),
    ];
    for (id, severity, category) in cases {
        assert_eq!(meta(id), Some(Meta { severity, category }), "{id}");
    }
}

#[test]
fn a_rule_the_table_does_not_know_falls_back_to_its_verdict() {
    for (verdict, severity) in [
        (Verdict::Deny, Severity::Medium),
        (Verdict::Review, Severity::Low),
        (Verdict::Defer, Severity::Info),
        (Verdict::Allow, Severity::Info),
    ] {
        let expected = Meta {
            severity,
            category: Category::Policy,
        };
        for id in [
            "my-own-rule",
            "pack:exfil-endpoints:github-gists",
            "repo:no-curl",
            "default.fs",
        ] {
            assert_eq!(meta(id), None, "{id}");
            assert_eq!(meta_or_fallback(id, verdict), expected, "{id}");
        }
    }
    // A shipped rule keeps its entry whatever verdict a policy gives it.
    assert_eq!(
        meta_or_fallback(KERNEL_SELF, Verdict::Review).severity,
        Severity::Critical
    );
}
