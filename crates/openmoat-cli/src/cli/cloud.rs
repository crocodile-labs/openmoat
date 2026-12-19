//! `openmoat cloud` grammar (ADR-152, ADR-153).

use std::path::PathBuf;

use clap::{Args, Subcommand};
use openmoat_protocol::enrol::PairCode;

use super::Format;

#[derive(Debug, Subcommand)]
pub enum CloudCommand {
    /// Sign this machine in to your organisation's OpenMoat Cloud: a code to confirm in
    /// your browser, then what Cloud receives. Adds a Cloud sink to delivery.yaml that
    /// sends nothing until you run `openmoat doctor --accept`. With `--pair`, copied from
    /// the onboarding page, you approve on that page and sending starts at once. Refused
    /// unless run by a person from an interactive terminal.
    #[command(after_help = CLOUD_HELP)]
    Enrol(CloudEnrolArgs),
    /// Leave the organisation: tell Cloud to revoke this machine's token, take the
    /// Cloud sink out of delivery.yaml and delete the token. Refused unless run by a
    /// person from an interactive terminal.
    #[command(after_help = CLOUD_HELP)]
    Leave,
    /// Whether this machine is enrolled, in which organisation, what it shares and
    /// when it last sent. Reads files only; `--check` also asks Cloud whether it still
    /// accepts this machine's token.
    #[command(after_help = CLOUD_HELP)]
    Status(CloudStatusArgs),
    /// Your organisation's Hosted MCP server in your agents: add it, or see which have it.
    Mcp {
        #[command(subcommand)]
        command: CloudMcpCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum CloudMcpCommand {
    /// Add the Hosted MCP server to each agent on this machine (or those named), with no
    /// token: each agent asks you to sign in through your browser. Refused unless run by a
    /// person from an interactive terminal.
    #[command(after_help = MCP_HELP)]
    Connect(CloudMcpConnectArgs),
    /// Which agents have the Hosted MCP server, and its address. Changes nothing.
    #[command(after_help = MCP_HELP)]
    Status,
}

/// What `openmoat cloud mcp … --help` ends with.
const MCP_HELP: &str = "\
Try it:
  openmoat cloud mcp connect            every agent on this machine
  openmoat cloud mcp connect <agent>    only that agent (its id)
  openmoat cloud mcp status             connected, not set up, or can't tell
The address is the one the Cloud this machine is enrolled with names, else
https://mcp.openmoat.dev; OPENMOAT_CLOUD_MCP=https://… names another.
Guide: docs/DELIVERY.md, \"Hosted MCP in your agents\"";

#[derive(Debug, Args)]
pub struct CloudMcpConnectArgs {
    /// The agents, by id (`claude-code`, `codex`, …); every agent present when none is named.
    #[arg(value_parser = super::parse_host())]
    pub agents: Vec<openmoat_hosts::Host>,
}

/// What `openmoat cloud … --help` ends with.
const CLOUD_HELP: &str = "\
Try it:
  openmoat cloud enrol acme-labs --pair 7KQM-4TXD
                                        the command your onboarding page shows: approve
                                        on that page, and sending starts (metadata only)
  openmoat cloud enrol acme-labs        sign in with a code you confirm in the browser
  openmoat doctor --accept              then start sending (metadata only)
  openmoat cloud status --check         what is shared, and whether Cloud accepts the token
  openmoat cloud leave                  stop, and revoke this machine's token
A Cloud of your own (self-hosted, or one you run locally):
  openmoat cloud enrol acme-labs --api https://openmoat.acme.internal/api
  OPENMOAT_CLOUD_API=https://openmoat.acme.internal/api openmoat cloud enrol acme-labs
Guide: docs/DELIVERY.md, \"OpenMoat Cloud\"";

#[derive(Debug, Args)]
pub struct CloudEnrolArgs {
    /// The organisation's short name in Cloud (`acme-labs`): its console address,
    /// app.openmoat.dev/acme-labs.
    pub org: String,
    /// A file holding the organisation key (64 hex digits), used instead of the one
    /// Cloud sends (Personal, Teams) or the one your admin installed (Business,
    /// Enterprise: /Library/Application Support/OpenMoat/org.key, /etc/openmoat/org.key
    /// or C:\ProgramData\OpenMoat\org.key).
    #[arg(long, value_name = "FILE")]
    pub org_key: Option<PathBuf>,
    // A `help` string rather than a doc comment: the text names an environment
    // variable and a URL as the terminal shows them.
    #[arg(
        long,
        value_name = "URL",
        help = "OpenMoat Cloud's API, https only [default: OPENMOAT_CLOUD_API when set, \
                else https://api.openmoat.dev]. The console's enrol command names it for \
                any Cloud but the shared one."
    )]
    pub api: Option<String>,
    /// Print the sign-in page's address instead of opening a browser.
    #[arg(long)]
    pub no_browser: bool,
    /// The pairing code your onboarding page shows (XXXX-XXXX): you approve this machine
    /// on that page, no browser opens, and sending starts once you approve.
    #[arg(long, value_name = "CODE", value_parser = pair_code)]
    pub pair: Option<PairCode>,
}

/// `--pair`'s value as a pairing code; refused, before anything is sent, when it
/// has another shape.
pub fn pair_code(text: &str) -> Result<PairCode, String> {
    PairCode::new(text).map_err(|_| {
        "a pairing code looks like 7KQM-4TXD (XXXX-XXXX: uppercase letters and digits); \
         copy the command again from the onboarding page"
            .to_owned()
    })
}

#[derive(Debug, Args)]
pub struct CloudStatusArgs {
    /// `text` (the default) or `json`.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// Also ask Cloud whether it still accepts this machine's token (sends the token
    /// to the API this machine enrolled with, and nothing else).
    #[arg(long)]
    pub check: bool,
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use crate::cli::{Cli, Command};

    /// `--pair` reads a pairing code, and a value of another shape is refused while
    /// the command line is read, before anything is sent.
    #[test]
    fn pair_takes_a_pairing_code_only() {
        let cli = Cli::try_parse_from(["openmoat", "cloud", "enrol", "kai", "--pair", "7KQM-4TXD"])
            .unwrap();
        let Some(Command::Cloud {
            command: super::CloudCommand::Enrol(args),
        }) = cli.command
        else {
            panic!("not cloud enrol");
        };
        assert_eq!(args.pair.unwrap().as_str(), "7KQM-4TXD");
        for bad in ["7kqm-4txd", "7KQM 4TXD", "x", "https://app.example/pair"] {
            let error = Cli::try_parse_from(["openmoat", "cloud", "enrol", "kai", "--pair", bad])
                .unwrap_err()
                .to_string();
            assert!(error.contains("XXXX-XXXX"), "{bad}: {error}");
        }
    }
}
