//! The frozen corpus under `spec/protocol/compat/` (ADR-158): every message
//! an earlier protocol version defined, kept byte for byte. Today's types
//! must still read each one and today's schemas accept it, so a change that
//! would refuse what an older machine sends fails here, not in Cloud. Each
//! file's SHA-256 is in `compat/MANIFEST`, so the corpus can only grow.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::examples::through_type;
use super::schemas::schema;
use super::validator::Validator;
use crate::version::Version;

fn compat_dir() -> PathBuf {
    super::spec_dir().join("../compat")
}

fn sha256(bytes: &[u8]) -> String {
    crate::shaped::hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

/// `MANIFEST`'s entries: path under `compat/` → SHA-256.
fn manifest(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (sum, path) = line
            .split_once("  ")
            .ok_or_else(|| format!("not `<sha256>  <path>`: {line}"))?;
        if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("not a SHA-256: {line}"));
        }
        if out
            .insert(path.to_owned(), sum.to_ascii_lowercase())
            .is_some()
        {
            return Err(format!("listed twice: {path}"));
        }
    }
    Ok(out)
}

/// Every file under the version folders of `dir`, as `v1.0/name.json`.
fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for version in fs::read_dir(dir).unwrap() {
        let version = version.unwrap();
        if !version.file_type().unwrap().is_dir() {
            continue;
        }
        let folder = version.file_name().to_string_lossy().into_owned();
        for file in fs::read_dir(version.path()).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            out.push(format!("{folder}/{name}"));
        }
    }
    out.sort();
    out
}

#[test]
fn every_frozen_file_is_in_the_manifest_unchanged() {
    let dir = compat_dir();
    let listed = manifest(&fs::read_to_string(dir.join("MANIFEST")).unwrap()).unwrap();
    let present = files(&dir);
    let mut problems = Vec::new();
    for (path, sum) in &listed {
        match fs::read(dir.join(path)) {
            Ok(bytes) if sha256(&bytes) == *sum => {}
            Ok(_) => problems.push(format!("{path}: changed; a frozen file is never edited")),
            Err(_) => problems.push(format!("{path}: removed; a frozen file is never removed")),
        }
    }
    for path in &present {
        if !listed.contains_key(path) {
            problems.push(format!("{path}: not in MANIFEST; add its SHA-256"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    for version in ["v1.0", "v1.1", "v1.2", "v1.3", "v1.4"] {
        assert!(
            present
                .iter()
                .any(|p| p.starts_with(&format!("{version}/"))),
            "the {version} corpus is gone"
        );
    }
}

#[test]
fn todays_types_and_schemas_read_every_frozen_message() {
    let dir = compat_dir();
    let mut failures = Vec::new();
    for path in files(&dir) {
        let (folder, file) = path.split_once('/').unwrap();
        let bytes = fs::read(dir.join(&path)).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        match Version::check_message(&bytes) {
            Ok(v) if format!("v{v}") == folder => {}
            Ok(v) => failures.push(format!("{path}: says version {v}, filed under {folder}")),
            Err(e) => failures.push(format!("{path}: {e}")),
        }
        let name = file.split('.').next().unwrap();
        for error in Validator::new(&schema(name)).validate(&value) {
            failures.push(format!("{path}: {error}"));
        }
        if let Err(e) = through_type(name, &value) {
            failures.push(format!("{path}: {e}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_manifest_reader_refuses_what_it_cannot_trust() {
    let sum = "a".repeat(64);
    assert!(manifest(&format!("# note\n{sum}  v1.0/x.json\n")).is_ok());
    assert!(manifest("abc  v1.0/x.json").is_err());
    assert!(manifest(&format!("{sum} v1.0/x.json")).is_err());
    assert!(manifest(&format!("{sum}  v1.0/x.json\n{sum}  v1.0/x.json")).is_err());
}
