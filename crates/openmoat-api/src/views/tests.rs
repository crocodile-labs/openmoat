//! Each endpoint over a real (in-memory) audit log and fixed facts: what it
//! shows, that metadata only holds no call text, path or server name, and
//! that full text shows the masked text.

use openmoat_audit::{Event, EventId, NewEvent, Store};
use openmoat_core::{Action, Decision, Policy, Verdict as CoreVerdict};
use openmoat_hosts::Host;
use openmoat_protocol::OrgKey;
use serde_json::Value;

use super::Api;
use crate::facts::{AgentFacts, Facts, HeldCall, LockFacts, McpFacts, Source, SourceError};
use crate::model::Range;
use crate::model::{HookState, Protection};
use crate::route::{DecisionFilter, Endpoint, FindingView, ToolFilter};

/// Now, in the tests: 2026-12-04 12:00 UTC.
pub const NOW: i64 = 1_796_385_600_000;
const MIN: i64 = 60 * 1000;

/// The secret the fixtures' denied call reads, which metadata only must
/// never show.
const SECRET_PATH: &str = "/home/maya/.ssh/id_rsa";

pub struct Fixture {
    pub store: Store,
    pub facts: Facts,
}

impl Source for Fixture {
    fn now_ms(&self) -> i64 {
        NOW
    }
    fn facts(&self) -> Result<Facts, SourceError> {
        Ok(self.facts.clone())
    }
    fn since(&self, since_ms: i64) -> Result<Vec<Event>, SourceError> {
        self.store
            .since(since_ms, None)
            .map_err(|e| SourceError(e.to_string()))
    }
    fn before(&self, before: Option<i64>, limit: usize) -> Result<Vec<Event>, SourceError> {
        self.store
            .before(before.map(EventId), limit)
            .map_err(|e| SourceError(e.to_string()))
    }
    fn after(&self, after: i64, limit: usize) -> Result<Vec<Event>, SourceError> {
        self.store
            .after(Some(EventId(after)), limit)
            .map_err(|e| SourceError(e.to_string()))
    }
}

fn claude() -> Host {
    Host::ALL[0]
}

fn record(
    store: &Store,
    session: &str,
    action: &Action,
    verdict: CoreVerdict,
    rules: &[&str],
    at: i64,
) {
    let mut decision = Decision::new(verdict);
    decision.rules = rules.iter().map(|r| (*r).to_owned()).collect();
    decision.reasons = rules
        .iter()
        .map(|r| format!("{r}: {SECRET_PATH}"))
        .collect();
    store
        .record_at(
            &NewEvent {
                host: claude().id(),
                session_id: session,
                call_id: None,
                cwd: Some("/home/maya/project"),
                tool: "Read",
                action: Some(action),
                decision: &decision,
                latency_us: 1_500,
            },
            at,
        )
        .unwrap();
}

pub fn fixture() -> Fixture {
    let store = Store::open_in_memory().unwrap();
    let read = Action::FsRead {
        path: SECRET_PATH.to_owned(),
    };
    let ls = Action::Shell {
        command: "ls -la".to_owned(),
    };
    record(&store, "s-1", &ls, CoreVerdict::Allow, &[], NOW - 30 * MIN);
    record(
        &store,
        "s-1",
        &read,
        CoreVerdict::Deny,
        &["secrets-paths"],
        NOW - 20 * MIN,
    );
    record(
        &store,
        "s-2",
        &ls,
        CoreVerdict::Review,
        &["installs"],
        NOW - 5 * MIN,
    );
    let policy: Policy = serde_json::from_value(serde_json::json!({
        "version": 1,
        "deny": [{ "id": "secrets-paths", "title": "Secret files", "fs.read": ["~/.ssh/**"] }],
        "review": [{ "id": "installs", "shell": ["npm install *"] }],
    }))
    .unwrap();
    let agent = AgentFacts {
        id: claude().id().to_owned(),
        name: claude().display_name().to_owned(),
        present: true,
        version: Some("2.1.0".to_owned()),
        hook: HookState::Pinned,
        protection: Protection::HookAndOsSandbox,
        score: None,
    };
    let unprotected = AgentFacts {
        id: Host::ALL[1].id().to_owned(),
        name: Host::ALL[1].display_name().to_owned(),
        present: true,
        version: None,
        hook: HookState::Missing,
        protection: Protection::None,
        score: None,
    };
    Fixture {
        store,
        facts: Facts {
            machine_name: None,
            os: "macos".to_owned(),
            openmoat_version: "0.33.0".to_owned(),
            read_ms: NOW,
            agents: vec![agent, unprotected],
            mcp_servers: vec![McpFacts {
                agent: claude().id().to_owned(),
                name: "private-crm".to_owned(),
                pinned: false,
                digest: None,
                tools: None,
                held: 0,
            }],
            lock: LockFacts {
                present: true,
                intact: true,
                drifted: 0,
            },
            policy: Some(policy),
            policy_error: None,
            team: None,
            held: vec![HeldCall {
                id: "a".repeat(32),
                digest: "b".repeat(64),
                host: claude().id().to_owned(),
                session: "s-2".to_owned(),
                tool: "Bash".to_owned(),
                rules: vec!["installs".to_owned()],
                shown: "npm install left-pad".to_owned(),
                cut: false,
                redacted: false,
                created_ms: NOW - 5 * MIN,
                expires_ms: NOW + 5 * MIN,
            }],
            approval_channel: Some("telegram".to_owned()),
            foreign_hooks: 0,
        },
    }
}

fn key() -> OrgKey {
    OrgKey::new(&[7; 32])
}

/// The JSON of `endpoint` over the fixture.
pub fn get(endpoint: &Endpoint, full_text: bool) -> Value {
    let api = Api::new(key(), full_text);
    let body = api.value(endpoint, &fixture()).unwrap().expect("found");
    serde_json::from_slice(&body).unwrap()
}

const ALL: DecisionFilter = DecisionFilter {
    verdicts: Vec::new(),
    tools: ToolFilter::All,
};

fn every_endpoint() -> Vec<Endpoint> {
    vec![
        Endpoint::Shell,
        Endpoint::Inbox,
        Endpoint::Findings {
            view: FindingView::All,
            kind: None,
        },
        Endpoint::Analytics(Range::Week),
        Endpoint::Usage(Range::Week),
        Endpoint::Machines {
            search: String::new(),
            protection: None,
        },
        Endpoint::Machine("local".to_owned()),
        Endpoint::Fleet,
        Endpoint::Inventory,
        Endpoint::Sessions(Range::Day),
        Endpoint::Decisions {
            filter: ALL,
            cursor: None,
            limit: 50,
        },
        Endpoint::DecisionsAfter {
            filter: ALL,
            after: 0,
        },
        Endpoint::LiveSummary,
        Endpoint::Approvals,
        Endpoint::Policies,
        Endpoint::McpServers,
        Endpoint::PromptChecks,
        Endpoint::Secrets,
        Endpoint::Search("secret".to_owned()),
        Endpoint::Enrolment,
    ]
}

#[test]
fn metadata_only_shows_no_call_text_path_or_server_name() {
    for endpoint in every_endpoint() {
        let text = get(&endpoint, false).to_string();
        for leak in [
            SECRET_PATH,
            "id_rsa",
            "ls -la",
            "/home/maya",
            "private-crm",
            "npm install left",
        ] {
            assert!(!text.contains(leak), "{endpoint:?} shows {leak}: {text}");
        }
    }
}

#[test]
fn full_text_shows_the_masked_call_and_the_names() {
    let page = get(
        &Endpoint::Decisions {
            filter: ALL,
            cursor: None,
            limit: 50,
        },
        true,
    );
    let texts: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["call"]["text"].as_str())
        .collect();
    assert!(texts.contains(&"ls -la"), "{page}");
    assert_eq!(page["items"][0]["tool"], "Read");
    let mcp = get(&Endpoint::McpServers, true);
    assert_eq!(mcp["items"][0]["server"]["name"], "private-crm");
    let approvals = get(&Endpoint::Approvals, true);
    assert_eq!(
        approvals["waiting"][0]["text"]["text"],
        "npm install left-pad"
    );
}

#[test]
fn decisions_are_newest_first_with_hashes_and_the_rule_title() {
    let page = get(
        &Endpoint::Decisions {
            filter: ALL,
            cursor: None,
            limit: 2,
        },
        false,
    );
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["verdict"], "review");
    assert_eq!(items[1]["verdict"], "deny");
    assert_eq!(items[1]["why"], "Secret files");
    assert_eq!(items[1]["toolKind"], "fs.read");
    assert_eq!(items[1]["call"]["shown"], "hash");
    assert_eq!(items[1]["call"]["hash"].as_str().unwrap().len(), 64);
    assert_eq!(items[1]["checkMs"], 1.5);
    assert_eq!(page["next"], "2");
    let rest = get(
        &Endpoint::Decisions {
            filter: ALL,
            cursor: Some(2),
            limit: 2,
        },
        false,
    );
    assert_eq!(rest["items"].as_array().unwrap().len(), 1);
    assert_eq!(rest["next"], Value::Null);
    let denied = get(
        &Endpoint::Decisions {
            filter: DecisionFilter {
                verdicts: vec![crate::model::Verdict::Deny],
                tools: ToolFilter::File,
            },
            cursor: None,
            limit: 50,
        },
        false,
    );
    assert_eq!(denied["items"].as_array().unwrap().len(), 1);
}

#[test]
fn decisions_after_poll_oldest_first_and_name_the_next_id() {
    let page = get(
        &Endpoint::DecisionsAfter {
            filter: ALL,
            after: 1,
        },
        false,
    );
    let ids: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["2", "3"]);
    assert_eq!(page["next"], "3");
}

#[test]
fn the_inbox_lists_held_calls_unprotected_agents_and_unpinned_servers() {
    let inbox = get(&Endpoint::Inbox, false);
    let kinds: Vec<&str> = inbox["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["approvals", "unprotected", "mcp-new"]);
    assert_eq!(inbox["workspace"], "personal");
    assert_eq!(inbox["week"]["machines"], 1);
    assert_eq!(inbox["items"][2]["server"]["name"], Value::Null);
    let shell = get(&Endpoint::Shell, false);
    assert_eq!(shell["approvalsWaiting"], 1);
    assert_eq!(shell["inbox"], 3);
}

#[test]
fn findings_are_the_denied_and_held_calls() {
    let page = get(
        &Endpoint::Findings {
            view: FindingView::NeedsReview,
            kind: None,
        },
        false,
    );
    assert_eq!(page["counts"]["all"], 2);
    assert_eq!(page["items"][1]["type"], "secrets");
    assert_eq!(page["items"][1]["severity"], "high");
    let reviewed = get(
        &Endpoint::Findings {
            view: FindingView::Reviewed,
            kind: None,
        },
        false,
    );
    assert_eq!(reviewed["items"].as_array().unwrap().len(), 0);
}

#[test]
fn analytics_count_the_range_and_its_rules() {
    let a = get(&Endpoint::Analytics(Range::Day), false);
    assert_eq!(a["checked"], 3);
    assert_eq!(a["denied"], 1);
    assert_eq!(a["held"], 1);
    assert_eq!(a["days"].as_array().unwrap().len(), 24);
    assert_eq!(a["rules"].as_array().unwrap().len(), 2);
    assert_eq!(a["columns"]["agent"][0], claude().display_name());
}

#[test]
fn usage_is_not_reported_never_zero() {
    let u = get(&Endpoint::Usage(Range::Week), false);
    assert_eq!(u["totals"]["input"], Value::Null);
    assert_eq!(u["agents"][0]["tokens"], false);
}

#[test]
fn sessions_group_by_session_and_open_by_their_hash() {
    let page = get(&Endpoint::Sessions(Range::Day), false);
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["calls"], 1);
    assert_eq!(items[0]["live"], true);
    let id = items[1]["id"].as_str().unwrap().to_owned();
    let detail = get(&Endpoint::Session(id), false);
    assert_eq!(detail["session"]["calls"], 2);
    assert_eq!(detail["events"].as_array().unwrap().len(), 2);
    assert_eq!(detail["taint"], Value::Null);
    assert_eq!(detail["usage"], Value::Null);
    let api = Api::new(key(), false);
    let missing = api
        .value(&Endpoint::Session("0".repeat(64)), &fixture())
        .unwrap();
    assert!(missing.is_none());
}

#[test]
fn the_machine_its_fleet_issues_and_inventory() {
    let m = get(
        &Endpoint::Machines {
            search: String::new(),
            protection: None,
        },
        false,
    );
    assert_eq!(m["items"][0]["id"], "local");
    assert_eq!(m["items"][0]["name"], "This machine");
    assert_eq!(m["items"][0]["protection"], "none");
    let none = get(
        &Endpoint::Machines {
            search: "zz".to_owned(),
            protection: None,
        },
        false,
    );
    assert_eq!(none["items"].as_array().unwrap().len(), 0);
    let api = Api::new(key(), false);
    assert!(
        api.value(&Endpoint::Machine("other".to_owned()), &fixture())
            .unwrap()
            .is_none()
    );
    let fleet = get(&Endpoint::Fleet, false);
    assert_eq!(fleet["issues"][0]["kind"], "unprotected");
    let inv = get(&Endpoint::Inventory, false);
    assert_eq!(inv["counts"]["installs"], 2);
    assert_eq!(inv["counts"]["sandboxed"], 1);
    assert_eq!(inv["items"][0]["mcp"]["servers"], 1);
}

#[test]
fn policies_list_deny_and_review_rules_with_hits() {
    let p = get(&Endpoint::Policies, false);
    assert_eq!(p["deny"][0]["id"], "secrets-paths");
    assert_eq!(p["deny"][0]["title"], "Secret files");
    assert_eq!(p["deny"][0]["match"][0], "fs.read: ~/.ssh/**");
    assert_eq!(p["deny"][0]["hits"], 1);
    assert_eq!(p["review"][0]["id"], "installs");
}

#[test]
fn approvals_list_waiting_calls_without_text_under_metadata_only() {
    let a = get(&Endpoint::Approvals, false);
    assert_eq!(a["waiting"][0]["id"], "a".repeat(32));
    assert_eq!(a["waiting"][0]["text"], Value::Null);
    assert_eq!(a["telegramMachines"], 1);
}

#[test]
fn search_finds_rules_and_the_machine() {
    let hits = get(&Endpoint::Search("secret".to_owned()), false);
    assert_eq!(hits[0]["kind"], "rule");
    assert_eq!(hits[0]["to"], "policies");
    let none = get(&Endpoint::Search(String::new()), false);
    assert_eq!(none.as_array().unwrap().len(), 0);
}

#[test]
fn live_summary_counts_today() {
    let l = get(&Endpoint::LiveSummary, false);
    assert_eq!(l["today"]["deny"], 1);
    assert_eq!(l["perMinute"], 0.1);
}

#[test]
fn hashes_are_keyed_by_the_run() {
    let page = |k: u8| {
        let api = Api::new(OrgKey::new(&[k; 32]), false);
        api.value(&Endpoint::Sessions(Range::Day), &fixture())
            .unwrap()
            .unwrap()
    };
    assert_ne!(page(1), page(2));
    assert_eq!(page(1), page(1));
}

/// The local console says how to enrol in two commands, one per line: never
/// an `&&` chain, which would run `doctor --accept` after a "no" at enrol.
#[test]
fn the_enrolment_command_is_two_lines_never_a_chain() {
    let enrolment = get(&Endpoint::Enrolment, false);
    let lines: Vec<&str> = enrolment["command"].as_str().unwrap().lines().collect();
    assert_eq!(
        lines,
        [
            "openmoat cloud enrol <organisation>",
            "openmoat doctor --accept"
        ]
    );
}
