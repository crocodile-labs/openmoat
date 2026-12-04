//! One machine's state as Cloud receives it, from `openmoat inventory
//! --deliver` (ADR-119, ADR-152 decision 1).
//!
//! The same facts `openmoat inventory` reads, with what could name a path, a
//! host or a person left out: no MCP server's name, file or package, no
//! policy error text, no machine name (the machine is its [`MachineId`]).
//! Counts, states, versions and digests remain.

use serde::{Deserialize, Serialize};

use crate::ids::{AgentId, MachineId, PackName, Platform, ReleaseVersion, Sha256Hex};
use crate::keyed::McpServerHash;
use crate::version::Version;

/// How an agent is protected on the machine (ADR-108): the tier its calls
/// pass through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Tier {
    /// OpenMoat's hook, and the agent's own sandbox enforcing the policy.
    HookAndOsSandbox,
    /// The agent is started through `openmoat run` (ADR-106).
    OpenmoatRun,
    /// OpenMoat's hook alone.
    HookOnly,
    /// Not protected.
    None,
}

/// One agent OpenMoat knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AgentState {
    /// The agent.
    pub agent: AgentId,
    /// Its configuration directory is on the machine.
    pub present: bool,
    /// The version its program reports.
    pub version: Option<ReleaseVersion>,
    /// OpenMoat's hook or plugin is installed for it, and current.
    pub hook_installed: bool,
    /// The tier its calls pass through.
    pub tier: Tier,
    /// The tier's protection score (ADR-108), when it has one.
    pub score: Option<u32>,
    /// Whether it meets the level the policy requires (ADR-064), when the
    /// policy requires one.
    pub required_met: Option<bool>,
}

/// Where the policy comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PolicySource {
    /// The person's own.
    Local,
    /// A team bundle the machine joined (ADR-119).
    Team,
}

/// The team bundle a machine joined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TeamState {
    /// The team's name.
    pub name: PackName,
    /// The bundle's serial.
    pub serial: u64,
    /// SHA-256 of the bundle's manifest: the whole bundle's identity.
    pub manifest_sha256: Sha256Hex,
    /// v1.1, group `team`: a verified newer serial waiting for a person's
    /// `team update`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_serial: Option<u64>,
}

/// The policy in force.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PolicyState {
    /// SHA-256 of `policy.yaml`.
    pub sha256: Option<Sha256Hex>,
    /// Whether it loads; every call is denied when it does not.
    pub loads: bool,
    /// Where it comes from.
    pub source: PolicySource,
    /// The team bundle, when one is joined.
    pub team: Option<TeamState>,
    /// The packs installed.
    pub packs: Vec<PackName>,
    /// Rules that deny.
    pub deny_rules: u32,
    /// Rules that allow.
    pub allow_rules: u32,
    /// Rules that hold a call for review.
    pub review_rules: u32,
}

/// The policy lock (invariant 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LockState {
    /// `policy.lock` exists.
    pub present: bool,
    /// Every pinned file matches.
    pub intact: bool,
    /// Files pinned.
    pub pinned: u32,
    /// Pinned files that changed.
    pub drifted: u32,
}

/// The audit log and its checkpoints (ADR-110).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AuditState {
    /// Events in the log, when it opens.
    pub events: Option<u64>,
    /// The newest checkpoint's tree size, when there is one.
    pub checkpoint_size: Option<u64>,
    /// Whether the log still holds what that checkpoint states.
    pub checkpoint_holds: Option<bool>,
}

/// MCP servers and the tools `openmoat mcp proxy` pinned, as counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct McpState {
    /// Server definitions the agents read.
    pub servers: u32,
    /// Of those, the ones the lock pins (ADR-026).
    pub pinned: u32,
    /// Tools `openmoat mcp proxy` pinned.
    pub proxied_tools: u32,
    /// Of those, the ones it holds until a person accepts them.
    pub held_tools: u32,
    /// v1.1, group `identities`: the keyed hash of each server's name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub servers_hashed: Vec<McpServerHash>,
}

/// How much a person loosened their own machine, as counts (v1.1, group
/// `local_state`, ADR-153 decision 8). No repository, rule text or name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Grants {
    /// Repository policies pinned by `openmoat trust`.
    pub trusted_repositories: u32,
    /// Rules in the `policy.d/approved.yaml` overlay.
    pub allow_rules: u32,
    /// Live entries of `approvals.json`.
    pub session_grants: u32,
    /// Whether the possession gate is enrolled (ADR-117).
    pub gate: bool,
    /// Decoy keys planted (ADR-106).
    pub decoys: u32,
    /// Whether `sandbox.strict` is in force (ADR-149).
    pub strict: bool,
}

/// The secret broker, as counts (v1.1, group `local_state`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Broker {
    /// Entries of the policy's `secrets:`.
    pub brokered_secrets: u32,
    /// Minted credentials not yet expired.
    pub minted_active: u32,
}

/// What `hooks.foreign` does with another program's hooks (ADR-109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ForeignMode {
    /// A new or changed hook holds the agent's calls.
    Hold,
    /// It is reported only.
    Warn,
}

/// The foreign-hook ledger, as counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ForeignHooks {
    /// The mode in force.
    pub mode: ForeignMode,
    /// Hooks recorded.
    pub recorded: u32,
    /// New or changed, waiting for `openmoat hooks accept`.
    pub waiting: u32,
    /// Of those, the ones that hold the agent's calls.
    pub holding: u32,
}

/// One machine's inventory, as Cloud receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct InventorySnapshot {
    /// The protocol version.
    pub v: Version,
    /// The machine.
    pub machine: MachineId,
    /// When it was read, in milliseconds since 1970.
    pub generated_ms: i64,
    /// The `openmoat` release that read it.
    pub openmoat_version: ReleaseVersion,
    /// The operating system.
    pub os: Platform,
    /// The architecture.
    pub arch: Platform,
    /// Every agent OpenMoat knows.
    pub agents: Vec<AgentState>,
    /// The policy.
    pub policy: PolicyState,
    /// The policy lock.
    pub lock: LockState,
    /// The audit log.
    pub audit: AuditState,
    /// MCP servers.
    pub mcp: McpState,
    /// Other programs' hooks.
    pub foreign_hooks: ForeignHooks,
    /// v1.1, group `local_state`: local grants, as counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grants: Option<Grants>,
    /// v1.1, group `local_state`: the secret broker, as counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broker: Option<Broker>,
}
