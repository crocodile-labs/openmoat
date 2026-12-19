//! v1.3 (ADR-172): each config file a host spec names for an agent, as
//! facts. A file is named by its spec's base name ([`SpecFileName`]) and a
//! `moved` flag, never by its path: a moved config directory can name a
//! person or a client, and the sender cannot tell a safe path from a
//! personal one. No content, no setting, no error text.

use serde::{Deserialize, Serialize};

use crate::ids::SpecFileName;
use crate::keyed::ConfigDigest;

/// Which spec entry names the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ConfigKind {
    /// The file OpenMoat's hook is written into.
    HookConfig,
    /// A file the agent reads its MCP servers from.
    McpConfig,
    /// The agent's own sandbox settings.
    SandboxConfig,
    /// A plugin or extension file OpenMoat installs.
    Plugin,
    /// The file where the agent records that a person approved the hook.
    Consent,
    /// Settings an administrator manages for every user of the machine.
    SystemSettings,
}

/// Whose file it is. A project's files are not sent in 1.3: they depend on
/// where the agent ran and point at a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ConfigScope {
    /// The person's own, in their home.
    User,
    /// The machine's, for every user.
    System,
}

/// Whether the file reads as its agent expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ParseState {
    /// It reads.
    Ok,
    /// It does not parse.
    Invalid,
    /// It could not be opened.
    Unreadable,
    /// It does not exist.
    Absent,
}

/// Who manages the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ManagedBy {
    /// Nobody but the person.
    None,
    /// OpenMoat wrote or edited it.
    Openmoat,
    /// An administrator manages it.
    Administrator,
}

/// The file against the policy lock (invariant 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PinState {
    /// The lock pins it, and it matches.
    Pinned,
    /// The lock pins it, and it changed.
    Drifted,
    /// The lock does not pin it.
    NotPinned,
}

/// One config file of an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ConfigFile {
    /// Which spec entry names it.
    pub kind: ConfigKind,
    /// Whose it is.
    pub scope: ConfigScope,
    /// Its base name, as the host spec writes it.
    pub file: SpecFileName,
    /// Its directory is not the spec's default: a variable or a recorded
    /// choice moved it. Where to is never sent.
    pub moved: bool,
    /// It exists.
    pub exists: bool,
    /// Whether it reads.
    pub parse: ParseState,
    /// The MCP servers it defines, for a file that holds them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_servers: Option<u32>,
    /// It holds OpenMoat's entry: its hook, its MCP entry, or its plugin.
    pub openmoat_entry: bool,
    /// Who manages it.
    pub managed_by: ManagedBy,
    /// The file against the policy lock.
    pub pin: PinState,
    /// When it last changed, in milliseconds since 1970, rounded down to
    /// the minute ([`ConfigFile::minute`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_ms: Option<i64>,
    /// Group `identities`: its keyed digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<ConfigDigest>,
}

impl ConfigFile {
    /// Milliseconds in a minute: edit times are sent to the minute.
    pub const MINUTE_MS: i64 = 60_000;

    /// `ms` rounded down to the minute, as `modified_ms` is sent.
    #[must_use]
    pub fn minute(ms: i64) -> i64 {
        ms.saturating_sub(ms.rem_euclid(Self::MINUTE_MS))
    }
}
