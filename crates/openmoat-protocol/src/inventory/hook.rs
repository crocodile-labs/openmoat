//! v1.3 (ADR-172): how an agent's hook stands, beyond installed or not.
//! Each is a closed list; the machine maps its own richer states onto it and
//! drops their text.

use serde::{Deserialize, Serialize};

/// The state of OpenMoat's hook or plugin in the agent's hook file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum HookInstall {
    /// Installed and current.
    Installed,
    /// Not installed.
    Missing,
    /// Installed, but written by another OpenMoat release or pointing at
    /// another binary.
    Stale,
    /// The hook file could not be read or parsed.
    Unreadable,
    /// Installed, but the agent has not approved it yet.
    Unapproved,
    /// Installed without the agent's fail-closed flag: a failing hook lets
    /// the call run.
    FailsOpen,
    /// Installed, but switched off by the agent's own settings.
    TurnedOff,
}

/// Whether the agent trusts OpenMoat's hook enough to run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum HookTrust {
    /// The agent runs it.
    Trusted,
    /// The agent asks a person to trust or approve it first, and has not
    /// been answered.
    NotTrusted,
    /// The agent has no such step.
    NotApplicable,
}

/// Whether the hook has run since its file last changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Liveness {
    /// It ran.
    Ran,
    /// It has not run since the change.
    NotSinceChange,
    /// The machine cannot tell.
    Unknown,
}

/// Whether the agent's own MCP configuration holds the entry for the
/// Cloud's Hosted MCP server (ADR-170).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum HostedMcp {
    /// The entry is there.
    Connected,
    /// It is not.
    Missing,
    /// The machine cannot tell.
    Unknown,
}
