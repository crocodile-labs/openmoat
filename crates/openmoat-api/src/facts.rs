//! What the API is built from, as the caller reads it on this machine: the
//! audit log's events through a [`Source`], and the rest as [`Facts`]
//! (inventory, lock, policy, held calls). This crate opens no file and no
//! socket; `openmoat serve` fills these from the same readers `openmoat
//! inventory`, `status` and `show` use, and the tests from fixtures.

use openmoat_audit::Event;
use openmoat_core::Policy;

use crate::model::{HookState, Protection};

/// Why a read failed; the API answers 500 with this text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError(pub String);

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SourceError {}

/// The audit log and this machine's state, read when a request needs them.
pub trait Source {
    /// Now, in milliseconds since 1970.
    fn now_ms(&self) -> i64;
    /// This machine's state; the caller may cache it for a short while.
    fn facts(&self) -> Result<Facts, SourceError>;
    /// Agents' events at or after `since_ms`, oldest first.
    fn since(&self, since_ms: i64) -> Result<Vec<Event>, SourceError>;
    /// Up to `limit` agents' events older than the event `before` (the
    /// newest when `None`), newest first.
    fn before(&self, before: Option<i64>, limit: usize) -> Result<Vec<Event>, SourceError>;
    /// Up to `limit` events newer than the event `after`, oldest first; the
    /// policy-change ledger's rows included, which the API leaves out.
    fn after(&self, after: i64, limit: usize) -> Result<Vec<Event>, SourceError>;
}

/// This machine's state.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// The `machine:` of an accepted delivery configuration; the host name
    /// is never read.
    pub machine_name: Option<String>,
    /// `macos`, `linux`, `windows`.
    pub os: String,
    pub openmoat_version: String,
    /// When these facts were read.
    pub read_ms: i64,
    pub agents: Vec<AgentFacts>,
    pub mcp_servers: Vec<McpFacts>,
    pub lock: LockFacts,
    /// The policy in force; `None` when it does not load (every call is
    /// denied then), with the reason in `policy_error`.
    pub policy: Option<Policy>,
    pub policy_error: Option<String>,
    pub team: Option<TeamFacts>,
    /// Calls held for an answer from another device (ADR-078).
    pub held: Vec<HeldCall>,
    /// The connected approval channel's id (`telegram`), if any.
    pub approval_channel: Option<String>,
    /// Other tools' hooks recorded in the agents' configurations (ADR-109).
    pub foreign_hooks: u64,
}

/// One agent OpenMoat knows, as `openmoat inventory` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentFacts {
    /// The host's id (`claude-code`).
    pub id: String,
    /// Its name (`Claude Code`).
    pub name: String,
    /// Its configuration directory is on this machine.
    pub present: bool,
    pub version: Option<String>,
    pub hook: HookState,
    pub protection: Protection,
    pub score: Option<u32>,
}

/// One MCP server definition an agent reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpFacts {
    /// The host's id of the agent that reads it.
    pub agent: String,
    pub name: String,
    pub pinned: bool,
    /// The first 16 hex digits of the pinned definition's digest.
    pub digest: Option<String>,
    /// Tools `openmoat mcp proxy` pinned, and how many it holds for a change.
    pub tools: Option<u64>,
    pub held: u64,
}

/// The policy lock (ADR-021).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LockFacts {
    pub present: bool,
    pub intact: bool,
    pub drifted: u64,
}

/// The team bundle in force (ADR-119).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamFacts {
    pub name: String,
    pub serial: u64,
    pub signer: String,
}

/// A call held for a remote answer, as the guard's signed request names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldCall {
    /// 32 lowercase hex digits.
    pub id: String,
    /// 64 lowercase hex digits.
    pub digest: String,
    /// The host's id of the agent.
    pub host: String,
    pub session: String,
    pub tool: String,
    pub rules: Vec<String>,
    /// The masked text the approver is shown.
    pub shown: String,
    pub cut: bool,
    pub redacted: bool,
    pub created_ms: i64,
    pub expires_ms: i64,
}
