use openmoat_hosts::Host;

use super::super::ask::{found_line, question};
use super::*;
use crate::protection::Level;

fn agent(id: &str, level: Level) -> Protection {
    let host = Host::ALL.into_iter().find(|h| h.id() == id).unwrap();
    Protection {
        host: host.id(),
        name: host.display_name(),
        level,
        reason: None,
        gaps: "",
        limit: None,
        required: None,
        os_sandbox: None,
        score: None,
        hook_failure: None,
    }
}

fn rendered(done: &Done<'_>) -> String {
    let mut text = Vec::new();
    let paths = report::Paths::under(Some(Path::new("/Users/you")));
    done.render(Style::new(false, None), &paths, &mut text)
        .unwrap();
    String::from_utf8(text).unwrap()
}

/// The whole of a first `init` at a terminal: the agents named, one question,
/// then a few lines (ADR-151).
#[test]
fn init_ends_with_the_count_the_steps_left_and_how_to_undo() {
    let names = ["Claude Code", "Codex", "Cursor"];
    let mut shown = format!("{}\n{}y\n", found_line(&names), question(&names, true));
    let agents = [
        agent("claude-code", Level::HookAndOsSandbox),
        agent("codex", Level::HookAndOsSandbox),
        agent("cursor", Level::HookAndOsSandbox),
    ];
    let steps = Steps {
        trust: vec![(
            "Codex",
            crate::install::trust_note::step(Host::Codex).unwrap(),
        )],
        update: None,
        changed: true,
    };
    let done = Done {
        agents: &agents,
        steps: &steps,
        backups: 2,
        verbose: false,
    };
    shown.push_str(&rendered(&done));
    println!("{shown}");
    assert_eq!(
        shown,
        "  OpenMoat found 3 agents: Claude Code, Codex, Cursor\n\
         \x20 Protect them? Each file is backed up first.  [Y/n/d] y\n\
         \n\
         ✔ 3 agents protected\n\
         \x20 Codex: open Codex and trust OpenMoat's hooks in /hooks; Codex runs a changed hook \
         only then\n\
         \x20 Restart your agents (a new session reads the new settings)\n\
         \n\
         Try it: openmoat policy check \"cat ~/.ssh/id_rsa\"\n\
         Undo any time: openmoat uninstall\n"
    );
    assert!(
        rendered(&done).lines().count() <= 8,
        "short: {}",
        rendered(&done)
    );
}

/// `--verbose` adds each agent's protection, and where to look further.
#[test]
fn verbose_shows_each_agents_protection_and_the_backups() {
    let agents = [
        agent("claude-code", Level::HookAndOsSandbox),
        agent("openclaw", Level::HookOnly),
    ];
    let steps = Steps::default();
    let done = Done {
        agents: &agents,
        steps: &steps,
        backups: 2,
        verbose: true,
    };
    let shown = rendered(&done);
    assert!(shown.contains("  Agent        Protection\n"), "{shown}");
    assert!(
        shown.contains("  Claude Code  ✔ hook + OS sandbox\n"),
        "{shown}"
    );
    assert!(shown.contains("  OpenClaw     ✔ hook only\n"), "{shown}");
    assert!(
        shown.ends_with("Backups saved · check any time: openmoat status\n"),
        "{shown}"
    );
}

#[test]
fn nothing_changed_needs_no_restart_and_names_no_trust_step() {
    let agents = [agent("claude-code", Level::HookAndOsSandbox)];
    let steps = Steps::default();
    let done = Done {
        agents: &agents,
        steps: &steps,
        backups: 0,
        verbose: false,
    };
    let shown = rendered(&done);
    assert!(!shown.contains("Restart"), "{shown}");
    assert!(!shown.contains("Backups saved"), "{shown}");
    assert!(!shown.contains("Protection"), "no table: {shown}");
    assert!(shown.contains("\nTry it:"), "{shown}");
}

#[test]
fn an_agent_left_unprotected_is_counted_and_named() {
    let mut broken = agent("gemini-cli", Level::NotProtected);
    broken.reason = Some("hook missing".to_owned());
    let agents = [agent("claude-code", Level::HookAndOsSandbox), broken];
    let steps = Steps::default();
    let done = Done {
        agents: &agents,
        steps: &steps,
        backups: 0,
        verbose: false,
    };
    let shown = rendered(&done);
    assert!(shown.contains("! 1 of 2 agents protected"), "{shown}");
    assert!(
        shown.contains("Gemini CLI  ✗ not protected (hook missing)"),
        "{shown}"
    );
    assert!(
        !shown.contains("Claude Code"),
        "only the one to fix: {shown}"
    );
}
