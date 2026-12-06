use std::path::Path;

use openmoat_audit::{NewEvent, Store};
use openmoat_core::{Action, Decision, Verdict};

use super::{LATEST_DECISIONS, latest_decisions};
use crate::report::{Paths, Printer, Style};

/// F-4-21: `openmoat status` ends with "Latest decisions" over the newest
/// decisions, as the board draws them; with none, no heading at all.
#[test]
fn status_heads_the_newest_decisions_latest_decisions() {
    let store = Store::open_in_memory().unwrap();
    let decision = Decision::single(Verdict::Deny, "secrets-paths", "secret material");
    let action = Action::Shell {
        command: "cat ~/.ssh/id_rsa".to_owned(),
    };
    store
        .record_at(
            &NewEvent {
                host: "claude-code",
                session_id: "s1",
                call_id: None,
                cwd: Some("/p"),
                tool: "Bash",
                action: Some(&action),
                decision: &decision,
                latency_us: 900,
            },
            1_764_839_523_000,
        )
        .unwrap();
    let recent = store.recent(10).unwrap();

    let mut text = Vec::new();
    let mut printer = Printer::new(
        &mut text,
        Style::new(false, None),
        Paths::under(Some(Path::new("/Users/you"))),
    );
    latest_decisions(&mut printer, &recent).unwrap();
    drop(printer);
    crate::render::event_table_to(&mut text, &recent).unwrap();
    let shown = String::from_utf8(text).unwrap();
    assert_eq!(LATEST_DECISIONS, "Latest decisions");
    let mut lines = shown.lines();
    assert_eq!(
        lines.next(),
        Some(""),
        "a blank line before the section: {shown}"
    );
    assert_eq!(lines.next(), Some("Latest decisions"), "{shown}");
    let header = lines.next().unwrap_or_default();
    assert!(header.starts_with("id   time (UTC)  host"), "{shown}");
    let row = lines.next().unwrap_or_default();
    assert!(
        row.contains("claude-code") && row.contains("deny") && row.contains("secrets-paths"),
        "{shown}"
    );

    let mut empty = Vec::new();
    let mut printer = Printer::new(&mut empty, Style::new(false, None), Paths::under(None));
    latest_decisions(&mut printer, &[]).unwrap();
    drop(printer);
    assert!(empty.is_empty(), "no decisions, no heading");
}
