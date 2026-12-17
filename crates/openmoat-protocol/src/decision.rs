//! Decision events, as `openmoat audit deliver` sends them to Cloud (ADR-152
//! decisions 4 and 5).
//!
//! The default is **metadata only**: [`MetadataEvent`] tells a console that a
//! call happened and how it was decided, and nothing of what it did. Its
//! fields are an [`AgentId`] built only from a static host id, the kind of
//! tool, keyed hashes of the session and of the action, the verdict, rule ids,
//! the event's id and its time. None of these types can hold a command's text,
//! a path, a host name, a file's contents or a secret.
//!
//! A machine whose accepted `delivery.yaml` says so sends **full text**
//! instead: each [`FullEvent`] is the same metadata and a [`FullText`], built
//! only through a [`Mask`].

use openmoat_core::{Action, Decision, Kind, Verdict};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::held::HeldAnswer;
use crate::ids::{AgentId, EventId, MachineId, RuleId};
use crate::keyed::{CommandHash, McpServerHash, OrgKey, SessionHash};
use crate::names::Names;
use crate::repository::RepositoryHash;
use crate::session::{SessionEvent, SessionUsage, ShadowMatch, TaintStep};
use crate::version::{CURRENT, Version};
use crate::{Mask, ProtocolError};

/// The kind of tool a call used, as policy files name it (`shell`,
/// `fs.read`, `mcp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToolKind(pub Kind);

impl Serialize for ToolKind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0.as_str())
    }
}

impl<'de> Deserialize<'de> for ToolKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map(Self).map_err(serde::de::Error::custom)
    }
}

#[cfg(any(test, feature = "schema"))]
impl schemars::JsonSchema for ToolKind {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ToolKind".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
        schemars::json_schema!({
            "description": "The kind of tool, as policy files name it.",
            "type": "string",
            "enum": kinds,
        })
    }
}

/// The verdict: `allow`, `defer`, `review` or `deny` (docs/POLICY.md).
#[cfg(any(test, feature = "schema"))]
#[derive(schemars::JsonSchema)]
#[schemars(rename = "Verdict", rename_all = "lowercase")]
#[expect(dead_code, reason = "describes `Verdict` for the schema only")]
pub(crate) enum VerdictSchema {
    Allow,
    Defer,
    Review,
    Deny,
}

/// What a console may know of one call: who made it and of what kind, keyed
/// hashes of its session and its action, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CallMetadata {
    /// The agent that made the call.
    pub agent: AgentId,
    /// The kind of tool; `null` for a tool OpenMoat does not govern.
    pub tool_kind: Option<ToolKind>,
    /// The keyed hash of the agent's session id.
    pub session: SessionHash,
    /// The keyed hash of the call's action; `null` for an ungoverned tool.
    pub command: Option<CommandHash>,
    /// v1.1, group `identities`: the keyed hash of the repository the call
    /// ran in (its `origin` remote), never of its path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<RepositoryHash>,
    /// v1.1, group `identities`: the same repository under the previous
    /// salt, during a rotation's overlap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_previous: Option<RepositoryHash>,
    /// v1.1, group `identities`: the keyed hash of the MCP server called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_server: Option<McpServerHash>,
    /// v1.1, `share_names: true` only: the repository's and server's
    /// display names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<Names>,
}

impl CallMetadata {
    /// The metadata of a call `agent` made in session `session_id`, doing
    /// `action` (`None` for an ungoverned tool). The session id and the
    /// action are hashed under `key`; neither is kept.
    pub fn of(
        key: &OrgKey,
        agent: AgentId,
        session_id: &str,
        action: Option<&Action>,
    ) -> Result<Self, ProtocolError> {
        Ok(Self {
            agent,
            tool_kind: action.map(|a| ToolKind(a.kind())),
            session: SessionHash::of(key, session_id)?,
            command: action.map(|a| CommandHash::of(key, a)).transpose()?,
            repository: None,
            repository_previous: None,
            mcp_server: None,
            names: None,
        })
    }
}

/// One decided call, metadata only: the default event a machine sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MetadataEvent {
    /// The event's id in the machine's audit log.
    pub id: EventId,
    /// When it was recorded, in milliseconds since 1970.
    pub ts_ms: i64,
    /// The call.
    pub call: CallMetadata,
    /// The verdict.
    #[cfg_attr(any(test, feature = "schema"), schemars(with = "VerdictSchema"))]
    pub verdict: Verdict,
    /// The ids of the rules that decided it. The decision's reasons, which
    /// can name a path or a host, are not sent.
    pub rules: Vec<RuleId>,
    /// v1.1, group `taint`: how this call made its session stricter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taint: Vec<TaintStep>,
    /// v1.1, group `team`: the team bundle's shadow rules that matched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shadow: Vec<ShadowMatch>,
    /// v1.2, group `check_time`: how long the guard took to decide the call,
    /// in microseconds, on a monotonic clock; absent when not measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_us: Option<u64>,
}

impl MetadataEvent {
    /// Event `id`, recorded at `ts_ms`, of `call` decided as `decision`.
    pub fn of(
        id: EventId,
        ts_ms: i64,
        call: CallMetadata,
        decision: &Decision,
    ) -> Result<Self, ProtocolError> {
        Ok(Self {
            id,
            ts_ms,
            call,
            verdict: decision.verdict,
            rules: decision
                .rules
                .iter()
                .map(|r| RuleId::new(r))
                .collect::<Result<_, _>>()?,
            taint: Vec::new(),
            shadow: Vec::new(),
            check_us: None,
        })
    }
}

/// What a full-text event adds to the metadata: the call's text, every
/// string masked by the machine before it is sent (`FullText::masked`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FullText {
    /// The tool's name as the agent spells it.
    tool: String,
    /// The working directory, when the agent sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cwd: Option<String>,
    /// The action as OpenMoat records it; `null` for an ungoverned tool.
    action: Option<Value>,
    /// The decision's reasons.
    reasons: Vec<String>,
}

impl FullText {
    /// The text of a call: `tool`, `cwd`, `action` and the `reasons` it was
    /// decided for, with every string passed through `mask`.
    pub fn masked(
        mask: &dyn Mask,
        tool: &str,
        cwd: Option<&str>,
        action: Option<&Action>,
        reasons: &[String],
    ) -> Result<Self, ProtocolError> {
        let action = action
            .map(|a| serde_json::to_value(a).map(|v| mask_value(mask, v)))
            .transpose()
            .map_err(|_| ProtocolError::Encode("the call's action"))?;
        Ok(Self {
            tool: mask.mask(tool),
            cwd: cwd.map(|c| mask.mask(c)),
            action,
            reasons: reasons.iter().map(|r| mask.mask(r)).collect(),
        })
    }

    /// The tool's name.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// The working directory.
    #[must_use]
    pub fn cwd(&self) -> Option<&str> {
        self.cwd.as_deref()
    }

    /// The action.
    #[must_use]
    pub fn action(&self) -> Option<&Value> {
        self.action.as_ref()
    }

    /// The reasons.
    #[must_use]
    pub fn reasons(&self) -> &[String] {
        &self.reasons
    }
}

/// `value` with every string in it (object keys excepted) masked.
fn mask_value(mask: &dyn Mask, value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(mask.mask(&text)),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|v| mask_value(mask, v)).collect())
        }
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k, mask_value(mask, v)))
                .collect(),
        ),
        other => other,
    }
}

/// One decided call with its text: what a machine that opted in sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FullEvent {
    /// The same metadata a metadata-only event carries.
    pub metadata: MetadataEvent,
    /// The call's masked text.
    pub text: FullText,
}

/// A batch's events: all metadata only, or all with their text. One batch
/// never mixes them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Events {
    /// The default (ADR-152 decision 4).
    MetadataOnly(Vec<MetadataEvent>),
    /// Opted in by the machine's accepted `delivery.yaml` (decision 5).
    FullText(Vec<FullEvent>),
}

/// Why events of the log are missing from what a sink received.
///
/// The webhook and OTLP bodies of live delivery (ADR-081, `openmoat-audit`)
/// and Cloud's batches name gaps with this one type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum GapReason {
    /// The sink fell further behind than its `max_backlog`: the oldest events
    /// beyond it stay in the local log and in `openmoat audit export`.
    BacklogFull,
    /// The sink refused the event as too large (HTTP 413) even sent alone and
    /// trimmed; it stays in the local log.
    TooLarge,
    /// An OTLP collector accepted the request but rejected this many of its
    /// log records, which it says must not be sent again; the gap spans the
    /// request, as the collector does not say which ones.
    Rejected,
}

/// Events of the log the receiver will never get, said in the next batch
/// instead of being left out unseen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Gap {
    /// First event id skipped.
    pub first: EventId,
    /// Last event id skipped.
    pub last: EventId,
    /// How many events lie between them.
    pub count: u64,
    /// Why they were skipped.
    pub reason: GapReason,
}

/// What one request from `openmoat audit deliver` to Cloud carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DecisionBatch {
    /// The protocol version.
    pub v: Version,
    /// The sending machine.
    pub machine: MachineId,
    /// When the batch was sent, in milliseconds since 1970.
    pub sent_ms: i64,
    /// The events, in the log's order.
    pub events: Events,
    /// Events skipped since the last batch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// v1.1, group `sessions`: sessions started or ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<SessionEvent>,
    /// v1.1, group `usage`: models and token counts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usage: Vec<SessionUsage>,
    /// v1.2, group `answers`: held calls answered or expired on the machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<HeldAnswer>,
}

impl DecisionBatch {
    /// A batch of `events` from `machine` at `sent_ms`, at [`CURRENT`].
    #[must_use]
    pub fn new(machine: MachineId, sent_ms: i64, events: Events, gaps: Vec<Gap>) -> Self {
        Self {
            v: CURRENT,
            machine,
            sent_ms,
            events,
            gaps,
            sessions: Vec::new(),
            usage: Vec::new(),
            answers: Vec::new(),
        }
    }
}
