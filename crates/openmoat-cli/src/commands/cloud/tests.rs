//! `cloud enrol`'s screens and `cloud leave` against the in-process fake
//! Cloud (`cloud/tests.rs`), in a throwaway state directory.

use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::{V1_0, V1_1};
use zeroize::Zeroizing;

use super::enrol::{Plan, run as enrol};
use super::leave::run as leave;
use openmoat_protocol::enrol::KeyMode;

use crate::cloud::org_key::MISSING;
use crate::cloud::tests::{FakeClock, FakeCloud, cloud_key, enrolled, enrolled_as};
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
        key_override: None,
        system_key: None,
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
        "✓ Signed in as maya@acme.example · organisation Acme Labs",
        "Command hashes use your organisation's key (held by OpenMoat Cloud, encrypted, never \
         used)",
        "Continue? [Y/n]",
        "✓ maya-mbp is enrolled in Acme Labs",
        "Organisation    Acme Labs (acme-labs)",
        "Sends           metadata only · full text off",
        "Approvals       answered on this machine, as before",
        "Stop any time   openmoat cloud leave",
        "Run `openmoat doctor --accept` to start sending.",
        "Until you do, agents' calls are blocked: delivery.yaml changed, and OpenMoat holds \
         every call until a person accepts it.",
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
    assert_eq!(stored.record.key_mode, KeyMode::CloudHeld);
    let kept = std::fs::read_to_string(crate::cloud::store_key_path(&home.delivery_dir())).unwrap();
    assert_eq!(kept.trim(), cloud_key(), "Cloud's key is the one kept");
    assert!(!shown.contains(&cloud_key()), "the key is never shown");
}

/// ADR-156: a `customer_held` organisation without its key on the machine
/// is refused with the fix, the token revoked and nothing kept; with
/// `--org-key`, the sign-in goes through and says the company holds it.
#[test]
fn a_company_key_must_be_on_the_machine() {
    let (_dir, home) = home();
    let answer = || {
        enrolled_as(
            "acme-labs",
            &serde_json::json!({ "key_mode": "customer_held" }),
        )
    };
    let cloud = FakeCloud::answering(vec![Ok(answer())]);
    let mut out = Deferred::capturing();
    let error = enrol(&plan(&home), &cloud, &FakeClock::default(), &mut out, &yes).unwrap_err();
    assert!(error.to_string().ends_with(MISSING), "{error}");
    assert_eq!(
        cloud.left.borrow().len(),
        1,
        "the token it issued is revoked"
    );
    assert!(Stored::record(&home.delivery_dir()).unwrap().is_none());
    assert!(!home.delivery_config_path().exists());

    let cloud = FakeCloud::answering(vec![Ok(answer())]);
    let mut with_key = plan(&home);
    with_key.key_override = Some(Zeroizing::new("ab".repeat(32)));
    let mut out = Deferred::capturing();
    enrol(&with_key, &cloud, &FakeClock::default(), &mut out, &yes).unwrap();
    assert!(
        out.captured()
            .contains("(held by your company; Cloud never has it)"),
        "{}",
        out.captured()
    );
    let stored = Stored::load(&home.delivery_dir()).unwrap().unwrap();
    assert_eq!(stored.record.key_mode, KeyMode::CustomerHeld);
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
