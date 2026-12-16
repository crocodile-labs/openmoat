//! `cloud enrol`'s screens and `cloud leave` against the in-process fake
//! Cloud (`cloud/tests.rs`), in a throwaway state directory.

use openmoat_protocol::enrol::KeyMode;
use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::{V1_0, V1_1};
use zeroize::Zeroizing;

use super::enrol::{Plan, run as enrol};
use super::leave::run as leave;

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
        pair: None,
        live: false,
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
        "Open this address in a browser on any device:\n  https://app.openmoat.example/device\n",
        "Your code   KQ7M-4TXD",
        "this computer, maya-mbp",
        "Use the browser where you are signed in to OpenMoat.",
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
/// `Continue? [Y/n]` enrols on Enter, `y` or `yes` only (the reader trims and lower-cases).
/// Anything else stops: `n`, a typo, or the next command typed before the question showed.
/// The token Cloud issued is revoked and nothing is kept.
#[test]
fn only_a_yes_enrols_and_any_other_answer_stops() {
    for given in ["", "y", "yes"] {
        let (_dir, home) = home();
        let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
        let mut out = Deferred::capturing();
        let answer = |_: &mut Deferred, _: &str| Ok(given.to_owned());
        enrol(
            &plan(&home),
            &cloud,
            &FakeClock::default(),
            &mut out,
            &answer,
        )
        .unwrap();
        assert!(
            Stored::record(&home.delivery_dir()).unwrap().is_some(),
            "{given:?} enrols"
        );
        assert!(cloud.left.borrow().is_empty(), "{given:?}");
    }
    for given in [
        "n",
        "no",
        "openmoat doctor --accept",
        "yes please",
        "ok",
        "nope",
    ] {
        let (_dir, home) = home();
        let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
        let mut out = Deferred::capturing();
        let answer = |_: &mut Deferred, _: &str| Ok(given.to_owned());
        enrol(
            &plan(&home),
            &cloud,
            &FakeClock::default(),
            &mut out,
            &answer,
        )
        .unwrap();
        assert!(
            out.captured()
                .contains("Stopped: nothing was kept; this machine stays local only."),
            "{given:?}: {}",
            out.captured()
        );
        assert!(
            Stored::record(&home.delivery_dir()).unwrap().is_none(),
            "{given:?} keeps nothing"
        );
        assert_eq!(cloud.left.borrow().len(), 1, "{given:?} revokes the token");
    }
}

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

/// Writes the Cloud sink's progress as a delivery run would.
fn sink_state(home: &Home, state: &crate::delivery::State) {
    state
        .save(&crate::delivery::State::path(home, crate::cloud::SINK_ID))
        .unwrap();
}

/// `cloud status` before anyone accepted the sink: the next step, never sent.
#[test]
fn status_before_accepting_names_the_next_step() {
    let (_dir, home) = home();
    enrolled_home(&home);
    let shown = super::status::shown(&home, 0).unwrap();
    assert!(
        shown.starts_with("✓ maya-mbp is enrolled in acme-labs\n"),
        "{shown}"
    );
    for line in [
        "  Accepted        no: run `openmoat doctor --accept` to start sending",
        "  Last sent       never",
        "  Stop any time   openmoat cloud leave",
    ] {
        assert!(shown.contains(line), "missing `{line}`: {shown}");
    }
}

/// The last send carries its age next to the UTC time.
#[test]
fn status_says_how_long_ago_the_last_send_was() {
    let (_dir, home) = home();
    enrolled_home(&home);
    let sent = 1_764_857_167_000; // 2025-12-04 14:06:07 UTC
    sink_state(
        &home,
        &crate::delivery::State {
            last_success_ms: Some(sent),
            delivered: 3,
            ..Default::default()
        },
    );
    let shown = super::status::shown(&home, sent + 12_000).unwrap();
    assert!(
        shown.contains("  Last sent       2025-12-04 14:06:07 UTC · 12 s ago\n"),
        "{shown}"
    );
}

/// A token Cloud refuses (revoked in the console, or expired) is never shown
/// as a plain "✓ enrolled": the state, that the machine keeps protecting,
/// and the next step: leave, then enrol again.
#[test]
fn status_with_a_revoked_token_says_so_and_names_the_next_step() {
    let (_dir, home) = home();
    enrolled_home(&home);
    let mut state = crate::delivery::State {
        last_success_ms: Some(1_000),
        ..Default::default()
    };
    state.pause(
        crate::delivery::http_error(crate::delivery::UNAUTHORIZED),
        2_000,
        0.0,
    );
    sink_state(&home, &state);
    let shown = super::status::shown(&home, 5_000).unwrap();
    assert!(!shown.contains('✓'), "{shown}");
    assert!(
        shown.starts_with(
            "✗ maya-mbp is enrolled in acme-labs, but Cloud refuses its token: it was revoked \
             or has expired\n"
        ),
        "{shown}"
    );
    for line in [
        "  Last error      token revoked or expired (HTTP 401)\n",
        "This machine keeps checking every call; Cloud refuses only its reports.\n",
        "Next: stop sending, then join again if you should:\n  openmoat cloud leave\n  \
         openmoat cloud enrol acme-labs\n",
    ] {
        assert!(shown.contains(line), "missing `{line}`: {shown}");
    }
    assert!(!shown.contains("Paused"), "{shown}");

    // Any other pause is shown as it is, under the plain heading, with when
    // it is tried again by itself: an hour after the refusal.
    let mut state = crate::delivery::State::default();
    state.pause(crate::delivery::http_error(404), 2_000, 0.0);
    sink_state(&home, &state);
    let shown = super::status::shown(&home, 5_000).unwrap();
    assert!(shown.starts_with("✓ maya-mbp"), "{shown}");
    let at = crate::time::timestamp(3_602_000);
    assert!(
        shown.contains(&format!(
            "  Paused          HTTP 404 · tries again at {at}\n"
        )),
        "{shown}"
    );
    assert!(!shown.contains("Next:"), "{shown}");
    // Once that time has passed, the next hook call tries it.
    let shown = super::status::shown(&home, 3_602_000).unwrap();
    assert!(
        shown.contains("  Paused          HTTP 404 · tries again at the next hook call\n"),
        "{shown}"
    );
}

/// After the person signs out of the console, a sending machine's status says
/// nothing changed on it, including that a
/// machine token is not a browser session.
#[test]
fn status_after_sign_out_says_a_machine_token_is_not_a_browser_session() {
    use super::status::{SIGNED_OUT_NOTE, closing};
    assert_eq!(
        SIGNED_OUT_NOTE,
        "Nothing changed on the machine: it keeps checking every call and keeps reporting.\nA \
         machine token is not a browser session."
    );
    let note = closing(true, false, false, "acme-labs").unwrap();
    assert!(
        note.ends_with("\nA machine token is not a browser session."),
        "{note}"
    );
    // Not sending yet, paused, or refused: not this note.
    assert_eq!(closing(false, false, false, "acme-labs"), None);
    assert_eq!(closing(true, true, false, "acme-labs"), None);
    let refused = closing(true, true, true, "acme-labs").unwrap();
    assert!(!refused.contains("browser session"), "{refused}");
    assert!(
        refused.contains("  openmoat cloud enrol acme-labs"),
        "{refused}"
    );
}

#[test]
fn status_check_asks_cloud_about_the_token_and_says_what_it_answered() {
    use super::status::{TokenCheck, check_token, shown_checked};
    use crate::cloud::Failure;
    let (_dir, home) = home();
    enrolled_home(&home);
    let stored = Stored::load(&home.delivery_dir()).unwrap().unwrap();

    let mut cloud = FakeCloud::answering(vec![]);
    assert_eq!(check_token(&stored, Some(&cloud)), TokenCheck::Accepted);
    cloud.leave_answer = Err(Failure::TokenRefused);
    assert_eq!(check_token(&stored, Some(&cloud)), TokenCheck::Refused);
    cloud.leave_answer = Err(Failure::Retry("cannot reach".to_owned()));
    assert_eq!(
        check_token(&stored, Some(&cloud)),
        TokenCheck::Unreachable("cannot reach".to_owned())
    );
    assert!(matches!(
        check_token(&stored, None),
        TokenCheck::Unreachable(_)
    ));

    let accepted = shown_checked(&home, 5_000, Some(TokenCheck::Accepted)).unwrap();
    assert!(
        accepted.contains("  Token           accepted by Cloud just now"),
        "{accepted}"
    );
    let refused = shown_checked(&home, 5_000, Some(TokenCheck::Refused)).unwrap();
    assert!(refused.contains("Cloud refuses its token"), "{refused}");
    assert!(
        refused.contains("  openmoat cloud leave\n  openmoat cloud enrol acme-labs"),
        "{refused}"
    );
    // Unasked, nothing is said about the token: status reads files only.
    assert!(
        !super::status::shown(&home, 5_000)
            .unwrap()
            .contains("  Token ")
    );
    // The token itself is never printed.
    assert!(!refused.contains(stored.token.as_str()));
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

/// `cloud enrol --pair`: the onboarding page's way (ADR-163).
mod pair;
