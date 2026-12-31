//! The Cloud sink's body (ADR-152 decisions 4 and 5, ADR-153): the events a
//! run read, already masked and trimmed by `delivery::pack`, as one
//! `openmoat-protocol` `DecisionBatch`.
//!
//! - Metadata only unless the sink says `full_text: true`: the agent's id,
//!   the tool kind, keyed hashes of the session and the action under the
//!   organisation key, the verdict, the rule ids, the event's id and time.
//! - Only what `share:` allows: the batch is limited to the sink's groups,
//!   then written for the protocol version Cloud wrote at enrolment, so a
//!   Cloud at 1.0 gets none of 1.1's fields, and one at 1.1 none of 1.2's.
//! - The v1.1 groups `share:` turns on, each worked out only when it is on
//!   and Cloud reads 1.1 (ADR-167): taint steps (`taint.rs`), each call's
//!   repository hash (`identities`, with the sink's `repository_salt`) and
//!   MCP server's keyed name (`identities`; the name itself only with
//!   `share_names: true` too), the session starts and ends the guard marked (`sessions`), and Claude
//!   Code's token totals (`usage.rs`, which alone opens a transcript).
//! - The v1.2 groups (ADR-169), only when Cloud reads 1.2: each call's check
//!   time, the guard's monotonic decision time the audit log keeps
//!   (`check_time`); the answers to held calls the approvals listener
//!   recorded beside its rows (`answers`); and of each model's input, the
//!   tokens written to a cache (with `usage`).
//! - An event no agent's hook recorded (OpenMoat's own delivery records) is
//!   not sent: it has no agent id. An action cut to fit a request no longer
//!   reads as an action, so it goes without its kind and hash.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context as _, Result};
use openmoat_audit::delivery::{Delivered, Gap};
use openmoat_audit::{EventId as AuditId, HeldOutcome, Store};
use openmoat_core::{Action, Verdict};
use openmoat_hosts::Host;
use openmoat_protocol::decision::{
    CallMetadata, DecisionBatch, Events, FullEvent, FullText, Gap as CloudGap, MetadataEvent,
};
use openmoat_protocol::held::{AnswerChannel, AnswerOutcome, HeldAnswer};
use openmoat_protocol::ids::{AgentId, EventId, MachineId, RuleId};
use openmoat_protocol::names::{DisplayName, Names};
use openmoat_protocol::repository::{RepositoryHash, RepositoryKey};
use openmoat_protocol::session::{SessionEvent, SessionUsage, TaintStep};
use openmoat_protocol::{
    CURRENT, Group, Limit as _, Mask, McpServerHash, Message as _, OrgKey, RequestHash,
    SessionHash, V1_1, V1_2, Version,
};

use super::config::CloudSink;
use crate::home::Home;

pub(crate) mod inventory;
mod taint;
mod usage;

/// The machine's masking for full text: the audit log's patterns, on records
/// `pack` masked with the policy's and the sink's own values already.
struct Patterns;

impl Mask for Patterns {
    fn mask(&self, text: &str) -> String {
        openmoat_audit::redact(text)
    }
}

/// The protocol's id of the audit log's row `row`; a row id is never
/// negative, and one that were is refused.
fn event_id(row: i64) -> Result<EventId, openmoat_protocol::ProtocolError> {
    EventId::new(u64::try_from(row).unwrap_or(0))
}

/// What a Cloud sink sends with: its settings, the organisation key, the
/// machine's id and the version Cloud reads.
pub struct CloudBody {
    pub settings: CloudSink,
    pub key: OrgKey,
    pub machine: MachineId,
    pub receiver: Version,
    /// The state directory: the policy the taint steps are classified with,
    /// the audit log's session marks, where Claude Code's files are.
    pub home: Home,
}

/// What the groups add to one batch's events, by event.
#[derive(Default)]
struct Added {
    taint: HashMap<AuditId, Vec<TaintStep>>,
    repositories: HashMap<String, Option<RepositoryHash>>,
    /// The MCP servers a person accepted for each agent that called one.
    servers: HashMap<Host, Vec<String>>,
}

impl CloudBody {
    /// The batch of `records` and `gaps`, as JSON.
    pub fn body(&self, records: &[Delivered], gaps: &[Gap], now_ms: i64) -> Result<Vec<u8>> {
        let mut added = Added::default();
        if self.on(Group::Taint) {
            added.taint = taint::steps(&self.home, records);
        }
        if self.on(Group::Identities) {
            added.repositories = self.repositories(records)?;
        }
        let mut metadata = Vec::new();
        let mut full = Vec::new();
        for record in records {
            let Some((event, action)) = self.event(record, &mut added)? else {
                continue;
            };
            if self.settings.full_text {
                let text = FullText::masked(
                    &Patterns,
                    &record.tool,
                    record.cwd.as_deref(),
                    action.as_ref(),
                    &record.reasons,
                )
                .map_err(anyhow::Error::msg)?;
                full.push(FullEvent {
                    metadata: event,
                    text,
                });
            } else {
                metadata.push(event);
            }
        }
        let events = if self.settings.full_text {
            Events::FullText(full)
        } else {
            Events::MetadataOnly(metadata)
        };
        let gaps = gaps
            .iter()
            .map(|g| {
                Ok(CloudGap {
                    first: event_id(g.first.0)?,
                    last: event_id(g.last.0)?,
                    count: g.count,
                    reason: g.reason,
                })
            })
            .collect::<Result<Vec<_>, openmoat_protocol::ProtocolError>>()
            .map_err(anyhow::Error::msg)?;
        let mut batch = DecisionBatch::new(self.machine.clone(), now_ms, events, gaps);
        if self.on(Group::Sessions) {
            batch.sessions = self.sessions(records)?;
        }
        if self.on(Group::Usage) {
            batch.usage = self.usage(records, now_ms)?;
        }
        if self.on(Group::Answers) {
            batch.answers = self.answers(records)?;
        }
        batch.limit(&self.settings.share);
        let batch = batch.written_for(self.receiver).map_err(|e| {
            anyhow::Error::msg(format!("OpenMoat Cloud's protocol {}: {e}", self.receiver))
        })?;
        serde_json::to_vec(&batch).context("encoding the Cloud batch")
    }

    /// `record` as a metadata event, and its action when it reads as one;
    /// `None` for a record no agent's hook made.
    fn event(
        &self,
        record: &Delivered,
        added: &mut Added,
    ) -> Result<Option<(MetadataEvent, Option<Action>)>> {
        let Some(host) = Host::ALL.iter().find(|h| h.id() == record.host) else {
            return Ok(None);
        };
        let agent = AgentId::known(host.id()).map_err(anyhow::Error::msg)?;
        let action: Option<Action> = serde_json::from_value(record.action.clone()).ok();
        let mut call = CallMetadata::of(&self.key, agent, &record.session_id, action.as_ref())
            .map_err(anyhow::Error::msg)?;
        call.repository = record
            .cwd
            .as_ref()
            .and_then(|cwd| added.repositories.get(cwd).cloned().flatten());
        if self.on(Group::Identities)
            && let Some(Action::McpTool { name, .. }) = &action
        {
            let pinned = added
                .servers
                .entry(*host)
                .or_insert_with(|| crate::mcp::pinned_names(&self.home, *host));
            self.name_server(&mut call, *host, name, pinned);
        }
        let verdict: Verdict =
            serde_json::from_value(serde_json::Value::String(record.verdict.clone()))
                .context("reading a recorded verdict")?;
        let event = MetadataEvent {
            id: event_id(record.id.0).map_err(anyhow::Error::msg)?,
            ts_ms: record.ts_ms,
            call,
            verdict,
            // A rule id of another shape (none OpenMoat writes) is left out.
            rules: record
                .rules
                .iter()
                .filter_map(|r| RuleId::new(r).ok())
                .collect(),
            taint: added.taint.remove(&record.id).unwrap_or_default(),
            // Team bundles have no shadow rules yet (ADR-155 decision 6): none matched.
            shadow: Vec::new(),
            // 0 from a writer that decides no call (the approvals listener,
            // delivery's own rows); `limit` drops it unless `check_time` is on.
            check_us: u64::try_from(record.latency_us).ok().filter(|us| *us > 0),
        };
        Ok(Some((event, action)))
    }

    /// Name in `call` the MCP server `tool` belongs to: the one of `pinned`,
    /// as `host`'s configuration names it, or the server part of the tool's
    /// name. Its display name goes only when a policy rule on
    /// `mcp__<name>__*` matches the call: a rule made from a name the host
    /// spells otherwise would match nothing.
    fn name_server(&self, call: &mut CallMetadata, host: Host, tool: &str, pinned: &[String]) {
        let Some(server) = crate::mcp::owner(host, tool, pinned.iter().map(String::as_str))
            .or_else(|| crate::mcp::server_in(tool))
        else {
            return;
        };
        call.mcp_server = McpServerHash::of(&self.key, server).ok();
        call.names = self
            .settings
            .share
            .names()
            .filter(|_| tool.starts_with(&format!("mcp__{server}__")))
            .and_then(|names| DisplayName::masked(names, &Patterns, server))
            .map(|server| Names {
                repository: None,
                mcp_server: Some(server),
            });
    }

    /// Whether `group` is on and Cloud reads what it adds: off, nothing of
    /// it is worked out, so a transcript is never opened for `usage` off.
    fn on(&self, group: Group) -> bool {
        let since = match group {
            Group::CheckTime | Group::Answers => V1_2,
            _ => V1_1,
        };
        self.settings.share.has(group) && CURRENT.negotiate(self.receiver).is_ok_and(|v| v >= since)
    }

    /// The repository hash of each working directory of `records`, from its
    /// `origin` remote; none without the sink's `repository_salt`.
    fn repositories(
        &self,
        records: &[Delivered],
    ) -> Result<HashMap<String, Option<RepositoryHash>>> {
        let Some(salt) = &self.settings.repository_salt else {
            return Ok(HashMap::new());
        };
        let key = RepositoryKey::derive(&self.key, salt).map_err(anyhow::Error::msg)?;
        let user_home = crate::home::user_home()?;
        let cwds: BTreeSet<&String> = records.iter().filter_map(|r| r.cwd.as_ref()).collect();
        Ok(cwds
            .into_iter()
            .map(|cwd| {
                let hash =
                    crate::project_settings::git_config::origin_url(Path::new(cwd), &user_home)
                        .and_then(|remote| RepositoryHash::of_remote(&key, &remote).ok());
                (cwd.clone(), hash)
            })
            .collect())
    }

    /// The session starts and ends among `records`, as the guard marked them.
    fn sessions(&self, records: &[Delivered]) -> Result<Vec<SessionEvent>> {
        let (Some(first), Some(last)) = (records.first(), records.last()) else {
            return Ok(Vec::new());
        };
        let store = Store::open_read_only(&self.home.audit_path())?;
        let marks = store.session_marks(AuditId(first.id.0.saturating_sub(1)), last.id)?;
        let mut out = Vec::new();
        for record in records {
            let (Some(mark), Some(host)) = (
                marks.get(&record.id),
                Host::ALL.iter().find(|h| h.id() == record.host),
            ) else {
                continue;
            };
            out.push(SessionEvent {
                session: SessionHash::of(&self.key, &record.session_id)
                    .map_err(anyhow::Error::msg)?,
                agent: AgentId::known(host.id()).map_err(anyhow::Error::msg)?,
                ts_ms: record.ts_ms,
                edge: mark.edge,
                cause: mark.cause,
                under_run: mark.under_run,
                strict: mark.strict,
            });
        }
        Ok(out)
    }

    /// The token totals per model of the sessions of `records` whose host
    /// writes transcripts that carry them ([`HostSpec::transcripts`]; Claude
    /// Code alone, ADR-153 decision 5). A host's transcripts are read only
    /// when one of its sessions is in `records`.
    ///
    /// [`HostSpec::transcripts`]: openmoat_hosts::HostSpec::transcripts
    fn usage(&self, records: &[Delivered], now_ms: i64) -> Result<Vec<SessionUsage>> {
        let sessions: BTreeSet<(&str, &str)> = records
            .iter()
            .map(|r| (r.host.as_str(), r.session_id.as_str()))
            .collect();
        let mut transcripts = usage::Transcripts::open(&self.settings.delivery_dir);
        let mut out = Vec::new();
        for host in Host::ALL {
            let Some(folder) = host.spec().transcripts else {
                continue;
            };
            let mine: Vec<&str> = sessions
                .iter()
                .filter(|(id, _)| *id == host.id())
                .map(|(_, session)| *session)
                .collect();
            if mine.is_empty() {
                continue;
            }
            let dir = crate::install::HostConfig::for_host(&self.home, host)?
                .dir
                .join(folder);
            let agent = AgentId::known(host.id()).map_err(anyhow::Error::msg)?;
            for session in mine {
                let hash = SessionHash::of(&self.key, session).map_err(anyhow::Error::msg)?;
                for (model, t) in transcripts.totals(&dir, session, now_ms) {
                    out.push(SessionUsage {
                        session: hash.clone(),
                        agent: agent.clone(),
                        ts_ms: now_ms,
                        model: Some(model),
                        input: Some(t.input),
                        output: Some(t.output),
                        cached: Some(t.cached),
                        cache_write: Some(t.cache_write),
                        // A transcript has no reasoning count: not reported.
                        reasoning: None,
                    });
                }
            }
        }
        transcripts.save()?;
        Ok(out)
    }

    /// The answers the approvals listener recorded beside `records`' rows:
    /// the channel's registered name and the outcome, never who answered.
    fn answers(&self, records: &[Delivered]) -> Result<Vec<HeldAnswer>> {
        let (Some(first), Some(last)) = (records.first(), records.last()) else {
            return Ok(Vec::new());
        };
        // A log from before the answers table has none: the lookup reads empty.
        let store = Store::open_read_only(&self.home.audit_path())?;
        let by_id: HashMap<AuditId, &Delivered> = records.iter().map(|r| (r.id, r)).collect();
        let mut out = Vec::new();
        for (id, answered_ms, held) in
            store.held_answers_between(AuditId(first.id.0.saturating_sub(1)), last.id)?
        {
            let Some(record) = by_id.get(&id) else {
                continue;
            };
            let Some(host) = Host::ALL.iter().find(|h| h.id() == record.host) else {
                continue;
            };
            let (Ok(request), Ok(session), Ok(agent)) = (
                RequestHash::of(&self.key, &held.request_id),
                SessionHash::of(&self.key, &record.session_id),
                AgentId::known(host.id()),
            ) else {
                continue;
            };
            out.push(HeldAnswer {
                request,
                session,
                agent,
                channel: AnswerChannel::named(&held.channel),
                outcome: match held.outcome {
                    HeldOutcome::Approved => AnswerOutcome::Approved,
                    HeldOutcome::Denied => AnswerOutcome::Denied,
                    HeldOutcome::Expired => AnswerOutcome::Expired,
                },
                held_ms: held.held_ms,
                answered_ms,
                rules: held
                    .rules
                    .iter()
                    .filter_map(|r| RuleId::new(r).ok())
                    .collect(),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
