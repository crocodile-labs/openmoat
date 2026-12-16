//! `spec/facts/rules.json`: every rule id a person can meet, for every other
//! reader (the console, the site's rule pages, the docs checks, OpenMoat
//! Cloud), generated from the real default policy loaded through the core
//! (its rule groups and its `defaults:`), the built-in rules and `policy
//! check-diff`'s checks (ADR-160).
//!
//! Regenerate with `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-core --test facts`.

use std::path::Path;

use openmoat_core::diffscan::{self, Level};
use openmoat_core::repo_posture;
use openmoat_core::rule_id::{self, BUILTIN_RULES};
use openmoat_core::{DEFAULT_POLICY, Defaults, Policy, RuleGroup, Verdict};
use serde_json::{Value, json};

fn policy_rules(verdict: &str, groups: &[RuleGroup]) -> Vec<Value> {
    groups
        .iter()
        .map(|g| {
            json!({
                "id": g.id,
                "group": "policy",
                "verdict": verdict,
                "title": g.title,
                "why": g.why,
                "reason": g.reason,
                "fix": null,
            })
        })
        .collect()
}

fn document() -> Value {
    let policy = Policy::parse(DEFAULT_POLICY).unwrap();
    let mut rules = Vec::new();
    rules.extend(policy_rules("deny", &policy.deny));
    rules.extend(policy_rules("allow", &policy.allow));
    rules.extend(policy_rules("review", &policy.review));
    rules.extend(policy_rules("defer", &policy.defer));
    let defaults: Vec<(String, Verdict)> = match &policy.defaults {
        Defaults::All(v) => vec![("*".to_owned(), *v)],
        Defaults::PerKind(map) => map.iter().map(|(k, v)| (k.clone(), *v)).collect(),
    };
    for (kind, verdict) in defaults {
        let id = if kind == "*" {
            rule_id::DEFAULT.to_owned()
        } else {
            format!("{}{kind}", rule_id::DEFAULT_PREFIX)
        };
        rules.push(json!({
            "id": id,
            "group": "default",
            "verdict": verdict,
            "title": null,
            "why": null,
            "reason": null,
            "fix": null,
        }));
    }
    for rule in BUILTIN_RULES {
        rules.push(json!({
            "id": rule.id,
            "group": "builtin",
            "verdict": null,
            "title": rule.words.map(|w| w.title),
            "why": rule.words.map(|w| w.why),
            "reason": null,
            "fix": null,
        }));
    }
    for rule in diffscan::RULES {
        let verdict = match rule.level {
            Level::Off => "off",
            Level::Review => "review",
            Level::Deny => "deny",
        };
        rules.push(json!({
            "id": rule.id,
            "group": "check-diff",
            "verdict": verdict,
            "title": rule.summary,
            "why": null,
            "reason": null,
            "fix": null,
        }));
    }
    for rule in repo_posture::RULES {
        rules.push(json!({
            "id": rule.id,
            "group": "check-repo",
            "verdict": rule.level,
            "title": rule.summary,
            "why": null,
            "reason": null,
            "fix": rule.fix,
        }));
    }
    json!({
        "$comment": "Generated from the default policy (loaded through openmoat-core), the \
                     built-in rule ids, policy check-diff's and policy check-repo's checks by \
                     `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-core --test facts`; do not \
                     edit (ADR-160). group: policy (default-v1.yaml; verdict is its list), \
                     default (no rule matched: `defaults:` per kind), builtin (decided by \
                     OpenMoat's own code), check-diff (the merge check), check-repo (a repository's \
                     posture; `fix` says how to fix what a rule finds).",
        "rules": rules,
    })
}

#[test]
fn the_committed_rules_facts_are_generated_from_the_policy() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/facts/rules.json");
    let mut text = serde_json::to_string_pretty(&document()).unwrap();
    text.push('\n');
    if std::env::var_os("OPENMOAT_WRITE_FACTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == text,
        "spec/facts/rules.json differs from the policy; regenerate it with \
         OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-core --test facts"
    );
}

#[test]
fn every_policy_rule_is_listed_once_per_list() {
    let doc = document();
    let rules = doc["rules"].as_array().unwrap();
    let policy = Policy::parse(DEFAULT_POLICY).unwrap();
    let groups = policy.deny.len() + policy.allow.len() + policy.review.len() + policy.defer.len();
    let listed = rules.iter().filter(|r| r["group"] == "policy").count();
    assert_eq!(listed, groups);
    assert!(
        rules
            .iter()
            .all(|r| r["id"].as_str().is_some_and(|id| !id.is_empty()))
    );
}
