//! Decisions and what is built from them: the inbox, findings, analytics,
//! usage, sessions and live activity.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{CallText, Millis, Protection, Range, ToolKind, Verdict, VerdictCounts};

/// One decision this machine made.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    /// The audit log's event id.
    pub id: String,
    pub at: Millis,
    pub machine: String,
    /// The agent's name (`Claude Code`).
    pub agent: String,
    pub tool_kind: ToolKind,
    /// The tool's name as the agent spells it; with full text only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    pub call: CallText,
    pub verdict: Verdict,
    pub rules: Vec<String>,
    /// The keyed hash of the agent's session id.
    pub session: String,
    pub check_ms: f64,
    /// The deciding rule's title, from this machine's policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FirstMachine {
    pub name: String,
    pub at: Millis,
}

/// What the "Get set up" card reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SetupState {
    pub machines: u64,
    pub installed_on: Option<String>,
    pub first_machine: Option<FirstMachine>,
    pub first_decision_at: Option<Millis>,
    /// Always `null` here: no one joins a machine.
    pub joined: Option<u64>,
    pub slack_connected: bool,
}

/// One day of a "Calls checked" chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DayBucket {
    pub start: Millis,
    /// Allowed and deferred calls together.
    pub allow: u64,
    pub review: u64,
    pub deny: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum InboxPriority {
    P1,
    P2,
    P3,
}

/// An MCP server by its keyed hash, and its name with full text on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct McpServerRef {
    pub id: String,
    pub name: Option<String>,
}

/// A held call as the inbox lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct InboxCall {
    pub id: String,
    pub digest: String,
    pub rule: String,
    pub machine: String,
    pub agent: String,
    pub person: String,
    pub call: String,
    pub expires_at: Millis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AgentOn {
    pub agent: String,
    pub machine: String,
}

/// What one inbox item is about. The local console sends the kinds one
/// machine has; Cloud's (rollouts, silent machines, cases) never.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum InboxWhat {
    Approvals {
        calls: Vec<InboxCall>,
    },
    McpNew {
        server: McpServerRef,
        person: String,
        machine: String,
        agent: String,
        tools: u64,
    },
    Unprotected {
        agents: Vec<AgentOn>,
    },
    Drift {
        machines: Vec<String>,
    },
}

/// One thing that needs a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InboxItem {
    pub id: String,
    pub priority: InboxPriority,
    pub mine: bool,
    #[serde(flatten)]
    pub what: InboxWhat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Week {
    pub from: Millis,
    pub stopped: u64,
    pub answered: u64,
    pub median_answer_ms: Option<u64>,
    pub in_policy: u64,
    pub machines: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BundleRef {
    pub name: String,
    pub serial: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InboxAgent {
    pub name: String,
    pub machine: String,
    pub protection: Protection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Inbox {
    /// Always `personal`: one person's machine.
    pub workspace: String,
    pub setup: SetupState,
    pub items: Vec<InboxItem>,
    pub week: Week,
    pub bundle: Option<BundleRef>,
    pub agents: Vec<InboxAgent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    High,
    Medium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FindingType {
    Secrets,
    SupplyChain,
    InjectedInput,
    Mcp,
    Integrity,
}

impl FindingType {
    pub const ALL: [Self; 5] = [
        Self::Secrets,
        Self::SupplyChain,
        Self::InjectedInput,
        Self::Mcp,
        Self::Integrity,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Secrets => "secrets",
            Self::SupplyChain => "supply-chain",
            Self::InjectedInput => "injected-input",
            Self::Mcp => "mcp",
            Self::Integrity => "integrity",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == text)
    }
}

/// A denied or held call, for review.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: FindingType,
    pub decision: Decision,
    /// Always `open`: the local console marks nothing.
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FindingCounts {
    pub needs_review: u64,
    pub reviewed: u64,
    pub all: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct FindingsPage {
    pub items: Vec<Finding>,
    pub counts: FindingCounts,
    pub last_event_at: Option<Millis>,
}

/// Hits of one rule, and per agent, person, model and repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RuleActivity {
    pub rule: String,
    pub verdict: Verdict,
    pub hits: u64,
    pub by: BTreeMap<String, BTreeMap<String, u64>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeverityRow {
    pub level: String,
    pub count: u64,
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    pub range: Range,
    pub checked: u64,
    pub checked_change: Option<f64>,
    pub denied: u64,
    pub denied_rules: u64,
    pub held: u64,
    pub median_answer_ms: Option<u64>,
    pub median_answer_change_ms: Option<i64>,
    pub reviews_per_active_hour: Option<f64>,
    pub in_policy: u64,
    pub machines: u64,
    pub days: Vec<DayBucket>,
    /// `agent`, `person`, `model` and `repository`: each breakdown's columns.
    pub columns: BTreeMap<String, Vec<String>>,
    pub rules: Vec<RuleActivity>,
    pub severity: Vec<SeverityRow>,
}

/// Token counts; each `null` when not reported, never 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TokenCounts {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cached: Option<u64>,
    pub reasoning: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UsageAgent {
    pub agent: String,
    pub model: bool,
    pub tokens: bool,
    pub machines: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UsageRow {
    pub name: String,
    pub sessions: u64,
    #[serde(flatten)]
    pub tokens: TokenCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UsageDay {
    pub start: Millis,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CiCount {
    pub runners: u64,
    pub runs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UsageReport {
    pub range: Range,
    pub agents: Vec<UsageAgent>,
    pub totals: TokenCounts,
    pub days: Vec<UsageDay>,
    /// `model`, `person`, `agent` and `ci`.
    pub by: BTreeMap<String, Vec<UsageRow>>,
    pub ci: CiCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Taint {
    Clean,
    Untrusted,
    Private,
    PrivateUntrusted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    /// The session's keyed hash.
    pub id: String,
    pub agent: String,
    /// `null`: this machine records no model.
    pub model: Option<String>,
    pub machine: String,
    pub person: String,
    pub started_at: Millis,
    pub last_call_at: Millis,
    pub live: bool,
    pub calls: u64,
    pub verdicts: VerdictCounts,
    pub taint: Taint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SessionsPage {
    pub items: Vec<SessionRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TimelineBucket {
    pub start: Millis,
    pub allow: u64,
    pub review: u64,
    pub deny: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FilesWritten {
    pub written: u64,
    pub hashes: Vec<String>,
}

/// A repository by its keyed hash, and its name where names are shared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RepositoryRef {
    pub hash: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SessionDetail {
    pub session: SessionRow,
    pub agent_version: String,
    pub protection: Protection,
    pub os: String,
    pub full_text: bool,
    /// `null`: this machine records no repository identity (protocol v1.1
    /// group `identities`).
    pub repository: Option<RepositoryRef>,
    pub timeline: Vec<TimelineBucket>,
    pub events: Vec<Decision>,
    /// `null`: this machine records no taint steps (protocol v1.1 group
    /// `taint`), so the console says so rather than show an empty chain.
    pub taint: Option<Vec<serde_json::Value>>,
    pub files: FilesWritten,
    /// `null`: no agent here reports usage to OpenMoat.
    pub usage: Option<TokenCounts>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DecisionsPage {
    pub items: Vec<Decision>,
    /// The cursor of the next, older page; `null` at the end.
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct LiveSummary {
    pub today: VerdictCounts,
    pub per_minute: f64,
}
