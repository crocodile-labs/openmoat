//! What a changed `delivery.yaml` sends OpenMoat Cloud, named before
//! `openmoat doctor --accept` re-pins it (ADR-153 decision 2): the Cloud
//! sink added or removed, each `share:` group turned on or off, and
//! `share_names`, `full_text` and `inventory` when they change.
//!
//! The change is read against the copy of `delivery.yaml` the last re-pin
//! kept (`integrity/accepted.rs`); without a trusted copy, every setting of
//! the sink is named as new.

use std::io::Write;

use anyhow::Result;
use openmoat_protocol::Group;

use crate::delivery::{CloudSink, config_parse};
use crate::home::Home;
use crate::integrity::{Lock, accepted};

/// The Cloud sink of a `delivery.yaml` text, with its address.
fn cloud_of(home: &Home, text: &str) -> Option<(String, CloudSink)> {
    let config = config_parse(text, home).ok()?;
    config
        .sinks
        .into_iter()
        .find_map(|s| s.cloud.map(|cloud| (s.url, cloud)))
}

/// The lines naming what a change from `before` to `now` shares.
pub(super) fn changes(before: Option<&CloudSink>, now: Option<(&str, &CloudSink)>) -> Vec<String> {
    let Some((url, sink)) = now else {
        return if before.is_some() {
            vec!["Cloud delivery: removed; nothing more is sent to Cloud".to_owned()]
        } else {
            Vec::new()
        };
    };
    let mut lines = vec![format!(
        "Cloud delivery: {} → {} ({})",
        crate::cloud::sends(&sink.share, sink.full_text),
        url.trim_start_matches("https://"),
        sink.org
    )];
    for group in Group::ALL {
        let was = before.is_some_and(|b| b.share.has(group));
        match (was, sink.share.has(group)) {
            (false, true) => lines.push(format!("  + {}: {}", group.name(), group.sends())),
            (true, false) => lines.push(format!("  - {}: {}", group.name(), group.sends())),
            _ => {}
        }
    }
    let names_was = before.is_some_and(|b| b.share.names().is_some());
    let names_now = sink.share.names().is_some();
    if names_was != names_now {
        let sign = if names_now { '+' } else { '-' };
        lines.push(format!(
            "  {sign} share_names: the names of repositories and MCP servers"
        ));
    }
    let text_was = before.is_some_and(|b| b.full_text);
    if text_was != sink.full_text {
        let sign = if sink.full_text { '+' } else { '-' };
        lines.push(format!("  {sign} full_text: each call's masked text"));
    }
    let inventory_was = before.is_some_and(|b| b.inventory);
    if inventory_was != sink.inventory {
        let sign = if sink.inventory { '+' } else { '-' };
        lines.push(format!("  {sign} {INVENTORY_LINE}"));
    }
    lines
}

/// What `inventory: true` sends, as `doctor --accept` names it.
const INVENTORY_LINE: &str = "inventory: which agents are installed and how they are protected; \
                              config file names, counts, times; no path, no content";

/// Name what the drifted `delivery.yaml` sends Cloud; nothing when it did
/// not change or names no Cloud sink before or after.
pub(super) fn show(out: &mut impl Write, home: &Home, lock: Option<&Lock>) -> Result<()> {
    let path = home.delivery_config_path();
    let changed = match lock {
        Some(lock) if lock.pins(&path) => lock.verify_one(&path).is_some(),
        // Not pinned: a file that exists is new to the lock.
        _ => path.exists(),
    };
    if !changed {
        return Ok(());
    }
    let now = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| cloud_of(home, &text));
    let previous = lock.and_then(|lock| accepted::previous_delivery(home, lock));
    let before = previous.as_deref().and_then(|text| cloud_of(home, text));
    let lines = changes(
        before.as_ref().map(|(_, sink)| sink),
        now.as_ref().map(|(url, sink)| (url.as_str(), sink)),
    );
    if lines.is_empty() {
        return Ok(());
    }
    writeln!(out)?;
    let style = crate::report::Style::detect();
    for line in lines {
        // A group turned on reads green, one turned off red.
        let line = match line.trim_start().chars().next() {
            Some('+') => style.tint(crate::report::Mark::Ok, &line),
            Some('-') => style.tint(crate::report::Mark::Broken, &line),
            _ => line,
        };
        writeln!(out, "{line}")?;
    }
    let had_file = lock.is_some_and(|l| l.pins(&path) && !l.pins_absent(&path));
    if previous.is_none() && now.is_some() && had_file {
        writeln!(
            out,
            "  (the delivery.yaml last accepted is unknown: every setting is named as new)"
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use openmoat_protocol::Share;
    use openmoat_protocol::ids::OrgSlug;

    use super::*;

    fn sink(groups: &[&str], names: bool, full_text: bool) -> CloudSink {
        CloudSink {
            org: OrgSlug::new("acme-labs").unwrap(),
            share: Share::parse(groups.iter().copied(), names).unwrap(),
            full_text,
            repository_salt: None,
            inventory: false,
            delivery_dir: std::path::PathBuf::new(),
        }
    }

    const URL: &str = "https://api.openmoat.dev";

    #[test]
    fn a_new_sink_names_what_it_sends_and_nothing_more() {
        let lines = changes(None, Some((URL, &sink(&[], false, false))));
        assert_eq!(
            lines,
            ["Cloud delivery: metadata only · full text off → api.openmoat.dev (acme-labs)"]
        );
    }

    #[test]
    fn each_group_turned_on_or_off_is_named() {
        let before = sink(&["usage"], false, false);
        let now = sink(&["taint", "identities"], true, true);
        let lines = changes(Some(&before), Some((URL, &now)));
        assert!(
            lines[0].contains("metadata + taint, identities"),
            "{lines:?}"
        );
        for expected in [
            "  + taint: which calls made a session stricter, as rule id and kind",
            "  - usage: each session's model name and token counts",
            "  + identities: keyed hashes of each call's repository and MCP server",
            "  + share_names: the names of repositories and MCP servers",
            "  + full_text: each call's masked text",
        ] {
            assert!(lines.iter().any(|l| l == expected), "{expected}: {lines:?}");
        }
        assert_eq!(lines.len(), 6, "{lines:?}");
    }

    /// An enrolment's sink names the inventory as new; an older sink turned
    /// on later names it the same way, and turning it off is named too.
    #[test]
    fn the_inventory_turned_on_or_off_is_named() {
        let off = sink(&[], false, false);
        let on = CloudSink {
            inventory: true,
            ..off.clone()
        };
        let expected = format!("  + {INVENTORY_LINE}");
        for before in [None, Some(&off)] {
            let lines = changes(before, Some((URL, &on)));
            assert_eq!(lines.len(), 2, "{lines:?}");
            assert_eq!(lines[1], expected);
        }
        let lines = changes(Some(&on), Some((URL, &off)));
        assert_eq!(lines[1], format!("  - {INVENTORY_LINE}"));
        assert_eq!(changes(Some(&on), Some((URL, &on))).len(), 1);
    }

    #[test]
    fn a_removed_sink_says_so_and_no_sink_says_nothing() {
        let before = sink(&[], false, false);
        assert_eq!(
            changes(Some(&before), None),
            ["Cloud delivery: removed; nothing more is sent to Cloud"]
        );
        assert_eq!(changes(None, None), Vec::<String>::new());
    }
}
