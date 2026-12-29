//! `openmoat managed status --check`, and the layer in the inventory.

use std::process::{Command, Output};

use serde_json::Value;

use super::install::{Machine, new_key};
use super::*;
use crate::common::FAILED;

/// Access-list entries that let an account change a folder in ways its mode
/// bits do not show (macOS).
pub(super) const GRANTS: [&str; 3] = [
    "everyone allow add_file",
    "everyone allow delete_child",
    "everyone allow writesecurity",
];

/// Takes the entries of a folder's access list away again.
pub(super) struct Given(PathBuf);

impl Drop for Given {
    fn drop(&mut self) {
        let _ = Command::new("/bin/chmod").arg("-N").arg(&self.0).status();
    }
}

/// `folder` with `entry` in its access list; `None` where the system has no
/// such lists (on Linux a grant shows in the group bits).
pub(super) fn grant(folder: &Path, entry: &str) -> Option<Given> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let made = Command::new("/bin/chmod")
        .args(["+a", entry])
        .arg(folder)
        .status()
        .unwrap();
    assert!(made.success());
    Some(Given(folder.to_owned()))
}

fn check(m: &Machine, signer: &str, serial: &str) -> Output {
    let args = ["--signer", signer, "--serial", serial, "--format", "json"];
    let args = [&["managed", "status", "--check"][..], &args].concat();
    m.sb.moat(&args)
}

/// The names of what the check finds, for the team's key and `serial`.
fn found(m: &Machine, serial: &str) -> Vec<String> {
    let out = check(m, &team_mode::signer(&m.key), serial);
    let report: Value = crate::common::json(&out);
    let findings = report["findings"].as_array().unwrap();
    let code = if findings.is_empty() { OK } else { FAILED };
    assert_eq!(out.status.code(), Some(code), "{report}");
    let name = |finding: &Value| finding["check"].as_str().unwrap().to_owned();
    findings.iter().map(name).collect()
}

const NOTHING: [&str; 0] = [];

#[test]
fn check_reports_what_is_wrong() {
    let Some(m) = Machine::new() else { return };
    assert_eq!(found(&m, "1"), ["missing"]);
    m.installs(3, RULES);
    assert_eq!(found(&m, "3"), NOTHING);
    assert_eq!(found(&m, "1"), NOTHING);
    // Usable for whoever owns it, and for no one else.
    for (path, mode) in [
        (layer_file(&m.sb), 0o600),
        (layer_file(&m.sb).parent().unwrap().to_owned(), 0o700),
    ] {
        set_mode(&path, mode);
        assert_eq!(found(&m, "3"), ["unusable"]);
        assert!(m.installs(3, RULES).contains("was put back"));
        assert_eq!(found(&m, "3"), NOTHING);
    }
    // An update that was held back.
    assert_eq!(found(&m, "4"), ["serial"]);
    // Installed again with a key of someone else's.
    let other = team_mode::signer(&new_key(&m.sb, "other").unwrap());
    let out = check(&m, &other, "3");
    assert_eq!(out.status.code(), Some(FAILED), "{}", text(&out));
    assert!(text(&out).contains("that key did not sign it"));

    // An edit that keeps the file usable, made by root.
    let file = layer_file(&m.sb);
    let whole = fs::read_to_string(&file).unwrap();
    fs::write(&file, whole.replace("serial: 3", "serial: 8")).unwrap();
    assert_eq!(found(&m, "3"), ["signature"]);
    fs::write(&file, "{").unwrap();
    assert_eq!(found(&m, "3"), ["unusable"]);
    fs::remove_file(&file).unwrap();
    assert_eq!(found(&m, "3"), ["missing"]);
}

/// A parent others may write is reported with the layer in place, with its
/// file gone and with its folder moved away: the guard sees no layer then.
#[test]
fn check_reports_a_parent_others_may_write() {
    let Some(m) = Machine::new() else { return };
    m.installs(3, RULES);
    let file = layer_file(&m.sb);
    let folder = file.parent().unwrap();
    let away = m.above().join("moved");
    let states: [(&str, &dyn Fn()); 3] = [
        ("in place", &|| {}),
        ("no file", &|| fs::remove_file(&file).unwrap()),
        ("folder moved away", &|| fs::rename(folder, &away).unwrap()),
    ];
    for (state, reach) in states {
        reach();
        let there = file.exists();
        let missing: &[&str] = if there { &[] } else { &["missing"] };
        assert_eq!(found(&m, "3"), missing, "{state}");
        set_mode(&m.above(), 0o775);
        let first = if there { "unusable" } else { "missing" };
        assert_eq!(found(&m, "3"), [first, "writable"], "{state}");
        set_mode(&m.above(), 0o755);
        for entry in GRANTS {
            let Some(_given) = grant(&m.above(), entry) else {
                break;
            };
            // Nor are files for the signature check put there.
            let first = if there { "signature" } else { "missing" };
            assert_eq!(found(&m, "3"), [first, "writable"], "{state}: {entry}");
        }
    }
}

#[test]
fn check_needs_a_key_and_a_serial() {
    let sb = installed();
    for args in [
        &["managed", "status", "--check"][..],
        &["managed", "status", "--check", "--serial", "1"],
        &["managed", "status", "--serial", "1"],
    ] {
        assert_eq!(sb.moat(args).status.code(), Some(USAGE), "{args:?}");
    }
}

#[test]
fn the_inventory_names_the_layer() {
    let Some(m) = Machine::new() else { return };
    let inventory = |args: &[&str]| {
        let out = m.sb.moat(&[&["inventory"], args].concat());
        assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
        crate::common::json(&out)
    };
    assert_eq!(inventory(&[])["policy"]["managed"], Value::Null);
    m.installs(3, RULES);
    let policy = &inventory(&[])["policy"];
    let managed = &policy["managed"];
    assert_eq!(managed["name"], "acme", "{policy}");
    assert_eq!(managed["serial"], 3, "{policy}");
    assert_eq!(managed["signer"], "security@acme.example", "{policy}");
    assert_eq!(managed["manifest_sha256"].as_str().unwrap().len(), 64);
    // It is no joined team, and the folder check says what checks it.
    assert_eq!(policy["team"], Value::Null);
    let bundle = m.publish(3, RULES);
    let out =
        m.sb.moat(&["inventory", "--check", bundle.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(FAILED), "{}", text(&out));
    let said = text(&out);
    assert!(said.contains("openmoat managed status --check"), "{said}");
}
