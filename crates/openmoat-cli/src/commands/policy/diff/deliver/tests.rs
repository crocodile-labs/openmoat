//! What `check-diff --deliver` sends and when it sends nothing.

use std::path::PathBuf;

use openmoat_core::finding::Finding;
use openmoat_core::rule_id::DIFF_WIDENS;
use openmoat_protocol::repository::{RepositoryHash, RepositoryKey};

use super::{Level, REPOSITORY_KEY_ENV, TOKEN_ENV, report, target};
use crate::home::Home;

/// Derived from organisation key `0x07` * 32 and salt `0x09` * 32, as the
/// protocol crate's vector has it.
const KEY_HEX: &str = "e6ab1b3aa0f9b4d921b3bc5c6f3a187a101bc4632a0776d76bff7e8974106d0d";

fn home() -> Home {
    Home::at(PathBuf::from("/ci/.moat"))
}

fn file(share: &str) -> String {
    format!(
        "version: 1\nmachine: ci\nsinks:\n  - id: cloud\n    cloud: https://api.openmoat.example\n    \
         org: acme-labs\n    share: [{share}]\n"
    )
}

/// A made-up token, built at run time.
fn token() -> String {
    ["ci", &"Tk7".repeat(12)].join("_")
}

fn hash() -> RepositoryHash {
    let key = RepositoryKey::from_hex(KEY_HEX).unwrap();
    RepositoryHash::of_remote(&key, "git@github.com:acme/api.git").unwrap()
}

fn finding(level: Level, path: &str, rules: &[&str], line: Option<usize>) -> Finding {
    let mut finding = Finding::new(level, path, rules[0], format!("{path} reason text"));
    finding.rules = rules.iter().map(|r| (*r).to_owned()).collect();
    finding.reasons = rules.iter().map(|r| format!("why {r} fired")).collect();
    finding.line = line;
    finding
}

#[test]
fn the_report_holds_counts_and_rule_ids_and_nothing_of_a_finding() {
    let findings = [
        finding(Level::Deny, ".agent/settings.json", &["kernel-self"], None),
        finding(
            Level::Review,
            ".github/workflows/ci.yml",
            &["diff-ci-pr-target", "diff-ci-pr-target"],
            Some(11),
        ),
        finding(Level::Deny, ".moat/policy.yaml", &[DIFF_WIDENS], None),
        finding(
            Level::Review,
            "src/secret-place.rs",
            &["diff-secret", "kernel-self"],
            Some(42),
        ),
    ];
    let sha = "ab".repeat(32);
    let sent = report(&findings, hash(), &sha, 1_764_633_600_000).unwrap();
    assert_eq!((sent.deny, sent.review, sent.widens), (2, 2, 1));
    let rules: Vec<(&str, u32)> = sent
        .rules
        .iter()
        .map(|r| (r.rule.as_str(), r.count))
        .collect();
    // Sorted by id; a rule named twice on one finding counts once.
    assert_eq!(
        rules,
        [
            ("diff-ci-pr-target", 1),
            ("diff-secret", 1),
            (DIFF_WIDENS, 1),
            ("kernel-self", 2),
        ]
    );
    assert_eq!(sent.v.to_string(), "1.1");
    assert_eq!(sent.policy_sha256.as_str(), sha);

    let json = serde_json::to_value(&sent).unwrap();
    let mut keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut expected = [
        "v",
        "repository",
        "ts_ms",
        "policy_sha256",
        "deny",
        "review",
        "widens",
        "rules",
    ];
    expected.sort_unstable();
    keys.sort_unstable();
    assert_eq!(keys, expected);
    for rule in json["rules"].as_array().unwrap() {
        let mut fields: Vec<&str> = rule
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        fields.sort_unstable();
        assert_eq!(fields, ["count", "rule"]);
    }
    let text = json.to_string();
    for absent in [
        ".agent",
        "settings.json",
        "workflows",
        "secret-place",
        "reason",
        "why ",
        "\"line\"",
        "\"path\"",
    ] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
}

#[test]
fn no_findings_send_zero_counts() {
    let sent = report(&[], hash(), &"cd".repeat(32), 1).unwrap();
    assert_eq!((sent.deny, sent.review, sent.widens), (0, 0, 0));
    assert_eq!(sent.rules, Vec::new());
}

#[test]
fn a_file_that_does_not_list_check_diff_reads_no_variable_and_sends_nothing() {
    let never = |name: &str| -> Option<String> { panic!("read {name}") };
    for text in [
        file(""),
        file("sessions, usage"),
        "version: 1\nmachine: ci\nsinks:\n  - id: logs\n    otlp: https://collector.example/v1/logs\n"
            .to_owned(),
    ] {
        let error = format!("{:#}", target(&text, &home(), &never).unwrap_err());
        assert!(error.contains("`check_diff`"), "{error}");
    }
    // Not the shape of delivery.yaml: refused, nothing read.
    assert!(target("sinks: 3\n", &home(), &never).is_err());
}

#[test]
fn a_missing_or_bad_variable_is_named_and_nothing_is_sent() {
    let text = file("check_diff");
    let token = token();
    let with = |pairs: Vec<(&'static str, String)>| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        }
    };

    let error = format!("{:#}", target(&text, &home(), &with(vec![])).unwrap_err());
    assert!(error.contains(TOKEN_ENV), "{error}");

    let only_token = with(vec![(TOKEN_ENV, token.clone())]);
    let error = format!("{:#}", target(&text, &home(), &only_token).unwrap_err());
    assert!(error.contains(REPOSITORY_KEY_ENV), "{error}");

    let bad_key = format!("{}zz", &KEY_HEX[..62]);
    let wrong = with(vec![
        (TOKEN_ENV, token.clone()),
        (REPOSITORY_KEY_ENV, bad_key.clone()),
    ]);
    let error = format!("{:#}", target(&text, &home(), &wrong).unwrap_err());
    assert!(error.contains(REPOSITORY_KEY_ENV), "{error}");
    assert!(
        !error.contains(&bad_key),
        "the key is never repeated: {error}"
    );

    let spaced = with(vec![
        (TOKEN_ENV, "two words".to_owned()),
        (REPOSITORY_KEY_ENV, KEY_HEX.to_owned()),
    ]);
    let error = format!("{:#}", target(&text, &home(), &spaced).unwrap_err());
    assert!(error.contains(TOKEN_ENV), "{error}");

    let both = with(vec![
        (TOKEN_ENV, format!(" {token}\n")),
        (REPOSITORY_KEY_ENV, KEY_HEX.to_owned()),
    ]);
    let ready = target(&text, &home(), &both).unwrap();
    assert_eq!(ready.api.host, "api.openmoat.example");
    assert_eq!(ready.token.as_str(), token);
    let shown = format!("{ready:?}");
    assert!(
        !shown.contains(&token) && !shown.contains(KEY_HEX),
        "{shown}"
    );
}

#[test]
fn two_sinks_listing_check_diff_are_refused() {
    let text = format!(
        "{}  - id: other\n    cloud: https://cloud.example\n    org: acme-labs\n    \
         share: [check_diff]\n",
        file("check_diff")
    );
    let never = |name: &str| -> Option<String> { panic!("read {name}") };
    let error = format!("{:#}", target(&text, &home(), &never).unwrap_err());
    assert!(error.contains("more than one"), "{error}");
}
