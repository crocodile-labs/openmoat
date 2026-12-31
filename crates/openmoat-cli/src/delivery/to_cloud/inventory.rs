//! The inventory as a Cloud sink sends it (ADR-152 decision 1, ADR-172): the
//! facts `openmoat inventory` collected, as one `openmoat-protocol`
//! `InventorySnapshot`.
//!
//! - What could name a path, a host or a person stays on the machine: no
//!   file's path, no MCP server's name or package, no policy error text, no
//!   protection reason, no machine name. A config file is its spec's base
//!   name and a `moved` flag; an MCP server, with `identities`, its keyed
//!   hash.
//! - A config file's digest is keyed under the organisation key over the
//!   bytes the lock pins it by, when the inventory was collected with that
//!   key; `limit` drops it without `identities`.
//! - The Hosted MCP entry of each agent is read from the agent's own files
//!   for an address the caller already knows ([`hosted`]): collecting makes
//!   no network call.
//! - The audit log's checkpoint verifier key, a public key, goes to a Cloud
//!   that reads 1.4 (ADR-179), so it can witness the machine's checkpoints.
//! - The snapshot is limited to the sink's groups, written for the version
//!   Cloud reads, and refused over the protocol's sizes.

use anyhow::{Context as _, Result};
use openmoat_hosts::Host;
use openmoat_protocol::ids::{AgentId, MachineId, PackName, Platform, ReleaseVersion, Sha256Hex};
use openmoat_protocol::inventory::{
    AgentState, AuditState, ForeignHooks, ForeignMode, HostedMcp, InventorySnapshot, Liveness,
    LockState, MAX_AGENTS, MAX_CONFIGS_PER_AGENT, McpState, PolicySource, PolicyState, TeamState,
    Tier,
};
use openmoat_protocol::witness::AuditVerifierKey;
use openmoat_protocol::{CURRENT, Limit as _, McpServerHash, Message as _, OrgKey, Share, Version};

use super::CloudBody;
use crate::commands::inventory::collect::{self, Inventory};
use crate::heartbeat::Loaded;
use crate::home::Home;
use crate::mcp::hosted::{self, Hosted};

/// What the Cloud sink of `cloud` sends now: the inventory collected under
/// its organisation key, each agent's Hosted MCP entry for the address
/// `openmoat cloud mcp connect` recorded (no network call; none when it never
/// ran), limited to the sink's groups and written for the version Cloud read
/// at enrolment.
pub fn collected(cloud: &CloudBody, now_ms: i64) -> Result<InventorySnapshot> {
    let binary = crate::install::hook_binary()?;
    let inventory = collect::collect(&cloud.home, &binary, now_ms, Some(&cloud.key))?;
    let url = recorded_mcp(&cloud.home);
    let hosted = hosted(&cloud.home, &inventory, url.as_deref());
    snapshot(
        &inventory,
        &cloud.machine,
        Some(&cloud.key),
        &cloud.settings.share,
        cloud.receiver,
        &hosted,
    )
}

/// The Hosted MCP address `openmoat cloud mcp connect` recorded in
/// `hosts.json` with the entries it added.
fn recorded_mcp(home: &Home) -> Option<String> {
    crate::install::Recorded::load(home)
        .ok()?
        .mcp_connected
        .into_iter()
        .next()
        .map(|entry| entry.url)
}

/// Each present agent's Hosted MCP entry for the server at `url`, read from
/// its own MCP files; empty when the Cloud runs no Hosted MCP server (`url`
/// is `None`). An agent that reads no MCP file is left out.
pub fn hosted(
    home: &Home,
    inventory: &Inventory,
    url: Option<&str>,
) -> Vec<(&'static str, HostedMcp)> {
    let Some(url) = url else {
        return Vec::new();
    };
    inventory
        .agents
        .iter()
        .filter(|a| a.present)
        .filter_map(|a| {
            let host = a.id.parse::<Host>().ok()?;
            host.spec().mcp.as_ref()?;
            let state = match hosted::state(home, host, url) {
                Hosted::Connected(_) => HostedMcp::Connected,
                Hosted::Missing => HostedMcp::Missing,
                Hosted::Unknown(_) => HostedMcp::Unknown,
            };
            Some((a.id, state))
        })
        .collect()
}

/// `inventory` (collected under `key`, for its files' digests) as `machine`
/// sends it to a Cloud at `receiver`: MCP server names hashed under `key`
/// (none without one), limited to `share`, with each agent's Hosted MCP
/// entry from `hosted`. Refused when it does not fit the protocol's limits.
pub fn snapshot(
    inventory: &Inventory,
    machine: &MachineId,
    key: Option<&OrgKey>,
    share: &Share,
    receiver: Version,
    hosted: &[(&'static str, HostedMcp)],
) -> Result<InventorySnapshot> {
    let mut agents: Vec<AgentState> = inventory
        .agents
        .iter()
        .filter_map(|a| agent(a, inventory, hosted))
        .collect();
    agents.truncate(MAX_AGENTS);
    let mut snapshot = InventorySnapshot {
        v: CURRENT,
        machine: machine.clone(),
        generated_ms: inventory.generated_ms,
        openmoat_version: ReleaseVersion::new(inventory.openmoat_version)
            .context("OpenMoat's own version")?,
        os: Platform::new(inventory.machine.os).context("the operating system")?,
        arch: Platform::new(inventory.machine.arch).context("the architecture")?,
        agents,
        policy: policy(&inventory.policy),
        lock: LockState {
            present: inventory.lock.present,
            intact: inventory.lock.intact,
            pinned: count(inventory.lock.pinned),
            drifted: count(inventory.lock.drifted),
        },
        audit: AuditState {
            events: inventory.audit.events,
            checkpoint_size: inventory.audit.checkpoint.as_ref().map(|c| c.size),
            checkpoint_holds: inventory.audit.checkpoint.as_ref().map(|c| c.holds),
            // The public key alone; `written_for` leaves it out for a Cloud
            // before 1.4.
            verifier_key: inventory
                .audit
                .verifier_key
                .as_deref()
                .and_then(|k| AuditVerifierKey::new(k).ok()),
        },
        mcp: mcp(inventory, key),
        foreign_hooks: ForeignHooks {
            mode: if inventory.foreign_hooks.mode == "warn" {
                ForeignMode::Warn
            } else {
                ForeignMode::Hold
            },
            recorded: count(inventory.foreign_hooks.recorded),
            waiting: count(inventory.foreign_hooks.waiting),
            holding: count(inventory.foreign_hooks.holding),
        },
        grants: None,
        broker: None,
    };
    snapshot.limit(share);
    let snapshot = snapshot
        .written_for(receiver)
        .context("Cloud reads no version of the inventory this machine writes")?;
    snapshot
        .encode()
        .context("the inventory does not fit the protocol's limits")?;
    Ok(snapshot)
}

fn agent(
    a: &collect::Agent,
    inventory: &Inventory,
    hosted: &[(&'static str, HostedMcp)],
) -> Option<AgentState> {
    let configs = a
        .files
        .iter()
        .take(MAX_CONFIGS_PER_AGENT)
        .map(|f| f.facts.clone())
        .collect();
    let pinned = inventory
        .mcp_servers
        .iter()
        .filter(|s| s.pinned && s.host == a.id)
        .count();
    Some(AgentState {
        agent: AgentId::known(a.id).ok()?,
        present: a.present,
        version: a
            .version
            .as_deref()
            .and_then(|v| ReleaseVersion::new(v).ok()),
        hook_installed: a.hook_installed,
        tier: tier(a.protection.tier),
        score: a.protection.score,
        required_met: a.protection.required_met,
        hook: a.hook,
        hook_trust: a.hook_trust,
        liveness: a.hook_liveness.as_ref().map(liveness),
        hosted_mcp: hosted.iter().find(|(id, _)| *id == a.id).map(|(_, s)| *s),
        mcp_pinned: a.present.then(|| count(pinned)),
        // The foreign-hook ledger records per file, not per agent.
        foreign_hooks: None,
        configs,
    })
}

/// The protocol's tier for the inventory's tier name.
fn tier(name: &str) -> Tier {
    match name {
        "hook-and-os-sandbox" => Tier::HookAndOsSandbox,
        "openmoat-run" => Tier::OpenmoatRun,
        "hook-only" => Tier::HookOnly,
        _ => Tier::None,
    }
}

/// Whether the hook ran since its file last changed (ADR-104): a session
/// that ran without it, or a call it did not see, is "not since the change";
/// an agent that has not run since cannot tell.
fn liveness(loaded: &Loaded) -> Liveness {
    match loaded {
        Loaded::Reported { .. } => Liveness::Ran,
        Loaded::Missing { .. } | Loaded::Unchecked { .. } => Liveness::NotSinceChange,
        Loaded::NotYet { .. } => Liveness::Unknown,
    }
}

/// The policy, without why it does not load.
fn policy(p: &collect::PolicyState) -> PolicyState {
    PolicyState {
        sha256: p.sha256.as_deref().and_then(|h| Sha256Hex::new(h).ok()),
        loads: p.error.is_none(),
        source: if p.team.is_some() {
            PolicySource::Team
        } else {
            PolicySource::Local
        },
        team: p.team.as_ref().and_then(|t| {
            Some(TeamState {
                name: PackName::new(&t.name).ok()?,
                serial: t.serial,
                manifest_sha256: Sha256Hex::new(&t.manifest_sha256).ok()?,
                pending_serial: t.pending_serial,
            })
        }),
        packs: p
            .packs
            .iter()
            .filter_map(|n| PackName::new(n).ok())
            .collect(),
        deny_rules: count(p.deny_rules),
        allow_rules: count(p.allow_rules),
        review_rules: count(p.review_rules),
    }
}

/// MCP servers as counts, and with `key` each one's keyed name.
fn mcp(inventory: &Inventory, key: Option<&OrgKey>) -> McpState {
    let servers = &inventory.mcp_servers;
    let proxied = &inventory.mcp_proxied;
    McpState {
        servers: count(servers.len()),
        pinned: count(servers.iter().filter(|s| s.pinned).count()),
        proxied_tools: count(proxied.iter().map(|p| p.tools).sum()),
        held_tools: count(proxied.iter().map(|p| p.held).sum()),
        servers_hashed: key.map_or_else(Vec::new, |key| {
            servers
                .iter()
                .filter_map(|s| McpServerHash::of(key, &s.name).ok())
                .collect()
        }),
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
