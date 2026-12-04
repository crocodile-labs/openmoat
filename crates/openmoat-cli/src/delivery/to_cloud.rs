//! The Cloud sink's body (ADR-152 decisions 4 and 5, ADR-153): the events a
//! run read, already masked and trimmed by `delivery::pack`, as one
//! `openmoat-protocol` `DecisionBatch`.
//!
//! - Metadata only unless the sink says `full_text: true`: the agent's id,
//!   the tool kind, keyed hashes of the session and the action under the
//!   organisation key, the verdict, the rule ids, the event's id and time.
//! - Only what `share:` allows: the batch is limited to the sink's groups,
//!   then written for the protocol version Cloud wrote at enrolment, so a
//!   Cloud at 1.0 gets none of 1.1's fields.
//! - An event no agent's hook recorded (OpenMoat's own delivery records) is
//!   not sent: it has no agent id. An action cut to fit a request no longer
//!   reads as an action, so it goes without its kind and hash.

use anyhow::{Context as _, Result};
use openmoat_audit::delivery::{Delivered, Gap};
use openmoat_core::{Action, Verdict};
use openmoat_hosts::Host;
use openmoat_protocol::decision::{
    CallMetadata, DecisionBatch, Events, FullEvent, FullText, Gap as CloudGap, MetadataEvent,
};
use openmoat_protocol::ids::{AgentId, EventId, MachineId, RuleId};
use openmoat_protocol::{Limit as _, Mask, Message as _, OrgKey, Version};

use super::config::CloudSink;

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
}

impl CloudBody {
    /// The batch of `records` and `gaps`, as JSON.
    pub fn body(&self, records: &[Delivered], gaps: &[Gap], now_ms: i64) -> Result<Vec<u8>> {
        let mut metadata = Vec::new();
        let mut full = Vec::new();
        for record in records {
            let Some((event, action)) = self.event(record)? else {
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
        batch.limit(&self.settings.share);
        let batch = batch.written_for(self.receiver).map_err(|e| {
            anyhow::Error::msg(format!("OpenMoat Cloud's protocol {}: {e}", self.receiver))
        })?;
        serde_json::to_vec(&batch).context("encoding the Cloud batch")
    }

    /// `record` as a metadata event, and its action when it reads as one;
    /// `None` for a record no agent's hook made.
    fn event(&self, record: &Delivered) -> Result<Option<(MetadataEvent, Option<Action>)>> {
        let Some(host) = Host::ALL.iter().find(|h| h.id() == record.host) else {
            return Ok(None);
        };
        let agent = AgentId::known(host.id()).map_err(anyhow::Error::msg)?;
        let action: Option<Action> = serde_json::from_value(record.action.clone()).ok();
        let call = CallMetadata::of(&self.key, agent, &record.session_id, action.as_ref())
            .map_err(anyhow::Error::msg)?;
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
            taint: Vec::new(),
            shadow: Vec::new(),
        };
        Ok(Some((event, action)))
    }
}
