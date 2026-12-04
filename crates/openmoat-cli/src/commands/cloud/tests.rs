//! `cloud enrol`'s screens and `cloud leave` against the in-process fake
//! Cloud (`cloud/tests.rs`), in a throwaway state directory.

use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::{V1_0, V1_1};
use zeroize::Zeroizing;

use super::enrol::{Plan, run as enrol};
use super::leave::run as leave;
use crate::cloud::tests::{FakeClock, FakeCloud, enrolled};
use crate::cloud::{DEFAULT_API, Stored};
use crate::home::Home;
use crate::render::Deferred;

fn home() -> (tempfile::TempDir, Home) {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    (dir, home)
}

fn plan(home: &Home) -> Plan<'_> {
    Plan {
        home,
        org: OrgSlug::new("acme-labs").unwrap(),
        api: DEFAULT_API.to_owned(),
        key_hex: Zeroizing::new("4b".repeat(32)),
        current: None,
        browser: false,
        name: openmoat_protocol::ids::MachineName::new("maya-mbp").ok(),
    }
}

/// The person's answer to `Continue? [Y/n]`: Enter, which is yes.
fn yes(out: &mut Deferred, question: &str) -> anyhow::Result<String> {
    use std::io::Write as _;
    write!(out, "{question}")?;
    Ok(String::new())
}

/// Enrolled through the fake; the printed screens.
fn enrolled_home(home: &Home) -> String {
    let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
    let mut out = Deferred::capturing();
    enrol(&plan(home), &cloud, &FakeClock::default(), &mut out, &yes).unwrap();
    assert_eq!(
        cloud.started.borrow()[0]
            .hostname
            .as_ref()
            .unwrap()
            .as_str(),
        "maya-mbp"
    );
    out.captured()
}

#[test]
fn the_screens_follow_the_sign_in() {
    let (_dir, home) = home();
    let shown = enrolled_home(&home);
    let order = [
        "Open app.openmoat.example/device in a browser",
        "Your code   KQ7M-4TXD",
        "this computer, maya-mbp",
        "✓ Signed in · organisation acme-labs",
        "Continue? [Y/n]",
        "✓ maya-mbp is enrolled in acme-labs",
        "Sends           metadata only · full text off",
        "Run `openmoat doctor --accept` to start sending.",
    ];
    let mut at = 0;
    for line in order {
        let found = shown[at..]
            .find(line)
            .unwrap_or_else(|| panic!("`{line}` in order: {shown}"));
        at += found;
    }
    let stored = Stored::load(&home.delivery_dir()).unwrap().unwrap();
    assert_eq!(stored.record.org.as_str(), "acme-labs");
    assert_eq!(stored.record.protocol, V1_1, "the version Cloud wrote");
}

#[test]
fn cloud_naming_another_organisation_keeps_nothing_and_revokes() {
    let (_dir, home) = home();
    let cloud = FakeCloud::answering(vec![Ok(enrolled("evil-org"))]);
    let mut out = Deferred::capturing();
    let error = enrol(&plan(&home), &cloud, &FakeClock::default(), &mut out, &yes).unwrap_err();
    assert!(error.to_string().contains("not `acme-labs`"), "{error}");
    assert_eq!(
        cloud.left.borrow().len(),
        1,
        "the token it issued is revoked"
    );
    assert!(Stored::record(&home.delivery_dir()).unwrap().is_none());
    assert!(!home.delivery_config_path().exists());
}

#[test]
fn leaving_without_cloud_still_removes_everything_and_says_the_token_stays() {
    let (_dir, home) = home();
    enrolled_home(&home);
    let stored = Stored::load(&home.delivery_dir()).unwrap().unwrap();
    let mut cloud = FakeCloud::answering(vec![]);
    cloud.leave_answer = Err(crate::cloud::tests::failure(
        "cannot reach api.openmoat.dev",
    ));
    let mut out = Deferred::capturing();
    leave(&home, &stored, Some(&cloud), &mut out).unwrap();
    let shown = out.captured();
    assert!(
        shown.contains("stays valid until someone revokes it in the console"),
        "{shown}"
    );
    assert!(Stored::record(&home.delivery_dir()).unwrap().is_none());
    assert!(!home.delivery_config_path().exists());
}

#[test]
fn a_cloud_at_1_0_is_not_sent_the_leave_message() {
    let (_dir, home) = home();
    enrolled_home(&home);
    let mut stored = Stored::load(&home.delivery_dir()).unwrap().unwrap();
    stored.record.protocol = V1_0;
    let cloud = FakeCloud::answering(vec![]);
    let mut out = Deferred::capturing();
    leave(&home, &stored, Some(&cloud), &mut out).unwrap();
    assert!(cloud.left.borrow().is_empty());
    assert!(
        out.captured()
            .contains("revoke this machine's token in the console")
    );
}
