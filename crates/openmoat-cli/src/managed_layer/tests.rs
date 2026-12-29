use openmoat_core::RequiredLevel;
use openmoat_hosts::Host;
use serde_json::{Value, json};

use super::*;
use crate::integrity::sha256_hex;

const RULES: &str = "version: 1\n\
    deny:\n  - id: no-publish\n    shell: ['npm publish*']\n\
    review:\n  - id: infra\n    shell: ['terraform apply*']\n";

/// The layer's file holding `rules`, as JSON a test can damage.
fn file(rules: &str) -> Value {
    let manifest = format!(
        "format: openmoat-team-bundle-v1\nname: acme\nserial: 7\n\
         policy: {{ path: policy.yaml, sha256: {} }}\n\
         settings:\n  sandbox.strict: true\n",
        sha256_hex(rules.as_bytes()),
    );
    json!({
        "version": 1, "signer": "security@acme.example ssh-ed25519 AAAA",
        "manifest": manifest, "signature": "", "files": { "policy": rules },
        "installed_at_ms": 1,
    })
}

fn parse(file: &Value) -> Result<Layer> {
    Layer::parse(file.to_string().as_bytes())
}

/// A state directory with `policy` as the person's, that read the layer
/// `rules` (or none) with its lock.
fn home(policy: &str, rules: Option<&str>) -> (tempfile::TempDir, Home) {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    std::fs::write(home.policy_path(), policy).unwrap();
    let found = Arc::new(rules.map(|rules| parse(&file(rules)).unwrap()));
    let home = home.keeping(home.kept().with_managed_layer(found));
    (dir, home)
}

#[test]
fn a_file_that_is_not_whole_is_refused() {
    let whole = file(RULES);
    assert_eq!(parse(&whole).unwrap().manifest.serial, 7);

    let changed = |change: &dyn Fn(&mut Value)| {
        let mut file = whole.clone();
        change(&mut file);
        format!("{:#}", parse(&file).unwrap_err())
    };
    let newer = changed(&|f| {
        f["version"] = json!(2);
        f["later"] = json!(true);
    });
    assert!(newer.contains("update OpenMoat"), "{newer}");
    let edited = changed(&|f| f["files"]["policy"] = json!("version: 1\n"));
    assert!(edited.contains("does not match the digest"), "{edited}");
    let more = changed(&|f| f["files"]["other"] = json!(RULES));
    assert!(more.contains("does not hold the rule files"), "{more}");
    let renamed = changed(&|f| f["files"] = json!({ "other": RULES }));
    assert!(renamed.contains("`policy` is missing"), "{renamed}");
    let unknown = changed(&|f| f["later"] = json!(true));
    assert!(unknown.contains("damaged"), "{unknown}");
    let manifest = changed(&|f| f["manifest"] = json!("name: acme"));
    assert!(manifest.contains("manifest"), "{manifest}");

    let text = whole.to_string();
    for cut in ["", &text[..text.len() / 2]] {
        assert!(Layer::parse(cut.as_bytes()).is_err());
    }
    let allows = "version: 1\nallow:\n  - id: all\n    shell: ['*']\n";
    let error = format!("{:#}", parse(&file(allows)).unwrap_err());
    assert!(error.contains("only narrows"), "{error}");
}

/// The rules of a layer read with the lock are the ones merged, whatever is
/// at its place by then, and "none there" is an answer like any other.
#[test]
fn a_change_after_the_check_is_not_used() {
    let (_dir, with) = home("version: 1\n", Some(RULES));
    let policy = with.load_policy().unwrap();
    let ids: Vec<&str> = policy.deny.iter().map(|g| g.id.as_str()).collect();
    // Its folder is held where the layer has one: not on Windows yet.
    let held = path().map(|_| "kernel-self");
    let expected: Vec<&str> = std::iter::once("managed:acme:policy:no-publish")
        .chain(held)
        .collect();
    assert_eq!(ids, expected);
    assert_eq!(policy.repo_review[0].id, "managed:acme:policy:infra");
    assert!(policy.sandbox_strict());
    assert_eq!(
        crate::team::strict_by(&with),
        RequiredBy::Pack("managed:acme".into())
    );

    let (_dir, without) = home("version: 1\n", None);
    let own = crate::context::load_policy(&without.policy_path()).unwrap();
    assert_eq!(without.load_policy().unwrap(), own);
    assert_eq!(crate::team::strict_by(&without), RequiredBy::Policy);
}

#[test]
fn a_personal_policy_cannot_lower_the_required_level() {
    let host = Host::ALL[0].id();
    let own = format!(
        "version: 1\nrequire:\n  protection: hook-only\n  agents: {{ {host}: hook-only }}\n"
    );
    let layer = "version: 1\nrequire:\n  protection: openmoat-run\n";
    let (_dir, home) = home(&own, Some(layer));
    let policy = home.load_policy().unwrap();
    for agent in [Some(host), None] {
        let required = policy.required_for(agent).unwrap();
        assert_eq!(required.level, RequiredLevel::OpenmoatRun);
        assert_eq!(required.by, RequiredBy::Pack("managed:acme".into()));
    }
}
