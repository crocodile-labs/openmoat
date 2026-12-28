//! `spec/facts/hosts.json`, the supported agents for every other reader (the
//! console, the site, the docs checks, OpenMoat Cloud), generated from the
//! host specs (ADR-160); and the rule page of the block message checked
//! against `spec/facts/brand.json`.
//!
//! Regenerate with `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-hosts --test facts`.

use std::path::{Path, PathBuf};

use openmoat_hosts::{Host, RULE_PAGE};
use serde_json::{Value, json};

fn facts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/facts")
}

/// The agents in the order the docs list them: those with a hook to install,
/// then those that only speak another's format.
fn hosts() -> Vec<Host> {
    let rest = Host::EVERY.into_iter().filter(|h| !Host::ALL.contains(h));
    Host::ALL.into_iter().chain(rest).collect()
}

fn document() -> Value {
    let agents: Vec<Value> = hosts()
        .into_iter()
        .map(|host| {
            let spec = host.spec();
            json!({
                "id": spec.id,
                "name": spec.display_name,
                "installable": spec.install.is_some(),
                "speaks": spec.speaks.map(Host::id),
                "own_sandbox": spec.sandbox.is_some(),
                "protection": spec.docs.protection,
                // What the person does in the agent itself before it runs a new or changed
                // hook (`null`: the agent runs it at once). The console shows it as the fix
                // for a hook the agent does not trust yet.
                "trust_step": spec.install.as_ref().and_then(|i| i.trust_step),
            })
        })
        .collect();
    json!({
        "$comment": "Generated from the host specs (Host::ALL, Host::EVERY, HostSpec) by \
                     `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-hosts --test facts`; \
                     do not edit (ADR-160). count: the supported agents, those with a hook \
                     to install.",
        "count": Host::ALL.len(),
        "agents": agents,
    })
}

#[test]
fn the_committed_hosts_facts_are_generated_from_the_specs() {
    let path = facts_dir().join("hosts.json");
    let mut text = serde_json::to_string_pretty(&document()).unwrap();
    text.push('\n');
    if std::env::var_os("OPENMOAT_WRITE_FACTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == text,
        "spec/facts/hosts.json differs from the host specs; regenerate it with \
         OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat-hosts --test facts"
    );
}

#[test]
fn the_count_is_the_installable_agents() {
    let doc = document();
    let agents = doc["agents"].as_array().unwrap();
    let installable = agents.iter().filter(|a| a["installable"] == true).count();
    assert_eq!(doc["count"], installable);
    assert_eq!(agents.len(), Host::EVERY.len());
}

#[test]
fn the_rule_page_is_the_brand_s() {
    let text = std::fs::read_to_string(facts_dir().join("brand.json")).unwrap();
    let brand: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        brand["urls"]["rule_page"], RULE_PAGE,
        "openmoat-hosts' RULE_PAGE and spec/facts/brand.json's urls.rule_page differ"
    );
}
