//! Approvals, the policy, MCP servers, prompt checks, secrets, search, the
//! shell's badges and enrolment.

use serde::Serialize;

use super::{Decision, McpServerRef, Millis, ToolKind};

/// What the approver sees of a held call's text (ADR-152 §7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ShownText {
    pub text: String,
    pub cut: bool,
    pub redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Approvers {
    pub required: u64,
    pub given: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ApprovalContext {
    pub call: Option<String>,
    pub session: Option<String>,
    pub session_calls: Option<u64>,
    pub os: Option<String>,
    pub openmoat_version: Option<String>,
    pub group: Option<String>,
    pub bundle: Option<super::BundleRef>,
    pub history: Option<serde_json::Value>,
}

/// A held call waiting for an answer from another device (ADR-078).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub id: String,
    pub digest: String,
    pub machine: String,
    pub agent: String,
    pub person: String,
    pub tool_kind: ToolKind,
    pub rules: Vec<String>,
    pub created_at: Millis,
    pub expires_at: Millis,
    /// `null` without full text.
    pub text: Option<ShownText>,
    pub reason: Option<String>,
    pub approvers: Approvers,
    pub context: ApprovalContext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ApprovalsPage {
    pub waiting: Vec<Approval>,
    /// Always empty: answers are recorded in the audit log, not listed here.
    pub answered: Vec<serde_json::Value>,
    pub answered_today: u64,
    pub expired: u64,
    pub telegram_machines: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PolicyRule {
    pub id: String,
    pub title: String,
    /// The rule's patterns, each as `<list>: <pattern>`.
    pub r#match: Vec<String>,
    pub why: String,
    /// Times it decided in the last 7 days.
    pub hits: Option<u64>,
    pub new_in_draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct BundleInfo {
    pub name: String,
    pub serial: u64,
    pub signed_by: String,
    pub key_hint: String,
    pub current: u64,
    pub machines: u64,
    pub settings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Policies {
    pub bundle: Option<BundleInfo>,
    /// Always `null`: drafts are Cloud's.
    pub draft: Option<serde_json::Value>,
    pub deny: Vec<PolicyRule>,
    pub review: Vec<PolicyRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct McpPin {
    /// The pinned definition's digest, as the lock records it (its first 16 hex digits).
    pub definition: String,
    pub tools: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PinState {
    Matches,
    Changed,
    NotPinned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct McpServer {
    pub server: McpServerRef,
    pub launch: Option<String>,
    pub machines: u64,
    pub pin: Option<McpPin>,
    pub state: PinState,
    /// Always `null`: a changed tool is named by `openmoat mcp status`.
    pub change: Option<serde_json::Value>,
    pub added: Option<serde_json::Value>,
    pub reaches: Option<serde_json::Value>,
    /// Always `null`: team decisions are Cloud's.
    pub team: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct McpPage {
    pub items: Vec<McpServer>,
    /// Always `null`: Cloud's setting.
    pub unknown_servers: Option<String>,
}

/// Prompt checks (ADR-154) are not built: there is nothing to count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PromptCheckStatus {
    /// Always `planned`.
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BrokeredSecret {
    pub id: String,
    /// The secret's id: where the value comes from is not shown.
    pub env: String,
    pub placeholder: String,
    pub host: String,
    pub scope: Vec<String>,
    pub machines: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SecretDenials {
    pub placeholder_egress: u64,
    pub token_egress: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct SecretsPage {
    pub items: Vec<BrokeredSecret>,
    pub machines_using: u64,
    pub machines: u64,
    pub denied: SecretDenials,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SearchKind {
    Machine,
    Rule,
    Session,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SearchHit {
    pub kind: SearchKind,
    pub title: String,
    pub detail: String,
    /// A console path ("policies", "sessions/<hash>").
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ShellInfo {
    /// Always `null`: a machine is not enrolled from its own console.
    pub enrol_command: Option<String>,
    pub approvals_waiting: u64,
    pub inbox: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Enrolment {
    /// The commands a person runs, one per line and never chained with `&&`:
    /// `openmoat cloud enrol` exits 0 after a "no", so a chained `openmoat
    /// doctor --accept` would re-pin other pending changes unread.
    pub command: String,
    pub waiting_for: Option<String>,
    pub connected: Option<serde_json::Value>,
    pub first: Vec<Decision>,
}
