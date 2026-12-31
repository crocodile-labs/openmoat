//! Four eyes (ADR-181): when the settings ask for two different approvers,
//! one approval writes no answer and the call stays held; the same person
//! twice is still one; a second allowed approver's approval writes one
//! answer naming both; one deny denies; and an answer file that names
//! fewer approvers than the settings ask for is not used, even signed with
//! this machine's key.

use openmoat_core::Verdict;

use super::relayed::{Relay, answer_of, approve, listener, relay_setup, round};
use super::{NOW, Rows, call, gated, only_request, review};
use crate::remote::answer::{self, Answer};
use crate::remote::{APPROVED_RULE, DENIED_RULE};

#[test]
fn one_approval_of_two_leaves_the_call_held() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let (mut l, mut relay, mut rows) = (listener(&s), Relay::default(), Rows::default());
    round(
        &mut l,
        &mut relay,
        &mut rows,
        vec![approve("a", &request)],
        NOW + 1,
    );
    assert!(s.store.answer(&request.id).is_none(), "{:?}", l.log);
    assert!(
        l.log.iter().any(|line| line.contains("1 of 2")),
        "{:?}",
        l.log
    );
    assert_eq!(gated(&s, &req, review(), NOW + 2).verdict, Verdict::Review);
    // The same approver again, as Cloud repeats it or they press twice.
    round(
        &mut l,
        &mut relay,
        &mut rows,
        vec![approve("a", &request)],
        NOW + 3,
    );
    assert!(s.store.answer(&request.id).is_none());
    assert_eq!(gated(&s, &req, review(), NOW + 4).verdict, Verdict::Review);
}

#[test]
fn two_different_approvers_run_the_call_once() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let (mut l, mut relay, mut rows) = (listener(&s), Relay::default(), Rows::default());
    round(
        &mut l,
        &mut relay,
        &mut rows,
        vec![approve("a", &request)],
        NOW + 1,
    );
    round(
        &mut l,
        &mut relay,
        &mut rows,
        vec![approve("b", &request)],
        NOW + 2,
    );
    let written = s.store.answer(&request.id).expect("one answer for both");
    let mut by: Vec<&str> = written.approvers().collect();
    by.sort_unstable();
    assert_eq!(by, ["relay:a", "relay:b"]);
    let allowed = gated(&s, &req, review(), NOW + 3);
    assert_eq!(allowed.verdict, Verdict::Allow, "{allowed:?}");
    assert_eq!(allowed.rules, [APPROVED_RULE]);
    assert!(
        allowed.reasons.iter().any(|r| r.contains(" and ")),
        "{allowed:?}"
    );
    assert_eq!(gated(&s, &req, review(), NOW + 4).verdict, Verdict::Review);
}

#[test]
fn both_approvals_in_one_poll_count_too() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let (mut l, mut relay, mut rows) = (listener(&s), Relay::default(), Rows::default());
    let both = vec![approve("a", &request), approve("b", &request)];
    round(&mut l, &mut relay, &mut rows, both, NOW + 1);
    assert_eq!(gated(&s, &req, review(), NOW + 2).verdict, Verdict::Allow);
}

#[test]
fn one_deny_denies_whatever_else_was_approved() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let (mut l, mut relay, mut rows) = (listener(&s), Relay::default(), Rows::default());
    round(
        &mut l,
        &mut relay,
        &mut rows,
        vec![approve("a", &request)],
        NOW + 1,
    );
    let deny = answer_of("b", answer::Verdict::Deny, &request.id, &request.digest);
    round(&mut l, &mut relay, &mut rows, vec![deny], NOW + 2);
    let d = gated(&s, &req, review(), NOW + 3);
    assert_eq!(d.verdict, Verdict::Deny, "{d:?}");
    assert_eq!(d.rules, [DENIED_RULE]);
}

#[test]
fn an_answer_naming_fewer_approvers_than_needed_is_not_used() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    // Signed with this machine's key, but by one approver: a listener
    // started before the setting was raised, or a hand-made file.
    let one = Answer::signed(
        &s.key,
        &request,
        (answer::Verdict::Approve, "relay:a", "relay"),
        NOW,
    )
    .unwrap();
    assert!(s.store.put_answer(&one).unwrap());
    assert_eq!(gated(&s, &req, review(), NOW + 1).verdict, Verdict::Review);
    // The same approver named twice is still one.
    let s = relay_setup(2, &["a", "b"]);
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let twice = Answer::signed_with(
        &s.key,
        &request,
        (answer::Verdict::Approve, "relay:a", "relay"),
        &["relay:a".to_owned()],
        NOW,
    )
    .unwrap();
    assert!(s.store.put_answer(&twice).unwrap());
    assert_eq!(gated(&s, &req, review(), NOW + 2).verdict, Verdict::Review);
}

#[test]
fn an_answer_naming_someone_not_allowed_is_not_used() {
    let s = relay_setup(2, &["a", "b"]);
    let req = call("s1", "npm publish");
    gated(&s, &req, review(), NOW);
    let request = only_request(&s);
    let mixed = Answer::signed_with(
        &s.key,
        &request,
        (answer::Verdict::Approve, "relay:a", "relay"),
        &["relay:stranger".to_owned()],
        NOW,
    )
    .unwrap();
    s.store.put_answer(&mixed).unwrap();
    assert_eq!(gated(&s, &req, review(), NOW + 1).verdict, Verdict::Review);
}
