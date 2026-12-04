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
    /// when it last sent. Reads files only.
    #[command(after_help = CLOUD_HELP)]
    Status(CloudStatusArgs),
}

/// What `openmoat cloud … --help` ends with.
const CLOUD_HELP: &str = "\
Try it:
  openmoat cloud enrol acme-labs        sign in with a code you confirm in the browser
  openmoat doctor --accept              start sending (metadata only)
  openmoat cloud status                 what is shared, and when it last sent
  openmoat cloud leave                  stop, and revoke this machine's token
Guide: docs/DELIVERY.md, \"OpenMoat Cloud\"";

#[derive(Debug, Args)]
pub struct CloudEnrolArgs {
    /// The organisation's short name in Cloud (`acme-labs`).
    pub org: String,
    /// A file holding the organisation key (64 hex digits), used instead of the one
    /// Cloud sends (Personal, Teams) or the one your admin installed (Business,
    /// Enterprise: /Library/Application Support/OpenMoat/org.key, /etc/openmoat/org.key
    /// or C:\ProgramData\OpenMoat\org.key).
    #[arg(long, value_name = "FILE")]
    pub org_key: Option<PathBuf>,
    /// OpenMoat Cloud's API, https only.
    #[arg(long, value_name = "URL", default_value = crate::cloud::DEFAULT_API)]
    pub api: String,
    /// Print the sign-in page's address instead of opening a browser.
    #[arg(long)]
    pub no_browser: bool,
}

#[derive(Debug, Args)]
pub struct CloudStatusArgs {
    /// `text` (the default) or `json`.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}
