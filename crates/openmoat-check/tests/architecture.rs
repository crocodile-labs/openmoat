//! The check library's boundary (ADR-165 §4): OpenMoat Cloud links it beside
//! its own database, so it depends on no SQLite (openmoat-audit's), no CLI,
//! and starts no process, opens no connection and reads no environment. It
//! reads the files of a tree it is pointed at, and nothing else.

use std::fs;
use std::path::Path;

/// The only crates `[dependencies]` may name.
const ALLOWED: &[&str] = &[
    "openmoat-core",
    "openmoat-hosts",
    "regex",
    "serde_json",
    "thiserror",
];

/// Crates of this workspace, and others, the library must never depend on.
const NEVER: &[&str] = &[
    "openmoat",
    "openmoat-cli",
    "openmoat-audit",
    "openmoat-proxy",
    "openmoat-api",
    "rusqlite",
];

/// What the sources' code may not name.
const BANNED: &[&str] = &[
    "std::net",
    "std::process",
    "std::env",
    "openmoat_cli",
    "openmoat_audit",
    "openmoat_proxy",
    "openmoat_api",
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
fn the_library_depends_only_on_what_its_checks_need() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let toml = fs::read_to_string(manifest).unwrap();
    let dependencies = section(&toml, "[dependencies]");
    assert!(dependencies.contains(&"regex"), "the section was not found");
    for name in dependencies {
        assert!(
            ALLOWED.contains(&name) && !NEVER.contains(&name),
            "openmoat-check gained dependency `{name}`; it depends only on {ALLOWED:?}"
        );
    }
}

#[test]
fn the_sources_start_no_process_and_name_no_cli_or_store() {
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            // Code only: a doc comment may name what the crate stays apart from.
            let text: String = fs::read_to_string(&path)
                .unwrap()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            found.extend(
                BANNED
                    .iter()
                    .filter(|banned| text.contains(*banned))
                    .map(|banned| format!("{}: {banned}", path.display())),
            );
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
