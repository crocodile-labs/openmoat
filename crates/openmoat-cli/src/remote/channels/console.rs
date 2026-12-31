//! The OpenMoat Cloud console as an approvals channel (ADR-181, ADR-152
//! decision 7): the machine's enrolled Cloud shows each held call on its
//! Approvals page to the members who may answer, and relays their answers.
//!
//! - **What is sent.** Each held call once, as `openmoat-protocol`'s
//!   `ApprovalRequest`: metadata only (agent, tool kind, keyed hashes of the
//!   session and the action, rules, times) unless the accepted Cloud sink
//!   says `full_text: true`, then also the call's masked text; limited to
//!   the sink's `share:` and written for the protocol version Cloud reads,
//!   which must be 1.5 or newer.
//! - **How answers come back.** The listener polls; nothing listens on this
//!   machine. While a request it sent is open, it asks
//!   `GET /v1/approvals/answers` every few seconds and reads one
//!   `ApprovalAnswers`. Each answer becomes a reply the core checks like any
//!   other: the request it signed under that id, that very call digest, an
//!   approver the person allowed, unexpired, not answered before, and as
//!   many different approvers as the settings ask for.
//! - **The token.** Every request carries the machine token, and only to a
//!   URL on the enrolled Cloud's own API (`audit_witness::CloudCredential`,
//!   ADR-179's matcher), through the client every request to Cloud uses.
//! - **Off unless enrolled.** It opens only on a machine enrolled with
//!   `openmoat cloud enrol` whose Cloud sink a person accepted; `openmoat
//!   cloud leave` revokes the token and with it the channel.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use openmoat_core::Action;
use openmoat_hosts::Host;
use openmoat_protocol::approval::{ApprovalAnswers, ApprovalRequest, ShownText};
use openmoat_protocol::decision::CallMetadata;
use openmoat_protocol::ids::{AgentId, CallDigest, MachineId, RequestId, RuleId};
use openmoat_protocol::{
    CURRENT, Limit as _, Mask, Message as _, OrgKey, Share, V1_5, Version, read_message,
};
use openmoat_proxy::{Endpoint, Poster, Roots, SystemResolver};

use crate::audit_witness::CloudCredential;
use crate::remote::channel::{
    Capabilities, Channel, Held, Options, Prompt, Relayed, Reply, Secrets, Spec, local_id,
};

/// The channel, as the registry lists it.
pub const SPEC: Spec = Spec {
    name: "console",
    title: TITLE,
    capabilities: Capabilities {
        buttons: false,
        button_bytes: 0,
        // Never used: no prompt text is sent. The registry's floor.
        max_text: crate::remote::channel::MIN_TEXT,
        // The listener polls every few seconds, and only while a request
        // it sent is open.
        poll_wait: Duration::ZERO,
    },
    fields: &[],
    user_id: "an OpenMoat Cloud member id (letters, digits, `-` or `_`)",
    valid_user,
    open,
    next_steps,
    revoke: "`openmoat cloud leave` revokes this machine's token, which stops the channel too",
    relays: true,
    // A service relays the answers: four eyes until a person lowers it.
    approvals_needed: 2,
};

/// The registered name, which qualifies every approver id of this channel.
const NAME: &str = SPEC.name;
const TITLE: &str = "the OpenMoat Cloud console";
/// Where held calls go and answers come from, after the API's address: the
/// contract shared with Cloud.
pub const REQUESTS_PATH: &str = "/v1/approvals/requests";
pub const ANSWERS_PATH: &str = "/v1/approvals/answers";
/// Whether Cloud still accepts the token (the same as `cloud status --check`).
const CHECK_PATH: &str = "/v1/machines/check";
/// Each step of a request to Cloud.
const TIMEOUT: Duration = Duration::from_secs(15);

/// Whether `id` is a member id as Cloud writes it in an approver id.
pub fn valid_user(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn next_steps(account: &str) -> String {
    format!(
        "  1. run `openmoat approvals listen` in a terminal of your own (or `openmoat approvals \
         install`); held calls then show on the console's Approvals page of {account}\n  2. \
         `openmoat approvals allow <member id>` for each member who may answer, as the \
         console's member page shows the id\n  3. `openmoat approvals test`"
    )
}

/// The one REST call shape this channel makes; the real one is HTTPS with
/// the machine token, tests give a fake.
pub trait Api: Send {
    /// `POST` `body` (or `GET` when `None`) to `path` under the enrolled
    /// API; the body of a `2xx` answer.
    fn call(&mut self, path: &str, body: Option<&[u8]>) -> Result<Option<Vec<u8>>>;
}

/// The `Authorization` value for `endpoint`, refused unless it is on the
/// enrolled Cloud's API: the machine token goes nowhere else.
pub fn bearer<'a>(credential: &'a CloudCredential, endpoint: &Endpoint) -> Result<&'a str> {
    credential.bearer_for(endpoint).with_context(|| {
        format!(
            "{} is not on the enrolled Cloud's API, so the machine token is not sent",
            endpoint.host
        )
    })
}

/// [`Api`] over HTTPS to the enrolled Cloud.
pub struct Https {
    credential: CloudCredential,
    poster: Poster,
}

impl Https {
    pub fn new(credential: CloudCredential) -> Result<Self> {
        Ok(Self {
            credential,
            poster: Poster::new(&Roots::System, Box::new(SystemResolver))?,
        })
    }
}

impl Api for Https {
    fn call(&mut self, path: &str, body: Option<&[u8]>) -> Result<Option<Vec<u8>>> {
        let endpoint = crate::cloud::at(self.credential.api(), path);
        let authorization = bearer(&self.credential, &endpoint)?;
        let agent = format!("openmoat/{}", env!("CARGO_PKG_VERSION"));
        let headers = [
            ("Content-Type", "application/json"),
            ("Accept", "application/json"),
            ("User-Agent", agent.as_str()),
            ("Authorization", authorization),
        ];
        // An error names the endpoint, never a header's value.
        let answer = match body {
            Some(body) => self.poster.post(&endpoint, &headers, body, TIMEOUT),
            None => self.poster.get(&endpoint, &headers, TIMEOUT),
        }
        .map_err(|e| anyhow::Error::msg(e.to_string()))?;
        if answer.status == 401 {
            bail!("HTTP 401: Cloud does not accept this machine's token");
        }
        if !answer.accepted() {
            bail!("HTTP {} from {path}", answer.status);
        }
        Ok(answer.body)
    }
}

/// What the channel sends with, from the machine's enrolment and its
/// accepted Cloud sink.
#[derive(Debug)]
pub struct Enrolled {
    pub org: String,
    pub machine: MachineId,
    pub key: OrgKey,
    /// The version Cloud reads; 1.5 or newer.
    pub receiver: Version,
    pub share: Share,
    pub full_text: bool,
}

/// This machine's enrolment and its accepted Cloud sink, with the
/// credential its requests carry; refused when either is missing or Cloud
/// reads a version that has no approvals.
fn enrolled() -> Result<(Enrolled, CloudCredential)> {
    let home = crate::home::Home::locate()?;
    let dir = home.delivery_dir();
    let stored = crate::cloud::Stored::load(&dir)?.context(
        "this machine is not enrolled in OpenMoat Cloud; `openmoat cloud enrol <org>` comes first",
    )?;
    let receiver = stored.record.protocol;
    if receiver < V1_5 {
        bail!(
            "this Cloud reads protocol {receiver}; held calls are answered through it from 1.5 \
             on (the sink raises it when Cloud names a newer one)"
        );
    }
    let sink = crate::delivery::load_pinned(&home)?
        .and_then(|(config, _)| config.sinks.into_iter().find_map(|s| s.cloud))
        .context(
            "no accepted Cloud sink: run `openmoat doctor --accept` after `openmoat cloud enrol`",
        )?;
    let api = crate::cloud::api(&stored.record.api)?;
    let credential = CloudCredential::new(api, stored.token.as_str());
    Ok((
        Enrolled {
            org: stored.record.org.to_string(),
            machine: stored.record.machine,
            key: crate::cloud::read_key(&dir)?,
            receiver,
            share: sink.share,
            full_text: sink.full_text,
        },
        credential,
    ))
}

fn open(_: &Secrets, _: &Options) -> Result<Box<dyn Channel>> {
    let (cloud, credential) = enrolled()?;
    Ok(Box::new(Console::new(
        Https::new(credential)?,
        cloud,
        crate::time::now_ms,
    )))
}

/// The machine's masking for a held call's text: the audit log's patterns,
/// over what the guard masked already.
struct Patterns;

impl Mask for Patterns {
    fn mask(&self, text: &str) -> String {
        openmoat_audit::redact(text)
    }
}

/// One answer as the channel tells answers apart: request, approver, verdict.
type Seen = (String, String, &'static str);

pub struct Console<A: Api> {
    api: A,
    cloud: Enrolled,
    /// The requests sent in this run and not yet expired, with their expiry.
    open: BTreeMap<String, i64>,
    /// The answers already handed to the core; Cloud repeats them.
    seen: HashSet<Seen>,
    /// The answers the last poll returned, seen once the core handled them.
    last: Vec<Seen>,
    clock: fn() -> i64,
}

impl<A: Api> Console<A> {
    pub fn new(api: A, cloud: Enrolled, clock: fn() -> i64) -> Self {
        Self {
            api,
            cloud,
            open: BTreeMap::new(),
            seen: HashSet::new(),
            last: Vec::new(),
            clock,
        }
    }

    /// `held` as the protocol's request: metadata only unless the sink
    /// sends full text, limited to its `share:`, written for Cloud's version.
    pub fn request(&self, held: &Held<'_>) -> Result<ApprovalRequest> {
        let host = Host::ALL
            .iter()
            .find(|h| h.id() == held.host)
            .context("the request names an agent this build does not know")?;
        let agent = AgentId::known(host.id()).map_err(anyhow::Error::msg)?;
        let action: Option<Action> = held
            .action
            .and_then(|value| serde_json::from_value(value.clone()).ok());
        let mut request = ApprovalRequest {
            v: CURRENT,
            machine: self.cloud.machine.clone(),
            id: RequestId::new(held.id).map_err(anyhow::Error::msg)?,
            digest: CallDigest::new(held.digest).map_err(anyhow::Error::msg)?,
            created_ms: held.created_ms,
            expires_ms: held.expires_ms,
            // A rule id of another shape (none OpenMoat writes) is left out.
            rules: held
                .rules
                .iter()
                .filter_map(|r| RuleId::new(r).ok())
                .collect(),
            call: CallMetadata::of(&self.cloud.key, agent, held.session, action.as_ref())
                .map_err(anyhow::Error::msg)?,
            text: self
                .cloud
                .full_text
                .then(|| ShownText::masked(&Patterns, held.shown, held.cut)),
            deny_only: held.deny_only,
        };
        request.limit(&self.cloud.share);
        request
            .written_for(self.cloud.receiver)
            .map_err(|e| anyhow::Error::msg(format!("Cloud's protocol: {e}")))
    }
}

impl<A: Api> Channel for Console<A> {
    /// The organisation and the machine, once Cloud accepted the token.
    fn account(&mut self) -> Result<String> {
        self.api.call(CHECK_PATH, Some(&[]))?;
        Ok(format!(
            "{} (machine {})",
            crate::render::clean(&self.cloud.org),
            self.cloud.machine.as_str()
        ))
    }

    fn send(&mut self, _: &str, _: &Prompt) -> Result<()> {
        bail!("{TITLE} shows held calls on its Approvals page; it takes no messages")
    }

    fn notify(&mut self, _: &str, _: &str) -> Result<()> {
        bail!("{TITLE} shows held calls on its Approvals page; it takes no messages")
    }

    fn relay(&mut self, held: &Held<'_>) -> Result<()> {
        let body = serde_json::to_vec(&self.request(held)?).context("encoding the request")?;
        self.api.call(REQUESTS_PATH, Some(&body))?;
        self.open.insert(held.id.to_owned(), held.expires_ms);
        Ok(())
    }

    /// The answers to requests still open that the core has not had yet.
    /// No request is made while none is open.
    fn poll(&mut self, _: Duration) -> Result<Vec<Reply>> {
        let now = (self.clock)();
        self.open.retain(|_, expires| *expires > now);
        self.last.clear();
        if self.open.is_empty() {
            return Ok(Vec::new());
        }
        let body = self
            .api
            .call(ANSWERS_PATH, None)?
            .context("Cloud's answers were not read whole")?;
        let polled: ApprovalAnswers =
            read_message(&body).map_err(|e| anyhow::Error::msg(format!("Cloud's answers: {e}")))?;
        let mut out = Vec::new();
        for answer in polled.answers {
            let id = answer.id.as_str().to_owned();
            // Only this channel's members; another channel's id is no one here.
            let Some(member) = local_id(NAME, answer.approver.as_str()) else {
                continue;
            };
            let seen: Seen = (id.clone(), member.to_owned(), answer.verdict.word());
            if !self.open.contains_key(&id)
                || self.seen.contains(&seen)
                || self.last.contains(&seen)
            {
                continue;
            }
            out.push(Reply {
                from: member.to_owned(),
                answer: Some(Relayed {
                    verdict: answer.verdict,
                    id,
                    digest: answer.digest.as_str().to_owned(),
                }),
                ..Reply::default()
            });
            self.last.push(seen);
        }
        Ok(out)
    }

    fn handled(&mut self) {
        self.seen.extend(self.last.drain(..));
    }

    /// The console learns the outcome from the delivered `answers` group,
    /// not from a message.
    fn settle(&mut self, _: &Reply, _: &str) -> Result<()> {
        Ok(())
    }
}
