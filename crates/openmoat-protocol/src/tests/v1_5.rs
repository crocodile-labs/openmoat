//! Protocol v1.5 (ADR-181): held calls answered through Cloud. An approval
//! request carries `deny_only`, left out for a 1.4 receiver and when false;
//! the answers a machine polls for come as one `ApprovalAnswers`, which a
//! 1.4 receiver refuses by its version; neither belongs to a group of
//! `share:`.

use serde_json::Value;

use super::samples;
use super::schemas::schema;
use super::validator::Validator;
use crate::approval::{ApprovalAnswers, ApprovalRequest, Verdict};
use crate::share::{Group, Limit, Message, Share};
use crate::version::{CURRENT, Refusal, V1_0, V1_1, V1_2, V1_3, V1_4, V1_5};
use crate::{Version, read_message};

fn example<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let bytes = std::fs::read(super::spec_dir().join("examples").join(name)).unwrap();
    read_message(&bytes).unwrap()
}

fn deny_only_request() -> ApprovalRequest {
    example("approval-request.v1-5.json")
}

fn answers() -> ApprovalAnswers {
    example("approval-answers.json")
}

fn keys(request: &ApprovalRequest) -> Vec<String> {
    serde_json::to_value(request)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

#[test]
fn this_build_writes_1_5() {
    assert_eq!(CURRENT, V1_5);
    assert_eq!(V1_4.accepts(V1_5), Err(Refusal::TooNew));
}

#[test]
fn a_deny_only_request_fits_its_schema_and_round_trips() {
    let request = deny_only_request();
    assert_eq!(request.v, V1_5);
    assert!(request.deny_only);
    assert!(
        request.text.is_none(),
        "deny_only is sent under metadata only too"
    );
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(value["deny_only"], Value::Bool(true));
    let errors = Validator::new(&schema("approval-request")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: ApprovalRequest = serde_json::from_value(value).unwrap();
    assert_eq!(back, request);
}

#[test]
fn deny_only_is_left_out_when_false() {
    let request = samples::approval_request(false);
    assert!(!request.deny_only);
    assert!(!keys(&request).iter().any(|k| k == "deny_only"));
    // A request from before 1.5 reads as one that is not deny-only.
    let bytes =
        std::fs::read(super::spec_dir().join("../compat/v1.0/approval-request.json")).unwrap();
    let old: ApprovalRequest = read_message(&bytes).unwrap();
    assert!(!old.deny_only);
}

#[test]
fn a_request_written_for_an_older_receiver_has_no_deny_only() {
    for receiver in [V1_4, V1_3, V1_2, V1_1, V1_0] {
        let written = deny_only_request().written_for(receiver).unwrap();
        assert_eq!(written.v, receiver);
        assert!(!written.deny_only);
        assert!(
            !keys(&written).iter().any(|k| k == "deny_only"),
            "sent to {receiver}"
        );
        let value = serde_json::to_value(&written).unwrap();
        let errors = Validator::new(&schema("approval-request")).validate(&value);
        assert!(errors.is_empty(), "{receiver}: {}", errors.join("\n"));
    }
    assert_eq!(
        deny_only_request().written_for(V1_5).unwrap(),
        deny_only_request()
    );
}

#[test]
fn deny_only_belongs_to_no_group() {
    let mut none = deny_only_request();
    none.limit(&Share::none());
    assert!(none.deny_only);
    for group in Group::ALL {
        let mut only = deny_only_request();
        only.limit(&Share::parse(vec![group.name()], false).unwrap());
        assert!(only.deny_only, "{}", group.name());
    }
}

#[test]
fn the_answers_fit_their_schema_round_trip_and_name_their_request() {
    let polled = answers();
    assert_eq!(polled.v, V1_5);
    assert_eq!(polled.answers.len(), 2);
    let value = serde_json::to_value(&polled).unwrap();
    let errors = Validator::new(&schema("approval-answers")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: ApprovalAnswers = serde_json::from_value(value).unwrap();
    assert_eq!(back, polled);
    // Two approvers of one request: the same id and digest, two people.
    let (a, b) = (&polled.answers[0], &polled.answers[1]);
    assert_eq!((&a.id, &a.digest), (&b.id, &b.digest));
    assert_ne!(a.approver, b.approver);
    assert!(polled.answers.iter().all(|x| x.verdict == Verdict::Approve));
}

#[test]
fn no_answers_is_an_empty_list_not_a_missing_one() {
    let empty: ApprovalAnswers = read_message(br#"{"v":"1.5","answers":[]}"#).unwrap();
    assert_eq!(empty.answers, Vec::new());
    assert!(read_message::<ApprovalAnswers>(br#"{"v":"1.5"}"#).is_err());
}

#[test]
fn the_answers_refuse_a_field_they_do_not_define() {
    let mut value = serde_json::to_value(answers()).unwrap();
    value["allow"] = Value::Bool(true);
    assert!(serde_json::from_value::<ApprovalAnswers>(value).is_err());
    let mut value = serde_json::to_value(answers()).unwrap();
    value["answers"][0]["verdict_override"] = Value::from("allow");
    assert!(serde_json::from_value::<ApprovalAnswers>(value).is_err());
}

#[test]
fn a_1_4_receiver_refuses_the_answers_by_their_version() {
    let json = serde_json::to_vec(&answers()).unwrap();
    assert_eq!(Version::of_message(&json).unwrap(), V1_5);
    assert_eq!(V1_4.accepts(V1_5), Err(Refusal::TooNew));
    // A newer Cloud's answers are refused by this build, before their body.
    let newer = br#"{"v":"1.6","answers":[{"anything":"unread"}]}"#;
    assert!(read_message::<ApprovalAnswers>(newer).is_err());
}

#[test]
fn the_answers_carry_no_group_part() {
    let mut limited = answers();
    limited.limit(&Share::none());
    assert_eq!(limited, answers());
}
