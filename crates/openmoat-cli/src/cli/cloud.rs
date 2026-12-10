//! `openmoat cloud` grammar (ADR-152, ADR-153).

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::Format;

#[derive(Debug, Subcommand)]
pub enum CloudCommand {
    /// Sign this machine in to your organisation's OpenMoat Cloud: a code to confirm in
    /// your browser, then what Cloud receives. Adds a Cloud sink to delivery.yaml that
    /// sends nothing until you run `openmoat doctor --accept`. Refused unless run by a
    /// person from an interactive terminal.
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
}

/// What `openmoat cloud … --help` ends with.
const CLOUD_HELP: &str = "\
Try it:
  openmoat cloud enrol acme-labs        sign in with a code you confirm in the browser
  openmoat doctor --accept              start sending (metadata only)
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
