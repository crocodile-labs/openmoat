//! `openmoat cloud enrol`, `leave` and `status` (ADR-152 decision 6, ADR-153
//! decision 10).
//!
//! `enrol` and `leave` change where the audit log goes, so they are a
//! person's: each refuses without a terminal or with an agent among its
//! parents, and the default policy denies both to agents (`kernel-self`).
//! Neither sends an event: `enrol` writes the Cloud sink, which sends nothing
//! until a person accepts it with `openmoat doctor --accept` (which asks for
//! the possession code when the gate is on, ADR-117), or, with `--pair`, until
//! the person approves on the onboarding page, after which `enrol` accepts the
//! sink it wrote and nothing else (ADR-163); `leave` only ever sends less.
//! `status` reads files and changes nothing, so agents may run it.
//! `mcp connect` and `mcp status` (ADR-170, `mcp.rs`) put the organisation's
//! Hosted MCP server in the agents, and say which have it.

mod enrol;
mod leave;
pub mod mcp;
mod status;

use std::path::Path;

use anyhow::{Result, bail};

use crate::home::Home;
use crate::integrity::{Lock, sha256_hex};

pub use enrol::enrol;
pub use leave::leave;
pub use mcp::{connect as mcp_connect, status as mcp_status};
pub use status::status;

/// The checks `enrol` and `leave` make first: no agent among the parents,
/// then a terminal (AGENTS.md §7).
fn person(command: &str) -> Result<()> {
    crate::terminal::refuse_agent(command)?;
    if !crate::terminal::interactive() {
        bail!("`{command}` must be run by a person in a terminal, not from a hook or script");
    }
    Ok(())
}

/// Whether the lock pins `path` as missing, or there is no lock.
fn pinned_absent(home: &Home, path: &Path) -> bool {
    match Lock::load(&home.lock_path()) {
        Ok(lock) => lock.pins_absent(path) || !lock.pins(path),
        Err(_) => !home.lock_path().exists(),
    }
}

/// Whether the lock pins `text` as `path`'s content.
fn pinned_as(home: &Home, path: &Path, text: &str) -> bool {
    Lock::load(&home.lock_path())
        .ok()
        .and_then(|lock| {
            lock.pinned_digest(path)
                .map(|d| d == sha256_hex(text.as_bytes()))
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests;
