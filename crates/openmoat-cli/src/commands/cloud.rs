//! `openmoat cloud enrol`, `leave` and `status` (ADR-152 decision 6, ADR-153
//! decision 10).
//!
//! `enrol` and `leave` change where the audit log goes, so they are a
//! person's: each refuses without a terminal or with an agent among its
//! parents, and the default policy denies both to agents (`kernel-self`).
//! Neither sends an event: `enrol` writes the Cloud sink, which sends nothing
//! until a person accepts it with `openmoat doctor --accept` (which asks for
//! the possession code when the gate is on, ADR-117); `leave` only ever sends
//! less. `status` reads files and changes nothing, so agents may run it.

mod enrol;
mod leave;
mod status;

use anyhow::{Result, bail};

pub use enrol::enrol;
pub use leave::leave;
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

#[cfg(test)]
mod tests;
