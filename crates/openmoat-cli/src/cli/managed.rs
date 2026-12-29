//! `openmoat managed` grammar (ADR-177).

use clap::{Args, Subcommand};

use super::Format;

#[derive(Debug, Subcommand)]
pub enum ManagedCommand {
    /// Whether this computer's administrator installed a policy, whether it can be
    /// used, whose it is and whether its signature verifies. Reads files only; works for
    /// every account, whatever the state of your own policy.
    Status(ManagedStatusArgs),
}

#[derive(Debug, Args)]
pub struct ManagedStatusArgs {
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}
