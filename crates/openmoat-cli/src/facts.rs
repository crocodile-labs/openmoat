//! The facts this binary is the source of (ADR-160): `spec/facts/cli.json`,
//! every command path and its flags, walked from the clap grammar, and
//! `spec/facts/release.json`, the version and its `CHANGELOG.md` date; and
//! the default Cloud API checked against `spec/facts/brand.json`.
//!
//! Regenerate with `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat --bin openmoat facts`.

use std::path::{Path, PathBuf};

use clap::CommandFactory as _;
use serde_json::{Value, json};

use crate::cli::Cli;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Write `value` to `spec/facts/<name>` under `OPENMOAT_WRITE_FACTS`, then
/// fail unless the committed file is exactly it.
fn write_or_check(name: &str, value: &Value) {
    let path = root().join("spec/facts").join(name);
    let mut text = serde_json::to_string_pretty(value).unwrap();
    text.push('\n');
    if std::env::var_os("OPENMOAT_WRITE_FACTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == text,
        "spec/facts/{name} differs from its source; regenerate it with \
         OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat --bin openmoat facts"
    );
}

/// `command` and every subcommand under it, depth first, as one entry each.
fn walk(command: &clap::Command, path: &[&str], out: &mut Vec<Value>) {
    let mut here: Vec<&str> = path.to_vec();
    here.push(command.get_name());
    let mut flags: Vec<String> = Vec::new();
    let mut positionals: Vec<String> = Vec::new();
    for arg in command.get_arguments() {
        if arg.is_positional() {
            positionals.push(arg.get_id().to_string());
            continue;
        }
        flags.extend(
            arg.get_long_and_visible_aliases()
                .into_iter()
                .flatten()
                .map(|l| format!("--{l}")),
        );
        flags.extend(
            arg.get_all_aliases()
                .into_iter()
                .flatten()
                .map(|l| format!("--{l}")),
        );
        flags.extend(
            arg.get_short_and_visible_aliases()
                .into_iter()
                .flatten()
                .map(|s| format!("-{s}")),
        );
    }
    flags.sort();
    flags.dedup();
    out.push(json!({
        "path": here.join(" "),
        "hidden": command.is_hide_set(),
        "aliases": command.get_all_aliases().collect::<Vec<_>>(),
        "flags": flags,
        "positionals": positionals,
    }));
    for sub in command.get_subcommands() {
        walk(sub, &here, out);
    }
}

fn cli_document() -> Value {
    let mut command = Cli::command();
    command.build();
    let mut commands = Vec::new();
    walk(&command, &[], &mut commands);
    json!({
        "$comment": "Generated from the clap grammar by `OPENMOAT_WRITE_FACTS=1 cargo test -p \
                     openmoat --bin openmoat facts`; do not edit (ADR-160). One entry per \
                     command path; `moat` runs the same commands.",
        "commands": commands,
    })
}

/// The date `CHANGELOG.md` gives the release `version`, if it names it.
fn release_date(changelog: &str, version: &str) -> Option<String> {
    let heading = format!("## [{version}] - ");
    changelog
        .lines()
        .find_map(|line| line.strip_prefix(&heading))
        .map(|date| date.trim().to_owned())
}

fn release_document() -> Value {
    let version = env!("CARGO_PKG_VERSION");
    let changelog = std::fs::read_to_string(root().join("CHANGELOG.md")).unwrap();
    json!({
        "$comment": "Generated from [workspace.package] version and its CHANGELOG.md heading by \
                     `OPENMOAT_WRITE_FACTS=1 cargo test -p openmoat --bin openmoat facts`; do \
                     not edit (ADR-160). check-versions.py checks the version too.",
        "version": version,
        "date": release_date(&changelog, version),
    })
}

#[test]
fn facts_cli_json_is_the_grammar() {
    write_or_check("cli.json", &cli_document());
}

#[test]
fn facts_release_json_is_the_version() {
    let doc = release_document();
    assert!(
        doc["date"].is_string(),
        "CHANGELOG.md names no date for this version"
    );
    write_or_check("release.json", &doc);
}

#[test]
fn facts_cli_walk_finds_nested_commands_and_flags() {
    let doc = cli_document();
    let commands = doc["commands"].as_array().unwrap();
    let find = |path: &str| commands.iter().find(|c| c["path"] == path).cloned();
    let root = find("openmoat").unwrap();
    assert!(
        root["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "--version")
    );
    let enrol = find("openmoat cloud enrol").unwrap();
    assert!(
        enrol["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "--api")
    );
    assert!(
        find("openmoat doctor").unwrap()["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "--accept")
    );
}

#[test]
fn facts_release_date_reads_the_heading() {
    let text = "## [Unreleased]\n\n## [1.2.3] - 2026-01-02\n## [1.2.2] - 2025-12-01\n";
    assert_eq!(release_date(text, "1.2.3").as_deref(), Some("2026-01-02"));
    assert_eq!(release_date(text, "9.9.9"), None);
}

#[test]
fn facts_default_api_is_the_brand_s() {
    let text = std::fs::read_to_string(root().join("spec/facts/brand.json")).unwrap();
    let brand: Value = serde_json::from_str(&text).unwrap();
    let api = brand["domains"]["api"].as_str().unwrap();
    assert_eq!(
        crate::cloud::DEFAULT_API,
        format!("https://{api}"),
        "cloud::DEFAULT_API and spec/facts/brand.json's domains.api differ"
    );
}
