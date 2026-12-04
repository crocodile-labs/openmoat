//! This machine, its fleet issues and its agents' inventory.

use serde::Serialize;

use super::{Millis, Protection};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct MachineAgent {
    pub name: String,
    pub unattended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TeamRef {
    pub name: String,
    pub serial: u64,
    /// Serials behind the latest; 0 here, which has no view of the latest.
    pub behind: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum MachineStatus {
    Reporting,
    LockDrift,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    /// Always `local`.
    pub id: String,
    /// The `machine:` of an accepted delivery configuration, or "This
    /// machine": the host name is never read.
    pub name: String,
    pub person: String,
    pub os: String,
    pub agents: Vec<MachineAgent>,
    pub protection: Protection,
    pub team: Option<TeamRef>,
    pub version: String,
    pub last_report_at: Millis,
    pub status: MachineStatus,
    pub full_text: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct MachineCounts {
    pub total: u64,
    pub reporting: u64,
    pub silent: u64,
    pub off_policy: u64,
    pub revoked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct MachinesPage {
    pub items: Vec<Machine>,
    pub counts: MachineCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TokenHint {
    /// Empty: a local machine has no Cloud token.
    pub hint: String,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct MachineDetail {
    pub machine: Machine,
    pub last_event_at: Option<Millis>,
    pub last_inventory_at: Option<Millis>,
    pub token: TokenHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FleetIssueKind {
    Unprotected,
    NotTrusted,
    Drift,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct IssueTarget {
    pub machine: String,
    pub agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FleetIssue {
    pub kind: FleetIssueKind,
    pub targets: Vec<IssueTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FleetHealth {
    pub machines: u64,
    /// Always empty: groups are Cloud's.
    pub groups: Vec<serde_json::Value>,
    pub issues: Vec<FleetIssue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum HookState {
    Pinned,
    Drift,
    NotTrusted,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum ConfigScope {
    User,
    Project,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ConfigFile {
    /// The file's name, never its path.
    pub file: String,
    pub scope: ConfigScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct McpCount {
    pub servers: u64,
    pub pinned: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct InventoryRow {
    pub id: String,
    pub machine: String,
    pub agent: String,
    pub version: Option<String>,
    pub config: Option<ConfigFile>,
    pub protection: Protection,
    pub score: Option<u32>,
    pub hook: HookState,
    pub other_hooks: u64,
    pub mcp: McpCount,
    pub manifest: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct InventoryCounts {
    pub installs: u64,
    pub machines: u64,
    pub sandboxed: u64,
    pub unprotected: u64,
    pub drift: u64,
    pub mcp_servers: u64,
    pub hooks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct InventoryPage {
    pub items: Vec<InventoryRow>,
    pub counts: InventoryCounts,
    pub latest_inventory_at: Option<Millis>,
}
