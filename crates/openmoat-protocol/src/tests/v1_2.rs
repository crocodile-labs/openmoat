//! Protocol v1.2 (ADR-169): check time, answers given on the machine and
//! tokens written to a cache are each off unless their group is on, a 1.2
//! sender writes a 1.1 or 1.0 receiver none of them, and an answer carries
//! no text of the call nor who answered.

use serde_json::Value;

use super::samples::{self, SESSION, needles};
use super::schemas::schema;
use super::validator::Validator;
use crate::decision::{DecisionBatch, Events};
use crate::held::{AnswerChannel, AnswerOutcome, HeldAnswer};
use crate::ids::{ModelName, RuleId};
use crate::keyed::{RequestHash, SessionHash};
use crate::session::SessionUsage;
use crate::share::{Group, Limit, Message, Share};
use crate::version::{CURRENT, V1_0, V1_1, V1_2};

/// A request id, as the machine's approval files hold it.
const REQUEST: &str = "ab12ab12ab12ab12ab12ab12ab12ab12";

/// The metadata-only batch with every v1.2 addition filled in.
pub(super) fn batch_1_2() -> DecisionBatch {
    let mut batch = samples::metadata_batch();
    let session = SessionHash::of(&samples::key(), SESSION).unwrap();
    let Events::MetadataOnly(events) = &mut batch.events else {
        unreachable!()
    };
    for event in events.iter_mut() {
        event.check_us = Some(840);
    }
    batch.usage = vec![SessionUsage {
        session: session.clone(),
        agent: samples::agent(),
        ts_ms: 1_764_633_600_000,
        model: ModelName::new("claude-opus-4").ok(),
        input: Some(1_200),
        output: Some(340),
        cached: Some(9_000),
        reasoning: None,
        cache_write: Some(2_048),
    }];
    batch.answers = vec![HeldAnswer {
        request: RequestHash::of(&samples::key(), REQUEST).unwrap(),
        session,
        agent: samples::agent(),
        channel: AnswerChannel::Telegram,
        outcome: AnswerOutcome::Approved,
        held_ms: 1_764_633_600_000,
        answered_ms: 1_764_633_612_500,
        rules: vec![RuleId::new("network-review").unwrap()],
    }];
    batch
}

fn all_keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.clone());
                all_keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| all_keys(v, out)),
        _ => {}
    }
}

fn found(batch: &DecisionBatch) -> Vec<String> {
    let mut out = Vec::new();
    all_keys(&serde_json::to_value(batch).unwrap(), &mut out);
    out
}

const ADDED: [&str; 3] = ["check_us", "answers", "cache_write"];

#[test]
fn a_full_1_2_batch_fits_its_schema_and_round_trips() {
    let value = serde_json::to_value(batch_1_2()).unwrap();
    assert_eq!(value["v"], CURRENT.to_string());
    let errors = Validator::new(&schema("decision-batch")).validate(&value);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let back: DecisionBatch = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(back).unwrap(), value);
    let keys = found(&batch_1_2());
    for key in ADDED {
        assert!(keys.iter().any(|k| k == key), "`{key}` missing");
    }
}

#[test]
fn a_1_2_sender_writes_older_receivers_none_of_the_additions() {
    for receiver in [V1_1, V1_0] {
        let written = batch_1_2().written_for(receiver).unwrap();
        assert_eq!(written.v, receiver);
        let keys = found(&written);
        for key in ADDED {
            assert!(!keys.iter().any(|k| k == key), "`{key}` sent to {receiver}");
        }
    }
    // A 1.1 receiver keeps what 1.1 defined: the usage line, without the
    // cache it was written to.
    let at_1_1 = batch_1_2().written_for(V1_1).unwrap();
    assert_eq!(at_1_1.usage.len(), 1);
    assert_eq!(at_1_1.usage[0].cached, Some(9_000));
    assert_eq!(at_1_1.usage[0].cache_write, None);
    // A 1.0 receiver gets the v1.0 batch the same calls make.
    let mut plain = samples::metadata_batch();
    plain.v = V1_0;
    assert_eq!(batch_1_2().written_for(V1_0).unwrap(), plain);
    // A 1.2 receiver gets it all, at its own version: v1.3 and v1.4
    // changed nothing of a batch.
    let mut at_1_2 = batch_1_2();
    at_1_2.v = V1_2;
    assert_eq!(batch_1_2().written_for(V1_2).unwrap(), at_1_2);
    assert_eq!(batch_1_2().written_for(CURRENT).unwrap(), batch_1_2());
}

#[test]
fn check_time_and_answers_each_need_their_group() {
    let first = |batch: &DecisionBatch| match &batch.events {
        Events::MetadataOnly(events) => events[0].clone(),
        Events::FullText(_) => unreachable!(),
    };
    let only = |groups: &[Group]| {
        let mut batch = batch_1_2();
        let names: Vec<&str> = groups.iter().map(|g| g.name()).collect();
        batch.limit(&Share::parse(names, false).unwrap());
        batch
    };
    let none = only(&[]);
    assert_eq!(first(&none).check_us, None);
    assert!(none.answers.is_empty() && none.usage.is_empty());
    let time = only(&[Group::CheckTime]);
    assert_eq!(first(&time).check_us, Some(840));
    assert_eq!(time.answers, vec![]);
    let answers = only(&[Group::Answers]);
    assert_eq!(first(&answers).check_us, None);
    assert_eq!(answers.answers.len(), 1);
    let usage = only(&[Group::Usage]);
    assert_eq!(usage.usage[0].cache_write, Some(2_048));
    // The enrol question's groups turn on exactly these.
    let analytics = only(&Group::ANALYTICS);
    assert_eq!(first(&analytics).check_us, Some(840));
    assert!(!analytics.answers.is_empty() && !analytics.usage.is_empty());
    assert!(first(&analytics).taint.is_empty() && first(&analytics).call.repository.is_none());
}

#[test]
fn an_answer_carries_no_text_and_no_approver() {
    let mut batch = batch_1_2();
    let every: Vec<&str> = Group::ALL.iter().map(|g| g.name()).collect();
    batch.limit(&Share::parse(every, false).unwrap());
    let json = serde_json::to_string(&batch).unwrap();
    for needle in needles() {
        assert!(!json.contains(&needle), "carries `{needle}`: {json}");
    }
    assert!(!json.contains(REQUEST), "the request id itself left");
    let answer = serde_json::to_value(&batch.answers[0]).unwrap();
    let mut keys: Vec<&String> = answer.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "agent",
            "answered_ms",
            "channel",
            "held_ms",
            "outcome",
            "request",
            "rules",
            "session"
        ]
    );
    // Who answered is refused, as is a channel outside the list.
    let mut bad = answer.clone();
    bad["approver"] = Value::from("tg:1234");
    assert!(serde_json::from_value::<HeldAnswer>(bad).is_err());
    let mut bad = answer;
    bad["channel"] = Value::from("whatsapp");
    assert!(serde_json::from_value::<HeldAnswer>(bad).is_err());
}

#[test]
fn a_channel_name_maps_to_the_closed_list() {
    for (name, channel) in [
        ("terminal", AnswerChannel::Terminal),
        ("telegram", AnswerChannel::Telegram),
        ("slack", AnswerChannel::Slack),
        ("console", AnswerChannel::Console),
        ("cloud", AnswerChannel::Console),
        ("discord", AnswerChannel::Other),
        ("Telegram ", AnswerChannel::Other),
    ] {
        assert_eq!(AnswerChannel::named(name), channel, "{name}");
    }
}

#[test]
fn a_request_hash_is_keyed_and_domain_separated() {
    let key = samples::key();
    let hash = RequestHash::of(&key, REQUEST).unwrap();
    assert_eq!(hash.as_str().len(), 64);
    assert_eq!(hash, RequestHash::of(&key, REQUEST).unwrap());
    assert_ne!(
        hash,
        RequestHash::of(&crate::keyed::OrgKey::new(&[8; 32]), REQUEST).unwrap()
    );
    assert_ne!(
        hash.as_str(),
        SessionHash::of(&key, REQUEST).unwrap().as_str(),
        "a request hash is not a session hash of the same text"
    );
}

#[test]
fn the_new_groups_parse_and_are_listed() {
    for name in ["check_time", "answers"] {
        assert_eq!(Group::parse(name).unwrap().name(), name);
    }
    let error = Group::parse("nope").unwrap_err().to_string();
    assert!(
        error.contains("check_time") && error.contains("answers"),
        "{error}"
    );
    assert_eq!(Group::ALL.len(), 9);
}
