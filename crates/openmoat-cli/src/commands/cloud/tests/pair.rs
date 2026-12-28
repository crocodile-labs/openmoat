//! `openmoat cloud enrol <org> --pair <code>` against the fake Cloud: the
//! code is sent, the code to compare is shown, no browser opens, only
//! analytics is asked, and once the person approved on the onboarding page
//! the sink enrol wrote is accepted and nothing else; refused and expired codes keep nothing.

use openmoat_protocol::enrol::PairCode;
use serde_json::json;

use super::super::enrol::{Plan, opens_browser, run as enrol};
use super::{home, plan, yes};
use crate::cli::CloudEnrolArgs;
use crate::cloud::tests::{FakeClock, FakeCloud, enrolled};
use crate::cloud::{Failure, Stored};
use crate::exit::Code;
use crate::home::Home;
use crate::integrity::{Lock, absent, accepted, sha256_hex};
use crate::render::Deferred;

/// [`plan`] with the pairing code the onboarding page showed.
fn paired(home: &Home) -> Plan<'_> {
    Plan {
        pair: PairCode::new("7KQM-4TXD").ok(),
        ..plan(home)
    }
}

/// The paired way asks only whether to share analytics (ADR-169); Enter,
/// which is no.
fn never_asked(out: &mut Deferred, question: &str) -> anyhow::Result<String> {
    use std::io::Write as _;
    assert_eq!(question, "Share analytics? [y/N] ", "asked {question:?}");
    write!(out, "{question}")?;
    Ok(String::new())
}

/// A lock as `openmoat init` leaves it: the policy pinned, and
/// `delivery.yaml` pinned as `delivery`, or as missing.
fn locked(home: &Home, delivery: Option<&str>) {
    std::fs::write(home.policy_path(), "version: 1\n").unwrap();
    let mut files = vec![home.policy_path()];
    if let Some(text) = delivery {
        std::fs::write(home.delivery_config_path(), text).unwrap();
        files.push(home.delivery_config_path());
    }
    Lock::pin(std::path::Path::new("/x/openmoat"), &files)
        .unwrap()
        .save(&home.lock_path())
        .unwrap();
    if delivery.is_none() {
        absent::pin_absent(home, &home.delivery_config_path()).unwrap();
    }
}

fn lock(home: &Home) -> Lock {
    Lock::load(&home.lock_path()).unwrap()
}

/// Enrol with `plan` against `cloud`; the code and what was shown.
fn run(plan: &Plan<'_>, cloud: &FakeCloud) -> (Code, String) {
    let mut out = Deferred::capturing();
    let code = enrol(plan, cloud, &FakeClock::default(), &mut out, &never_asked).unwrap();
    (code, out.captured())
}

fn assert_shows(shown: &str, lines: &[&str]) {
    for line in lines {
        assert!(shown.contains(line), "missing `{line}`: {shown}");
    }
}

/// The paired way: the code is sent, no browser opens, nothing is asked, and
/// the sink is accepted at once; a change no one accepted to another file
/// stays drift, named for `openmoat doctor`.
#[test]
fn a_paired_enrolment_sends_the_code_asks_nothing_and_accepts_the_sink_alone() {
    let args = |no_browser, pair: Option<&str>| CloudEnrolArgs {
        org: "kai".to_owned(),
        org_key: None,
        api: None,
        no_browser,
        pair: pair.map(|code| PairCode::new(code).unwrap()),
    };
    assert!(opens_browser(&args(false, None)));
    assert!(!opens_browser(&args(true, None)));
    assert!(
        !opens_browser(&args(false, Some("7KQM-4TXD"))),
        "--pair opens none"
    );

    for other_change in [false, true] {
        let (_dir, home) = home();
        locked(&home, None);
        if other_change {
            std::fs::write(home.policy_path(), "version: 1\nrules: []\n").unwrap();
        }
        let cloud = FakeCloud::answering(vec![Ok(json!("pending")), Ok(enrolled("acme-labs"))]);
        let (code, shown) = run(&paired(&home), &cloud);
        assert_eq!(code, Code::Ok, "{shown}");
        let sent = cloud.started.borrow()[0].pair_code.clone().unwrap();
        assert_eq!(sent.as_str(), "7KQM-4TXD");
        assert_shows(
            &shown,
            &[
                "Your code   KQ7M-4TXD",
                "Approve only if your onboarding page shows the same code and this computer, \
                 maya-mbp.",
                "Waiting for approval on your onboarding page…",
                "15:00",
                "  ctrl+c cancel",
                "✓ maya-mbp is connected to Acme Labs",
                "  Sending decision metadata now. Never your code, prompts or file contents.",
                "  Stop any time with ",
                "openmoat cloud leave",
            ],
        );
        for never in ["Continue?", "doctor --accept", "browser"] {
            assert!(!shown.contains(never), "`{never}` shown: {shown}");
        }
        assert_eq!(
            shown.contains("openmoat doctor has other changes to review"),
            other_change,
            "{shown}"
        );

        let delivery = home.delivery_config_path();
        let written = std::fs::read(&delivery).unwrap();
        let lock = lock(&home);
        assert_eq!(lock.verify_one(&delivery), None, "the sink is accepted");
        assert_eq!(
            lock.pinned_digest(&delivery),
            Some(sha256_hex(&written).as_str())
        );
        assert_eq!(
            lock.verify_one(&home.policy_path()).is_some(),
            other_change,
            "nothing else is accepted"
        );
        assert_eq!(
            std::fs::read(accepted::delivery_path(&home)).unwrap(),
            written
        );
        assert!(Stored::record(&home.delivery_dir()).unwrap().is_some());
        let status = super::super::status::shown(&home, 0).unwrap();
        assert!(status.contains("  Accepted        yes"), "{status}");
    }
}

/// A `delivery.yaml` that held changes no one accepted before enrolment is not
/// accepted on the way: the machine is connected, nothing is sent, and
/// `openmoat doctor` is named.
#[test]
fn a_delivery_file_with_changes_no_one_accepted_is_left_for_doctor() {
    let (_dir, home) = home();
    let accepted = "version: 1\nmachine: build-01\nsinks:\n  - id: collector\n    otlp: \
                    http://127.0.0.1:4318/v1/logs\n";
    locked(&home, Some(accepted));
    let changed = accepted.replace("4318", "4319");
    std::fs::write(home.delivery_config_path(), &changed).unwrap();
    let before = lock(&home);
    let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
    let plan = Plan {
        current: Some(changed),
        ..paired(&home)
    };
    let (code, shown) = run(&plan, &cloud);
    assert_eq!(code, Code::Ok, "{shown}");
    assert_shows(
        &shown,
        &[
            "✓ maya-mbp is connected to Acme Labs",
            "  Nothing is sent yet: delivery.yaml holds other changes no one accepted.",
            "openmoat doctor has them to review",
        ],
    );
    assert!(!shown.contains("Sending decision metadata now"), "{shown}");
    assert_eq!(lock(&home), before, "nothing is accepted");
    assert!(Stored::record(&home.delivery_dir()).unwrap().is_some());
}

/// Refused on the page, or a code that expired, used or unknown: the line
/// that says so and how to go on, exit 64, and nothing kept.
#[test]
fn a_refused_or_expired_pairing_keeps_nothing() {
    let refused = "✗ Refused on the onboarding page. Nothing was connected.";
    let expired = "✗ This pairing code has expired. Copy the command again from\n  the \
                   onboarding page, or run openmoat cloud enrol acme-labs to approve in a \
                   browser.\n  If that page asks you to approve a machine now, deny it: it is \
                   not this one.";
    let used = |status: &str| {
        let mut cloud = FakeCloud::answering(vec![]);
        cloud.start_refusal = Some(Failure::Refused(format!("HTTP {status}")));
        cloud
    };
    for (cloud, says) in [
        (
            FakeCloud::answering(vec![Ok(json!("pending")), Ok(json!("denied"))]),
            refused,
        ),
        (FakeCloud::answering(vec![Ok(json!("expired"))]), expired),
        (used("410"), expired),
        (used("400"), expired),
    ] {
        let (_dir, home) = home();
        locked(&home, None);
        let before = lock(&home);
        let (code, shown) = run(&paired(&home), &cloud);
        assert_eq!(code, Code::Usage, "{shown}");
        assert!(shown.contains(says), "missing `{says}`: {shown}");
        assert!(Stored::record(&home.delivery_dir()).unwrap().is_none());
        assert!(!home.delivery_config_path().exists());
        assert_eq!(lock(&home), before);
    }

    // A Cloud of one's own is named in the browser way's command.
    let (_dir, home) = home();
    let plan = Plan {
        api: "https://openmoat.acme.internal/api".to_owned(),
        ..paired(&home)
    };
    let (_, shown) = run(&plan, &used("410"));
    assert!(
        shown.contains("openmoat cloud enrol acme-labs --api https://openmoat.acme.internal/api"),
        "{shown}"
    );

    // 404 still says there is no such workspace, not that the code expired.
    let mut out = Deferred::capturing();
    let error = enrol(
        &paired(&home),
        &used("404"),
        &FakeClock::default(),
        &mut out,
        &never_asked,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("has no workspace `acme-labs`"),
        "{error}"
    );

    // 429, too many tries, is not the code's fault: no "expired", keep the code.
    let mut out = Deferred::capturing();
    let error = enrol(
        &paired(&home),
        &used("429"),
        &FakeClock::default(),
        &mut out,
        &never_asked,
    )
    .unwrap_err();
    assert!(error.to_string().contains("HTTP 429"), "{error}");
    assert!(!out.captured().contains("expired"), "{}", out.captured());
}

/// A yes to the analytics question writes the four analytics groups into
/// the sink, and only those; Enter, or anything but `y` or `yes`, none.
#[test]
fn a_yes_to_analytics_shares_its_groups_and_nothing_else() {
    for (given, shared) in [
        ("y", "share: [sessions, usage, check_time, answers]\n"),
        ("yes", "share: [sessions, usage, check_time, answers]\n"),
        ("", "share: []\n"),
        ("n", "share: []\n"),
        ("sure", "share: []\n"),
    ] {
        let (_dir, home) = home();
        locked(&home, None);
        let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
        let mut out = Deferred::capturing();
        let answer = |_: &mut Deferred, _: &str| Ok(given.to_owned());
        enrol(
            &paired(&home),
            &cloud,
            &FakeClock::default(),
            &mut out,
            &answer,
        )
        .unwrap();
        let written = std::fs::read_to_string(home.delivery_config_path()).unwrap();
        assert!(written.contains(shared), "{given:?}: {written}");
        assert!(written.contains("share_names: false\n") && written.contains("full_text: false\n"));
    }
}

/// Without `--pair` the browser way is as before: the question is asked, and
/// the sink waits for `openmoat doctor --accept`; nothing is accepted.
#[test]
fn without_a_pairing_code_the_question_stays_and_nothing_is_accepted() {
    let (_dir, home) = home();
    locked(&home, None);
    let before = lock(&home);
    let cloud = FakeCloud::answering(vec![Ok(enrolled("acme-labs"))]);
    let mut out = Deferred::capturing();
    enrol(&plan(&home), &cloud, &FakeClock::default(), &mut out, &yes).unwrap();
    let shown = out.captured();
    assert_shows(
        &shown,
        &[
            "Continue? [Y/n]",
            "Run `openmoat doctor --accept` to start sending.",
        ],
    );
    assert_eq!(cloud.started.borrow()[0].pair_code, None);
    assert_eq!(lock(&home), before, "nothing is accepted");
    assert!(
        lock(&home)
            .verify_one(&home.delivery_config_path())
            .is_some()
    );
}
