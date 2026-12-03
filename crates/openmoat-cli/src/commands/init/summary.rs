//! The end of `openmoat init`, a few lines (ADR-151): how many agents are
//! protected, any left unprotected, the steps left to the person (only those
//! this run needs), how to try it and how to undo it. `--verbose` adds each
//! agent's protection.

use std::io::{self, Write as _};
use std::path::Path;

use anyhow::Result;
use openmoat_hosts::Host;

use crate::home::Home;
use crate::protection::Protection;
use crate::render::{Deferred, clean};
use crate::report::{self, Attention, Mark, Style};

/// What this run leaves to the person.
#[derive(Debug, Default)]
pub(super) struct Steps {
    /// Each agent whose own record of trusted hooks needs the person, with
    /// the step (Codex's `/hooks`).
    pub trust: Vec<(&'static str, &'static str)>,
    /// The policy update `openmoat policy upgrade` would offer.
    pub update: Option<String>,
    /// Whether an agent's files changed, so its running sessions are behind.
    pub changed: bool,
}

impl Steps {
    /// The steps left to the person, in the order to take them.
    fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .trust
            .iter()
            .map(|(name, step)| format!("{name}: {step}"))
            .collect();
        if let Some(update) = &self.update {
            lines.push(format!(
                "Review the new default rules ({update}): openmoat policy upgrade"
            ));
        }
        if self.changed {
            lines.push("Restart your agents (a new session reads the new settings)".to_owned());
        }
        lines
    }
}

/// The line that shows a protected agent at work.
const TRY_IT: &str = "Try it: openmoat policy check \"cat ~/.ssh/id_rsa\"";

/// The closing part of the output: the count, the table, the next steps and
/// the footer.
pub(super) fn write(
    home: &Home,
    binary: &Path,
    hosts: &[Host],
    steps: &Steps,
    backups: usize,
    verbose: bool,
    out: &mut Deferred,
) -> Result<()> {
    let agents: Vec<_> = crate::protection::report(home, binary)?
        .into_iter()
        .filter(|a| hosts.iter().any(|h| h.id() == a.host))
        .collect();
    let done = Done {
        agents: &agents,
        steps,
        backups,
        verbose,
    };
    let mut text = Vec::new();
    done.render(Style::detect(), &report::Paths::detect(), &mut text)?;
    out.write_all(&text)?;
    Ok(())
}

/// What `init` did, as the end of its output shows it.
pub(super) struct Done<'a> {
    /// The protection of each agent set up in this run.
    pub agents: &'a [Protection],
    pub steps: &'a Steps,
    /// How many backups OpenMoat holds of the agents' files.
    pub backups: usize,
    pub verbose: bool,
}

impl Done<'_> {
    /// A few lines: the count, any agent left unprotected, the steps left, how
    /// to try it and how to undo. `verbose` adds each agent's protection and
    /// where the backups are.
    pub fn render(&self, style: Style, paths: &report::Paths, out: &mut Vec<u8>) -> io::Result<()> {
        let (agents, steps, verbose) = (self.agents, self.steps, self.verbose);
        let protected = agents.iter().filter(|a| a.level.hooked()).count();
        if !agents.is_empty() {
            writeln!(out)?;
            let (mark, line) = if protected == agents.len() {
                (
                    Mark::Ok,
                    format!("{} protected", report::count(protected, "agent")),
                )
            } else {
                let all = report::count(agents.len(), "agent");
                (Mark::Attention, format!("{protected} of {all} protected"))
            };
            writeln!(out, "{} {line}", style.mark(mark))?;
            let table = report::agent_table(agents, &Attention::default(), verbose);
            write_rows(&table, verbose, style, paths, out)?;
        }
        for line in steps.lines() {
            writeln!(out, "  {}", clean(&line))?;
        }
        if agents.is_empty() {
            return Ok(());
        }
        writeln!(out)?;
        if protected > 0 {
            writeln!(out, "{TRY_IT}")?;
        }
        writeln!(out, "Undo any time: openmoat uninstall")?;
        if verbose {
            let mut footer = Vec::new();
            if self.backups > 0 {
                footer.push("Backups saved");
            }
            footer.push("check any time: openmoat status");
            writeln!(out, "{}", style.dim(&footer.join(" · ")))?;
        }
        Ok(())
    }
}

/// A row per agent, under an `Agent  Protection` header, with `verbose`; else
/// only the rows of agents that need the person (not protected, or below
/// what is required).
fn write_rows(
    table: &report::AgentTable,
    verbose: bool,
    style: Style,
    paths: &report::Paths,
    out: &mut Vec<u8>,
) -> io::Result<()> {
    let rows: Vec<&report::Row> = table
        .rows
        .iter()
        .filter(|r| verbose || r.mark != Mark::Ok)
        .collect();
    if rows.is_empty() {
        return Ok(());
    }
    write_table(&rows, verbose, style, paths, out)
}

/// `rows`, under an `Agent  Protection` header when `header`.
fn write_table(
    rows: &[&report::Row],
    header: bool,
    style: Style,
    paths: &report::Paths,
    out: &mut Vec<u8>,
) -> io::Result<()> {
    let width = rows
        .iter()
        .map(|r| r.label.chars().count())
        .max()
        .unwrap_or(0)
        .max(if header { "Agent".len() } else { 0 });
    if header {
        writeln!(out)?;
        let header = format!("  {:<width$}  Protection", "Agent");
        writeln!(out, "{}", style.dim(&header))?;
    }
    for row in rows {
        let text = paths.shorten(&clean(&row.text));
        let text = text.trim_end();
        writeln!(
            out,
            "  {:<width$}  {} {text}",
            clean(&row.label),
            style.mark(row.mark)
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
