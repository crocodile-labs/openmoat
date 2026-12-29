//! `openmoat guard` grammar: what a host's hook runs.

use clap::Args;
use openmoat_hosts::Host;

use super::parse_host;

#[derive(Debug, Args)]
pub struct GuardArgs {
    /// Host whose hook payload is on stdin.
    #[arg(long, value_parser = parse_host())]
    pub host: Host,

    /// Set only by `openmoat run` for a call it relays from inside its sandbox
    /// (ADR-028): the command runs in that sandbox (ADR-039). Not for hooks.
    #[arg(long, hide = true)]
    pub relayed: bool,
    /// Record that the host loaded OpenMoat's plugin, and read no payload
    /// (run by the plugin as it loads; `openmoat status` reports it).
    #[arg(long)]
    pub heartbeat: bool,
    /// Run from an OpenMoat package installed through the agent's own plugin
    /// channel (ADR-099): decide the call, or give no decision where `openmoat
    /// init`'s own hook for the agent is installed and pinned, so each call is
    /// decided once. `openmoat doctor` reports what it did last.
    #[arg(long, conflicts_with = "home")]
    pub plugin: bool,
    /// The state directory to decide with, as `openmoat init` writes it into
    /// the hook (ADR-071). It wins over `MOAT_HOME`, and a `MOAT_HOME` that
    /// names another directory makes the guard deny.
    #[arg(long, value_name = "DIR")]
    pub home: Option<String>,
    /// The hook event the entry was installed for, as `openmoat init` writes
    /// it for an agent whose payloads name none (GitHub Copilot CLI): the
    /// payload is read as that event's, never as another's.
    #[arg(long, value_name = "EVENT")]
    pub event: Option<String>,
}
