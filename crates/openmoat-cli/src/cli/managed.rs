//! `openmoat managed` grammar (ADR-177).

use std::path::PathBuf;

use clap::{Args, Subcommand};

use super::Format;

#[derive(Debug, Subcommand)]
pub enum ManagedCommand {
    /// Install a team's signed bundle as the policy of every account on this computer.
    /// Run it as root, from a program only root can write; it can be run again at any
    /// time, and puts a removed or damaged policy back.
    Install(ManagedInstallArgs),
    /// Whether this computer's administrator installed a policy, whether it can be
    /// used, whose it is and whether its signature verifies. Reads files only; works for
    /// every account, whatever the state of your own policy.
    Status(ManagedStatusArgs),
    /// Remove the policy the administrator installed, and the hook of every account.
    /// Run it as root. The next install starts anew: neither the serial nor the rules of
    /// the removed one count.
    Remove(ManagedRemoveArgs),
}

#[derive(Debug, Args)]
pub struct ManagedInstallArgs {
    /// The bundle's folder (`openmoat-team.yaml`, its signature and the rule files).
    pub bundle: PathBuf,

    /// The key that signs the team's bundles, as an allowed-signers line: `<name> <type>
    /// <base64>`. Given each time; the command you run as root is what vouches for it.
    #[arg(long, value_name = "ENTRY")]
    pub signer: String,

    /// Accept a bundle signed by another key than the installed one was.
    #[arg(long)]
    pub replace_signer: bool,

    /// Accept that the bundle with this serial, and no other, loosens what is installed.
    #[arg(long, value_name = "SERIAL")]
    pub allow_widening: Option<u64>,

    /// Also install OpenMoat's hook for every account, in the managed settings of Claude
    /// Code and GitHub Copilot CLI. It runs this program, so run the one in its lasting
    /// place. An account without its own `openmoat init` is denied every call.
    #[arg(long)]
    pub hooks: bool,
}

#[derive(Debug, Args)]
pub struct ManagedRemoveArgs {
    /// Remove the hook of every account only, and keep the policy.
    #[arg(long)]
    pub hooks: bool,
}

#[derive(Debug, Args)]
pub struct ManagedStatusArgs {
    /// Exit 1 unless the policy is installed, usable, safe from other accounts, signed by
    /// `--signer` and at `--serial` or above. For a scheduled job, as root.
    #[arg(long, requires_all = ["signer", "serial"])]
    pub check: bool,

    /// The key the policy must be signed by, as an allowed-signers line.
    #[arg(long, value_name = "ENTRY", requires = "check")]
    pub signer: Option<String>,

    /// The lowest serial the policy may have.
    #[arg(long, value_name = "SERIAL", requires = "check")]
    pub serial: Option<u64>,

    /// Check the hook of every account too: that it is the one this program installs, safe
    /// from other accounts, and neither turned off nor replaced by another policy.
    #[arg(long, requires = "check")]
    pub hooks: bool,

    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
}
