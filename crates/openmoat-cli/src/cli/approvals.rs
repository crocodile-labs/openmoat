//! `openmoat approvals` grammar (ADR-078).

use std::path::PathBuf;

use clap::builder::PossibleValuesParser;
use clap::{Args, Subcommand};

use super::Format;

#[derive(Debug, Subcommand)]
pub enum ApprovalsCommand {
    /// Connect a channel to answer reviews from another device: stores its credential
    /// owner-only under ~/.moat/remote, never in a policy file. Refused unless run from an
    /// interactive terminal.
    Connect(ConnectArgs),
    /// Let a channel user id approve. Refused unless run from an interactive terminal.
    Allow(ApproverArgs),
    /// Stop a channel user id from approving. Refused unless run from an interactive terminal.
    Remove(ApproverArgs),
    /// Show the connected channel, its approvers and the requests waiting. Read-only;
    /// shows no credential.
    Status(ApprovalsStatusArgs),
    /// Send a test message to every approver. Refused unless run from an interactive terminal.
    Test,
    /// Send waiting requests to the approvers and take their answers, until Ctrl-C. Run
    /// it in a terminal of your own, or keep it running with `openmoat approvals install`.
    /// Refused unless run from an interactive terminal.
    Listen(ListenArgs),
    /// Keep `openmoat approvals listen` running after the terminal closes: a launchd user
    /// agent (macOS) or systemd user unit (Linux) started at login and restarted when it
    /// fails, logging under ~/.moat/logs. Needs a connected channel. Refused unless run
    /// from an interactive terminal; not supported on Windows.
    Install,
    /// Stop and remove the service `openmoat approvals install` wrote. Refused unless run
    /// from an interactive terminal.
    Uninstall,
    /// How long the hook waits for an answer while `listen` runs, so an approval runs the
    /// call at once: 0 to 25 seconds, 0 never waits; 20 when not set. Refused unless run
    /// from an interactive terminal.
    Wait(WaitArgs),
    /// How many different approvers must approve one call: 1, or 2 for four eyes (the
    /// default of a channel whose answers come through a service). A deny from any one
    /// denies. Lowering it asks for the authenticator code when the gate is set up.
    /// Refused unless run from an interactive terminal.
    Require(RequireArgs),
    /// Remove the channel's credential and settings; reviews are answered only where
    /// the agent runs again. Refused unless run from an interactive terminal.
    Disconnect,
}

/// The channel names `connect` takes: the registry's, so a new channel needs
/// no change here.
fn channel_names() -> PossibleValuesParser {
    PossibleValuesParser::new(crate::remote::REGISTRY.names())
}

#[derive(Debug, Args)]
pub struct ConnectArgs {
    /// The channel (docs/APPROVALS.md describes each).
    #[arg(value_parser = channel_names())]
    pub channel: String,
    /// Read the channel's secret (a bot token) from this file instead of the terminal, for
    /// a channel with one secret (delete the file afterwards).
    #[arg(long, value_name = "FILE", alias = "token-file")]
    pub credential_file: Option<PathBuf>,
    /// A setting the channel takes at `connect`, as KEY=VALUE; asked at the terminal when
    /// not given. Never a secret. Most channels have none.
    #[arg(long = "set", value_name = "KEY=VALUE")]
    pub options: Vec<String>,
    /// How long a request waits for an answer: 1 to 60 minutes (`5m`, `90s`, `1h`);
    /// 5 minutes when not given.
    #[arg(long, value_name = "DURATION")]
    pub expires: Option<String>,
}

#[derive(Debug, Args)]
pub struct ListenArgs {
    /// Run as the service `openmoat approvals install` writes: no terminal needed, and
    /// refused unless the service manager started it from that unchanged service file.
    #[arg(long)]
    pub service: bool,
}

#[derive(Debug, Args)]
pub struct ApproverArgs {
    /// The approver's id: `<channel>:<user id>` as `openmoat approvals listen` prints it
    /// when they message the channel, or the bare user id on the connected channel.
    pub user_id: String,
}

#[derive(Debug, Args)]
pub struct WaitArgs {
    /// Seconds, 0 to 25; 0 turns the wait off.
    pub seconds: u64,
}

#[derive(Debug, Args)]
pub struct RequireArgs {
    /// Different approvers per call, 1 to 3.
    pub approvers: u8,
}

#[derive(Debug, Args)]
pub struct ApprovalsStatusArgs {
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}
