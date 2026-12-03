//! The protocol crate's boundary (ADR-151 §3, ADR-152 decision 2): a server
//! in any language, and Crocodile Labs' own, builds on this crate alone, so
//! it depends on nothing that reads files, opens connections or decides
//! calls beyond the pure core, and never on the CLI or the audit store.

use std::fs;
use std::path::Path;

/// The only crates `[dependencies]` may name.
const ALLOWED: &[&str] = &[
    "openmoat-core",
    "ring",
    "serde",
    "serde_json",
    "thiserror",
    "schemars",
];

/// Crates of this workspace the protocol must never depend on.
const NEVER: &[&str] = &[
    "openmoat",
    "openmoat-cli",
    "openmoat-audit",
    "openmoat-proxy",
    "openmoat-hosts",
    "openmoat-sdk",
];

fn section<'a>(toml: &'a str, header: &str) -> Vec<&'a str> {
    toml.lines()
        .skip_while(|l| l.trim() != header)
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with('['))
        .filter_map(|l| {
            let l = l.trim();
            (!l.is_empty() && !l.starts_with('#'))
                .then(|| l.split(['=', '.']).next().unwrap_or("").trim())
        })
        .collect()
}

#[test]
fn the_protocol_depends_only_on_what_its_messages_need() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let toml = fs::read_to_string(manifest).unwrap();
    let dependencies = section(&toml, "[dependencies]");
    assert!(dependencies.contains(&"serde"), "the section was not found");
    for name in dependencies {
        assert!(
            ALLOWED.contains(&name),
            "openmoat-protocol gained dependency `{name}`; it depends only on {ALLOWED:?}"
        );
        assert!(
            !NEVER.contains(&name),
            "openmoat-protocol depends on `{name}`"
        );
    }
}

#[test]
fn the_sources_do_no_io_and_name_no_other_workspace_crate() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            // The tests read the committed schemas and examples.
            if path.components().any(|c| c.as_os_str() == "tests")
                || path.file_name().is_some_and(|n| n == "tests.rs")
            {
                continue;
            }
            // Code only: a doc comment may name what the crate stays apart from.
            let text: String = fs::read_to_string(&path)
                .unwrap()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            for banned in [
                "std::fs",
                "std::net",
                "std::process",
                "std::env",
                "openmoat_cli",
                "openmoat_audit",
                "openmoat_proxy",
            ] {
                if text.contains(banned) {
                    found.push(format!("{}: {banned}", path.display()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
