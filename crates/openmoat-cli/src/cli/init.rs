//! `openmoat init`'s flag groups beside its main arguments (`InitArgs`).

use clap::Args;

/// What `init` turns on only when asked by flag (ADR-106, ADR-151): never a
/// question at set-up.
#[derive(Debug, Args)]
pub struct InitExtraArgs {
    /// Also plant decoy keys: fake key files beside the ones a key hunter looks
    /// for (`~/.npmrc.bak`, …), so a call that reads or sends one is denied (rule
    /// `canary`). A person at a terminal only; `openmoat uninstall` deletes them.
    #[arg(long, conflicts_with_all = ["hooks_only", "dry_run"])]
    pub decoys: bool,

    /// Also make typing each hook-only agent's name start it in `openmoat run`'s
    /// sandbox (as `openmoat confine --all` does). A person at a terminal only.
    #[arg(long, conflicts_with_all = ["hooks_only", "dry_run"])]
    pub sandboxed_start: bool,

    /// Write the new policy with `sandbox.strict: true`: `openmoat run` then starts
    /// only with its whole protection score, and an agent whose hook fails open is
    /// refused outside `openmoat run` (docs/POLICY.md §9.7). Only when `init`
    /// writes the policy; an existing one is kept, and `init` says how to set it.
    #[arg(long, conflicts_with = "hooks_only")]
    pub strict: bool,
}

/// `init`'s managed hook flag (ADR-098).
#[derive(Debug, Args)]
pub struct InitManagedArgs {
    /// Also write OpenMoat's hook where an administrator's hooks live, for each
    /// agent set up that has such a place (its managed settings, policy or
    /// enterprise hooks), so a repository's settings cannot turn it off. A
    /// person at a terminal only. Where the file needs root, OpenMoat prints
    /// the command that installs it instead.
    #[arg(long)]
    pub managed: bool,
}

/// `init`'s MCP proxy flags.
#[derive(Debug, Args)]
pub struct InitMcpArgs {
    /// Also run every stdio MCP server in the agents' user configuration through
    /// `openmoat mcp proxy` (`openmoat mcp wrap`), which starts only an accepted
    /// definition, pins its tool descriptions and, wherever `openmoat run` can sandbox,
    /// starts it in that sandbox.
    #[arg(long)]
    pub mcp_proxy: bool,

    /// With --mcp-proxy: start the servers without `openmoat run`'s sandbox
    /// (`openmoat mcp wrap --no-sandbox`).
    #[arg(long, requires = "mcp_proxy")]
    pub mcp_no_sandbox: bool,

    /// Do not offer to run the agents' stdio MCP servers through `openmoat mcp
    /// proxy`, and leave them as they are. At a terminal `init` offers it by default;
    /// `openmoat mcp wrap` does it later.
    #[arg(long, conflicts_with = "mcp_proxy")]
    pub no_mcp_proxy: bool,
}

impl InitMcpArgs {
    /// The sandbox choice for `--mcp-proxy`: `None` is the default.
    pub fn sandbox(&self) -> Option<bool> {
        self.mcp_no_sandbox.then_some(false)
    }
}
