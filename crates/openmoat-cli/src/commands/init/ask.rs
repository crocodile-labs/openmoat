//! `openmoat init`'s one question (ADR-151): the agents it found, named on
//! one line, then `Protect them? [Y/n/d]` for all of them together. `d` shows
//! the diff of every file it would change, then asks again. An agent that
//! needs no change, and whose record stays the same, is not part of the
//! question: a yes would change nothing (`preview::nothing_to_do`); it is
//! listed as already set up.

use std::io::Write as _;
use std::path::Path;

use anyhow::Result;
use openmoat_hosts::Host;

use super::preview::{self, Change};
use crate::home::Home;
use crate::install::{HookState, HostConfig};
use crate::render::{Deferred, clean};
use crate::report::{Mark, Paths, Style};
use crate::sandbox::Plan;

/// One agent found, with what `init` would change there.
struct Found<'a> {
    config: &'a HostConfig,
    dir: String,
    changes: Vec<Change>,
    /// `None` when there is nothing to ask.
    what: Option<String>,
}

/// How `init` asks.
pub(super) struct Asking<'a> {
    pub plan: Option<&'a Plan>,
    /// Each agent's line and each file's summary before the question.
    pub verbose: bool,
    /// Ask about every agent, even one with nothing to change: a yes does
    /// more than its files (`--mcp-proxy` wraps the servers of each agent
    /// accepted).
    pub every_agent: bool,
}

/// The person's answer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// Every agent found: those asked about and those already set up.
    Yes(Vec<Host>),
    /// No: the agents already set up, which keep what they have, and the
    /// ids of those asked about, for the hint.
    No {
        set_up: Vec<Host>,
        asked: Vec<&'static str>,
    },
}

/// Name `found` and ask once about all that would change.
pub(super) fn ask(
    home: &Home,
    found: &[HostConfig],
    binary: &Path,
    asking: &Asking<'_>,
    out: &mut Deferred,
) -> Result<Answer> {
    let (style, paths) = (Style::detect(), Paths::detect());
    let mut agents = Vec::new();
    for config in found {
        let changes = preview::changes(home, config, binary, asking.plan)?;
        let what = if !asking.every_agent && preview::nothing_to_do(home, config, binary, &changes)?
        {
            None
        } else if changes.is_empty() {
            Some("no change to its files".to_owned())
        } else {
            let installed = config.state(binary) == HookState::Installed;
            Some(preview::what(&changes, installed))
        };
        agents.push(Found {
            config,
            dir: paths.path(config.dir()),
            changes,
            what,
        });
    }
    let all: Vec<Host> = agents.iter().map(|a| a.config.host).collect();
    let (asked, set_up): (Vec<&Found<'_>>, Vec<&Found<'_>>) =
        agents.iter().partition(|a| a.what.is_some());
    let names = |list: &[&Found<'_>]| -> Vec<&'static str> {
        list.iter().map(|a| a.config.host.display_name()).collect()
    };
    let widths = Widths {
        name: width(agents.iter().map(|a| a.config.host.display_name())),
        dir: width(agents.iter().map(|a| a.dir.as_str())),
    };
    if asked.is_empty() {
        for agent in &set_up {
            let line = widths.line(agent.config.host.display_name(), &agent.dir, None, style);
            writeln!(out, "{line}")?;
        }
        return Ok(Answer::Yes(all));
    }
    writeln!(
        out,
        "{}",
        found_line(&names(&agents.iter().collect::<Vec<_>>()))
    )?;
    for agent in &set_up {
        let line = widths.line(agent.config.host.display_name(), &agent.dir, None, style);
        writeln!(out, "{line}")?;
    }
    if asking.verbose {
        for agent in &asked {
            let name = agent.config.host.display_name();
            writeln!(
                out,
                "{}",
                widths.line(name, &agent.dir, agent.what.as_deref(), style)
            )?;
            preview::summary(agent.config, &agent.changes, out)?;
        }
    }
    let question = question(&names(&asked), set_up.is_empty());
    loop {
        write!(out, "{question}")?;
        out.flush()?;
        // End of input is a no: nothing is changed that a person did not accept.
        let answer = crate::terminal::read_answer()?;
        if answer.is_empty() {
            writeln!(out)?;
            break;
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "d" | "diff" => {
                for agent in &asked {
                    preview::diff(&agent.changes, out)?;
                }
            }
            "" | "y" | "yes" => return Ok(Answer::Yes(all)),
            _ => break,
        }
    }
    Ok(Answer::No {
        set_up: set_up.iter().map(|a| a.config.host).collect(),
        asked: asked.iter().map(|a| a.config.host.id()).collect(),
    })
}

/// What an agent with nothing to change shows in place of its change.
const SET_UP: &str = "already set up";

/// `  OpenMoat found 3 agents: Claude Code, Codex, Cursor`.
pub(super) fn found_line(names: &[&str]) -> String {
    let count = crate::report::count(names.len(), "agent");
    format!("  OpenMoat found {count}: {}", names.join(", "))
}

/// The one question: about all the agents found (`all`), or, when some are
/// set up already, about the others by name.
pub(super) fn question(asked: &[&str], all: bool) -> String {
    let whom = match (all, asked) {
        (true, [_]) => "it".to_owned(),
        (true, _) => "them".to_owned(),
        (false, _) => asked.join(", "),
    };
    format!("  Protect {whom}? Each file is backed up first.  [Y/n/d] ")
}

/// What `n` prints: nothing changed, and how to pick some of the agents.
pub(super) fn declined(asked: &[&str]) -> String {
    format!(
        "· Nothing changed. To protect only some of them: openmoat init --hosts <id>,… ({})",
        asked.join(", ")
    )
}

/// The columns of the agent lines.
pub(super) struct Widths {
    pub name: usize,
    pub dir: usize,
}

impl Widths {
    /// An agent's line: its name, its directory and what it would get; `already
    /// set up ✔` when there is nothing to ask (`what` is `None`).
    pub fn line(&self, name: &str, dir: &str, what: Option<&str>, style: Style) -> String {
        let (name_w, dir_w) = (self.name, self.dir);
        let head = clean(&format!("  {name:<name_w$}  {dir:<dir_w$}")).into_owned();
        match what {
            Some(what) => format!("{head}  {what}"),
            None => format!("{head}  {SET_UP} {}", style.mark(Mark::Ok)),
        }
    }
}

/// The widest of `texts`, in characters.
fn width<'a>(texts: impl Iterator<Item = &'a str>) -> usize {
    texts.map(|t| t.chars().count()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_question_names_every_agent_found() {
        assert_eq!(
            found_line(&["Claude Code", "Codex", "Cursor"]),
            "  OpenMoat found 3 agents: Claude Code, Codex, Cursor"
        );
        assert_eq!(found_line(&["Codex"]), "  OpenMoat found 1 agent: Codex");
        assert_eq!(
            question(&["Claude Code", "Codex"], true),
            "  Protect them? Each file is backed up first.  [Y/n/d] "
        );
        assert_eq!(
            question(&["Codex"], true),
            "  Protect it? Each file is backed up first.  [Y/n/d] "
        );
        assert_eq!(
            question(&["Codex", "Cursor"], false),
            "  Protect Codex, Cursor? Each file is backed up first.  [Y/n/d] "
        );
    }

    #[test]
    fn a_no_names_the_ids_to_pick_from() {
        assert_eq!(
            declined(&["claude-code", "codex"]),
            "· Nothing changed. To protect only some of them: openmoat init --hosts <id>,… \
             (claude-code, codex)"
        );
    }

    #[test]
    fn an_agent_set_up_already_is_marked_and_not_asked() {
        let widths = Widths {
            name: "Claude Code".len(),
            dir: "~/.openclaw".len(),
        };
        let style = Style::new(false, None);
        assert_eq!(
            widths.line("OpenClaw", "~/.openclaw", None, style),
            "  OpenClaw     ~/.openclaw  already set up ✔"
        );
        assert_eq!(
            widths.line("Codex", "~/.codex", Some("adds hook"), style),
            "  Codex        ~/.codex     adds hook"
        );
    }
}
