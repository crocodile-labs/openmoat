//! The protection level a policy requires (`require:`, ADR-064): whether an
//! agent's level meets it, what is missing when it does not and the one
//! command that brings the agent there, and the guard's deny
//! (`protection-required`) for every call of an agent below it.
//!
//! The guard sees less than `openmoat status` does, and only what it can read
//! without starting a process ([`in_force`]): it runs, so the hook does; the
//! lock it verified pins the hook entries as `openmoat init` wrote them; and
//! whether an OS sandbox holds the call is the answer `session_code.rs`
//! already uses, kept under the lock's digest. What the guard cannot see is
//! the case where the hook does not run at all (turned off, a plugin not
//! loaded): then no call reaches it to deny, and only `status`, `doctor` and
//! `openmoat run` can say so (docs/LIMITS.md).

use anyhow::{Result, bail};
use openmoat_core::rule_id::PROTECTION_REQUIRED;
use openmoat_core::{Decision, Policy, Require, RequiredBy, RequiredLevel, Requirement, Verdict};
use openmoat_hosts::Host;
use serde::Serialize;

use super::{Level, os_sandbox, os_sandboxed_by_lock};
use crate::home::Home;
use crate::integrity::Drift;
use crate::managed_layer::RULE_PREFIX;
use crate::sandbox::install as host_sandbox;
use crate::team::TEAM_RULE_PREFIX;

pub mod boundary;

pub use boundary::Boundary;

impl Level {
    /// Whether an agent at this level, started outside `openmoat run`, meets
    /// `required`. A call from inside a run meets every level, which its
    /// caller knows and no level of the agent says ([`unmet`]).
    pub fn meets(self, required: RequiredLevel) -> bool {
        match required {
            RequiredLevel::HookOnly => self.hooked(),
            RequiredLevel::HookAndOsSandbox => self == Self::HookAndOsSandbox,
            RequiredLevel::OpenmoatRun => false,
        }
    }
}

/// A required level in the words `status` shows levels with.
pub fn label(required: RequiredLevel) -> &'static str {
    match required {
        RequiredLevel::HookOnly => Level::HookOnly.label(),
        RequiredLevel::HookAndOsSandbox => Level::HookAndOsSandbox.label(),
        RequiredLevel::OpenmoatRun => "openmoat run",
    }
}

/// The required level of one agent as `status` and `doctor` show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Required {
    pub level: RequiredLevel,
    /// Which policy asks for it ([`by`]).
    pub by: String,
    /// Whether the agent meets it, as it starts through its shim when
    /// [`Self::by_shim`].
    pub met: bool,
    /// Met only when the agent starts through its sandboxed-start shim; the
    /// guard denies every call of any other start (ADR-175).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_shim: bool,
    /// What the agent lacks, when it does not meet it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// The one step that brings the agent to the level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

impl Required {
    /// `requirement` of `host`, at `level`; `shim`, asked only when the level
    /// alone does not meet it, is whether its shim starts it in `openmoat run`.
    pub fn of(
        host: Host,
        level: Level,
        requirement: &Requirement,
        shim: impl FnOnce() -> bool,
    ) -> Self {
        let gap = missing(host, level, requirement);
        // A run starts no agent whose hook does not run.
        let by_shim = gap.is_some() && level.hooked() && shim();
        let gap = gap.filter(|_| !by_shim);
        Self {
            level: requirement.level,
            by: by(&requirement.by),
            met: gap.is_none(),
            by_shim,
            missing: gap.as_ref().map(|(what, _)| what.clone()),
            fix: gap.map(|(_, fix)| fix),
        }
    }

    /// The label of the level, as `status` shows levels.
    pub fn label(&self) -> &'static str {
        label(self.level)
    }

    /// How a met requirement is met, as `status` and `doctor` say it.
    pub fn met_words(&self) -> &'static str {
        if self.by_shim {
            "met when it starts through its shim; every call of any other start is denied"
        } else {
            "met"
        }
    }
}

/// Which policy asks for a level, in the words a message uses.
pub fn by(by: &RequiredBy) -> String {
    match by {
        RequiredBy::Policy => "your policy".to_owned(),
        RequiredBy::Repository => "the repository policy".to_owned(),
        RequiredBy::Pack(name) => {
            if let Some(team) = name.strip_prefix(TEAM_RULE_PREFIX) {
                format!("the team bundle `{team}`")
            } else if let Some(team) = name.strip_prefix(RULE_PREFIX) {
                format!("the policy `{team}` this computer's administrator installed")
            } else {
                format!("the policy pack `{name}`")
            }
        }
    }
}

/// The step that lowers the level of the agent `name`, by whoever can take
/// it: a person's edit lowers their own policy's level and no other source's.
fn lower(name: &str, asks: &RequiredBy) -> String {
    match asks {
        RequiredBy::Policy => {
            format!("lower the level of {name} in `require.agents` with `openmoat policy edit`")
        }
        RequiredBy::Repository | RequiredBy::Pack(_) => format!(
            "ask whoever maintains {} to lower the level of {name}, which your own policy cannot",
            by(asks)
        ),
    }
}

/// The level of `host`'s call outside `openmoat run` as the guard can see it:
/// `hook + OS sandbox` where the host's own sandbox is in place and matches the
/// policy and the lock ([`os_sandboxed_by_lock`]); otherwise `hook only`, the
/// hook being the process asking. Anything it cannot read counts as no sandbox,
/// so a requirement it cannot confirm is not met (fail closed).
pub fn in_force(home: &Home, host: Host, drifted: &[Drift]) -> Level {
    if os_sandboxed_by_lock(home, host, drifted) {
        Level::HookAndOsSandbox
    } else {
        Level::HookOnly
    }
}

/// What `host` at `level` lacks for `requirement`, and the one step that
/// brings it there; `None` when it meets it.
pub fn missing(host: Host, level: Level, requirement: &Requirement) -> Option<(String, String)> {
    if level.meets(requirement.level) {
        return None;
    }
    let name = host.display_name();
    Some(match level {
        Level::HookOnly | Level::HookAndOsSandbox
            if requirement.level == RequiredLevel::OpenmoatRun =>
        {
            outside_run(host, &requirement.by)
        }
        Level::HookOnly | Level::HookAndOsSandbox => no_sandbox(host, &requirement.by),
        Level::NotSetUp => (
            format!("OpenMoat's hook is not set up for {name}"),
            format!("run `openmoat init --hosts {}`", host.id()),
        ),
        Level::NotProtected | Level::NotFound => (
            format!("OpenMoat's hook does not run for {name}"),
            "run `openmoat doctor` in your terminal, which names what stops it".to_owned(),
        ),
    })
}

/// Why a call of `host` outside `openmoat run` is below `openmoat-run`, and the
/// step that starts it in one, or, where none can, the step of whoever `asks`.
fn outside_run(host: Host, asks: &RequiredBy) -> (String, String) {
    let name = host.display_name();
    let what = "only a call from inside `openmoat run` meets it";
    if let Some(why) = os_sandbox::run_refuses(host) {
        return (format!("{what}, and {why}"), lower(name, asks));
    }
    let run = crate::commands::sandboxing_command();
    // Sandboxes do not nest.
    let own = if host.spec().sandbox.is_some() {
        " and its own sandbox off (docs/SANDBOX.md)"
    } else {
        ""
    };
    (what.to_owned(), format!("start {name} with {run}{own}"))
}

/// Why `host` has the hook but no OS sandbox from OpenMoat, and the step that
/// gives it one, or, where none can, the step of whoever `asks`. Read from the
/// host's spec and this system alone, without compiling the sandbox, so the
/// guard can say it on every call.
fn no_sandbox(host: Host, asks: &RequiredBy) -> (String, String) {
    let name = host.display_name();
    if super::writes_sandbox(host) {
        return (
            format!(
                "the OS sandbox settings OpenMoat wrote for {name} are missing or differ from \
                 the policy"
            ),
            "run `openmoat sandbox sync` in your terminal".to_owned(),
        );
    }
    let what = host_sandbox::unavailable(host).map_or_else(
        || format!("OpenMoat writes no OS sandbox for {name}"),
        str::to_owned,
    );
    if let Some(why) = os_sandbox::run_refuses(host) {
        return (format!("{what}, and {why}"), lower(name, asks));
    }
    let run = crate::commands::sandboxing_command();
    (what, format!("start {name} with {run}"))
}

/// The deny for every call of `host` outside `openmoat run` while it is below
/// the level `policy` requires of it; `None` when it meets it or nothing is
/// required. `level` is read only when something is. A call from inside a run
/// meets every level, so its caller does not ask.
pub fn unmet(policy: &Policy, host: Host, level: impl FnOnce() -> Level) -> Option<Decision> {
    let requirement = policy.required_for(Some(host.id()))?;
    let level = level();
    let (what, fix) = missing(host, level, &requirement)?;
    let reason = format!(
        "{} requires {} for {}; this call has {}: {what}; to meet it, {fix}",
        by(&requirement.by),
        label(requirement.level),
        host.display_name(),
        level.label(),
    );
    Some(Decision::single(Verdict::Deny, PROTECTION_REQUIRED, reason))
}

/// The user policy with the packs and the repository policy of `ctx`'s
/// project merged in, as far as a requirement reads it: every `require:` in
/// force there. A repository's requirement needs no trust (it only raises),
/// so its signature is not checked and no process is started; its rules are
/// merged as `openmoat run`'s proxy merges them.
pub fn policy_in(home: &Home, ctx: &openmoat_core::EvalContext) -> Result<Policy> {
    crate::repo::with_repo_denies(home, ctx, home.load_policy()?)
}

/// Refuse a `require:` that names an agent OpenMoat does not know: a typo
/// would leave that agent's level out unseen.
pub fn check_agents(require: Option<&Require>) -> Result<()> {
    for id in require.iter().flat_map(|r| r.agent_ids()) {
        if !Host::ALL.iter().any(|h| h.id() == id) {
            let known: Vec<&str> = Host::ALL.iter().map(|h| h.id()).collect();
            bail!(
                "require.agents: `{id}` is not an agent OpenMoat knows; use one of {}",
                known.join(", ")
            );
        }
    }
    Ok(())
}

/// [`check_agents`] for the policy's own `require:` and every one merged in.
pub fn check_policy(policy: &Policy) -> Result<()> {
    check_agents(policy.require.as_ref())?;
    policy
        .require_added
        .iter()
        .try_for_each(|(_, added)| check_agents(Some(added)))
}

#[cfg(test)]
mod tests;
