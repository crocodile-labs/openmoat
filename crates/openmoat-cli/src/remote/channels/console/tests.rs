//! The console channel against a fake Cloud: what a held call becomes on
//! the wire, which answers reach the core and how often, and where the
//! machine token may go. No network.

use std::sync::{Arc, Mutex};

use openmoat_protocol::ids::MachineId;
use openmoat_protocol::{OrgKey, Share, V1_4, V1_5};
use openmoat_proxy::Endpoint;
use serde_json::{Value, json};

use super::*;

const NOW: i64 = 1_794_312_000_000;
const ID: &str = "4c2a9e1f0b3d5a7c9e1f2b4d6a8c0e13";
const DIGEST: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a00d9c8b7a6f5e4d3c2b1a09f8e7d6c5b4";

/// A request the fake Cloud took: its path and its body, if any.
type Call = (String, Option<Value>);

/// What the fake Cloud was asked, and what it answers.
#[derive(Clone, Default)]
struct Fake {
    calls: Arc<Mutex<Vec<Call>>>,
    answers: Arc<Mutex<Value>>,
    down: bool,
}

impl Fake {
    fn paths(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }

    fn last_body(&self) -> Value {
        self.calls
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .1
            .clone()
            .unwrap()
    }

    fn answer_with(&self, answers: &[(&str, &str, &str)]) {
        let list: Vec<Value> = answers
            .iter()
            .map(|(id, approver, verdict)| {
                json!({
                    "v": "1.5", "id": id, "digest": DIGEST, "verdict": verdict,
                    "approver": approver, "answered_ms": NOW
                })
            })
            .collect();
        *self.answers.lock().unwrap() = json!({ "v": "1.5", "answers": list });
    }
}

impl Api for Fake {
    fn call(&mut self, path: &str, body: Option<&[u8]>) -> Result<Option<Vec<u8>>> {
        if self.down {
            bail!("Cloud could not be reached");
        }
        let body = body.and_then(|b| serde_json::from_slice(b).ok());
        self.calls.lock().unwrap().push((path.to_owned(), body));
        if path == ANSWERS_PATH {
            return Ok(Some(
                serde_json::to_vec(&*self.answers.lock().unwrap()).unwrap(),
            ));
        }
        Ok(None)
    }
}

fn enrolled(full_text: bool, receiver: Version) -> Enrolled {
    Enrolled {
        org: "acme".to_owned(),
        machine: MachineId::new("m_test").unwrap(),
        key: OrgKey::from_hex(&"ab".repeat(32)).unwrap(),
        receiver,
        share: Share::none(),
        full_text,
    }
}

fn now() -> i64 {
    NOW
}

fn later() -> i64 {
    NOW + 10 * 60 * 1000
}

fn console(fake: &Fake, full_text: bool) -> Console<Fake> {
    Console::new(fake.clone(), enrolled(full_text, V1_5), now)
}

fn action() -> Value {
    serde_json::to_value(Action::Shell {
        command: "npm publish --token-file ./secret".to_owned(),
    })
    .unwrap()
}

fn held<'a>(rules: &'a [String], action: &'a Value, deny_only: bool) -> Held<'a> {
    Held {
        id: ID,
        digest: DIGEST,
        host: "claude-code",
        session: "s-1",
        rules,
        created_ms: NOW,
        expires_ms: NOW + 5 * 60 * 1000,
        shown: "npm publish --token-file ./secret",
        cut: false,
        deny_only,
        action: Some(action),
    }
}

fn rules() -> Vec<String> {
    vec!["runs-later".to_owned()]
}

#[test]
fn a_held_call_goes_once_as_a_metadata_only_request() {
    let fake = Fake::default();
    let mut console = console(&fake, false);
    let (rules, action) = (rules(), action());
    console.relay(&held(&rules, &action, false)).unwrap();
    assert_eq!(fake.paths(), [REQUESTS_PATH]);
    let body = fake.last_body();
    assert_eq!(body["v"], "1.5");
    assert_eq!(body["machine"], "m_test");
    assert_eq!(body["id"], ID);
    assert_eq!(body["digest"], DIGEST);
    assert_eq!(body["rules"], json!(["runs-later"]));
    assert_eq!(body["call"]["agent"], "claude-code");
    assert_eq!(body["call"]["tool_kind"], "shell");
    // The action and the session leave only as keyed hashes.
    assert!(
        body["call"]["command"]
            .as_str()
            .is_some_and(|h| h.len() == 64)
    );
    let text = body.to_string();
    for word in ["npm", "publish", "secret", "s-1"] {
        assert!(!text.contains(word), "{word} left the machine: {text}");
    }
    assert!(body.get("text").is_none());
    assert!(body.get("deny_only").is_none());
    let read: ApprovalRequest = serde_json::from_value(body).unwrap();
    assert_eq!(read.v, V1_5);
}

#[test]
fn full_text_sends_the_masked_text_and_deny_only_goes_either_way() {
    let fake = Fake::default();
    let mut full = console(&fake, true);
    let (rules, action) = (rules(), action());
    full.relay(&held(&rules, &action, true)).unwrap();
    let body = fake.last_body();
    assert_eq!(body["text"]["text"], "npm publish --token-file ./secret");
    assert_eq!(body["deny_only"], true);
    // Under metadata only too.
    let fake = Fake::default();
    let mut metadata_only = console(&fake, false);
    metadata_only.relay(&held(&rules, &action, true)).unwrap();
    assert_eq!(fake.last_body()["deny_only"], true);
    assert!(fake.last_body().get("text").is_none());
}

#[test]
fn a_cloud_before_1_5_is_written_no_deny_only() {
    let console = Console::new(Fake::default(), enrolled(false, V1_4), now);
    let (rules, action) = (rules(), action());
    let request = console.request(&held(&rules, &action, true)).unwrap();
    assert_eq!(request.v, V1_4);
    assert!(!request.deny_only);
}

#[test]
fn nothing_is_asked_while_no_request_is_open() {
    let fake = Fake::default();
    let mut console = console(&fake, false);
    assert_eq!(console.poll(Duration::ZERO).unwrap().len(), 0);
    assert_eq!(fake.paths().len(), 0);
    // Nor once the only request expired.
    let mut console = Console::new(fake.clone(), enrolled(false, V1_5), later);
    let (rules, action) = (rules(), action());
    console.relay(&held(&rules, &action, false)).unwrap();
    assert_eq!(console.poll(Duration::ZERO).unwrap().len(), 0);
    assert_eq!(fake.paths(), [REQUESTS_PATH]);
}

#[test]
fn each_answer_reaches_the_core_once_and_only_for_an_open_request() {
    let fake = Fake::default();
    let mut console = console(&fake, false);
    let (rules, action) = (rules(), action());
    console.relay(&held(&rules, &action, false)).unwrap();
    let other = "0".repeat(32);
    fake.answer_with(&[
        (ID, "console:u_a", "approve"),
        // The same answer twice in one poll.
        (ID, "console:u_a", "approve"),
        // A request this machine did not send.
        (&other, "console:u_a", "approve"),
        // Another channel's id is no member of this one.
        (ID, "telegram:42", "approve"),
    ]);
    let replies = console.poll(Duration::ZERO).unwrap();
    assert_eq!(fake.paths(), [REQUESTS_PATH, ANSWERS_PATH]);
    assert_eq!(replies.len(), 1, "{replies:?}");
    let reply = &replies[0];
    assert_eq!(reply.from, "u_a");
    let relayed = reply.answer.as_ref().unwrap();
    assert_eq!(
        relayed.verdict,
        openmoat_protocol::approval::Verdict::Approve
    );
    assert_eq!((relayed.id.as_str(), relayed.digest.as_str()), (ID, DIGEST));
    assert!(reply.button.is_none() && reply.text.is_none());
    // Until the core handled it, the next poll gives it again.
    assert_eq!(console.poll(Duration::ZERO).unwrap().len(), 1);
    console.handled();
    assert_eq!(console.poll(Duration::ZERO).unwrap().len(), 0);
    // A second member's answer is new.
    fake.answer_with(&[
        (ID, "console:u_a", "approve"),
        (ID, "console:u_b", "approve"),
    ]);
    let replies = console.poll(Duration::ZERO).unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].from, "u_b");
}

#[test]
fn an_unreachable_cloud_is_an_error_never_an_answer() {
    let fake = Fake {
        down: true,
        ..Fake::default()
    };
    let mut console = console(&fake, false);
    let (rules, action) = (rules(), action());
    assert!(console.relay(&held(&rules, &action, false)).is_err());
    // Not sent, so not open: nothing is polled for it.
    assert_eq!(console.poll(Duration::ZERO).unwrap().len(), 0);
    assert!(console.account().is_err());
}

#[test]
fn answers_of_a_version_this_build_does_not_read_are_refused() {
    let fake = Fake::default();
    let mut console = console(&fake, false);
    let (rules, action) = (rules(), action());
    console.relay(&held(&rules, &action, false)).unwrap();
    *fake.answers.lock().unwrap() = json!({ "v": "1.6", "answers": [] });
    assert!(console.poll(Duration::ZERO).is_err());
    *fake.answers.lock().unwrap() = json!({ "v": "1.5", "answers": [], "allow": true });
    assert!(console.poll(Duration::ZERO).is_err());
}

#[test]
fn the_machine_token_goes_only_to_the_enrolled_api() {
    let api = Endpoint::parse("https://api.example.test/base").unwrap();
    let credential = CloudCredential::new(api.clone(), "mt_secret");
    for path in [REQUESTS_PATH, ANSWERS_PATH, CHECK_PATH] {
        let endpoint = crate::cloud::at(&api, path);
        assert_eq!(bearer(&credential, &endpoint).unwrap(), "Bearer mt_secret");
    }
    for url in [
        "https://api.example.test.other.test/base/v1/approvals/answers",
        "http://api.example.test/base/v1/approvals/answers",
        "https://api.example.test:8443/base/v1/approvals/answers",
        "https://api.example.test/basement/v1/approvals/answers",
        "https://api.example.test/base/../v1/approvals/answers",
        "https://other.example.test/base/v1/approvals/answers",
    ] {
        // A URL the client refuses to parse gets no request at all.
        let Ok(endpoint) = Endpoint::parse(url) else {
            continue;
        };
        let refused = bearer(&credential, &endpoint).unwrap_err();
        assert!(!format!("{refused:#}").contains("mt_secret"), "{url}");
    }
}

#[test]
fn the_channel_takes_no_messages_and_answers_for_its_machine() {
    let fake = Fake::default();
    let mut console = console(&fake, false);
    assert!(console.notify("u_a", "hello").is_err());
    let prompt = Prompt {
        text: String::new(),
        choices: Vec::new(),
    };
    assert!(console.send("u_a", &prompt).is_err());
    assert_eq!(console.account().unwrap(), "acme (machine m_test)");
    assert_eq!(fake.paths(), [CHECK_PATH]);
}

#[test]
fn member_ids_have_the_approver_id_shape() {
    assert!(valid_user("u_7f3k2m"));
    assert!(valid_user(&"a".repeat(128)));
    for bad in ["", "u 1", "u:1", "../x", &"a".repeat(129)] {
        assert!(!valid_user(bad), "{bad}");
    }
    crate::remote::REGISTRY.check().unwrap();
    assert_eq!(SPEC.approvals_needed, 2, "four eyes by default");
    const { assert!(SPEC.relays && !SPEC.capabilities.buttons) };
}
