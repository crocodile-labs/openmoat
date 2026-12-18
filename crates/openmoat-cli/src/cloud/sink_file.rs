//! Adding the Cloud sink to `delivery.yaml` and taking it out again, as text,
//! so a person's own sinks, comments and layout stay as they wrote them.
//! Every edit is checked by reading the result back with the same parser
//! audit delivery uses: an edit whose result does not read as the old sinks
//! plus (or minus) exactly the Cloud sink is refused, and the person is told
//! what to change by hand.

use anyhow::{Result, bail, ensure};
use openmoat_protocol::Share;
use openmoat_protocol::ids::OrgSlug;

use super::SINK_ID;
use crate::delivery::{Config, config_parse, sink_yaml};
use crate::home::Home;

/// The ids of `config`'s sinks.
fn ids(config: &Config) -> Vec<&str> {
    config.sinks.iter().map(|s| s.id.as_str()).collect()
}

/// `current` (the file's text, `None` when there is none) with the Cloud sink
/// for `org` at `api` added, sharing no group. A new file names `machine`.
pub fn add_sink(
    home: &Home,
    current: Option<&str>,
    api: &str,
    org: &OrgSlug,
    machine: &str,
) -> Result<String> {
    add_sink_sharing(home, current, api, org, machine, &Share::none())
}

/// [`add_sink`], the sink sharing the groups of `share`.
pub fn add_sink_sharing(
    home: &Home,
    current: Option<&str>,
    api: &str,
    org: &OrgSlug,
    machine: &str,
    share: &Share,
) -> Result<String> {
    let block = sink_yaml(SINK_ID, api, org, share);
    let Some(current) = current else {
        let text = format!("version: 1\nmachine: {machine}\nsinks:\n{block}");
        config_parse(&text, home)?;
        return Ok(text);
    };
    let old = config_parse(current, home)?;
    if old.sinks.iter().any(|s| s.cloud.is_some()) {
        bail!("this machine is enrolled already; `openmoat cloud leave` first");
    }
    ensure!(
        old.sinks.iter().all(|s| s.id != SINK_ID),
        "a sink of {} is named `{SINK_ID}` already; rename it first",
        home.delivery_config_path().display()
    );
    let mut text = current.to_owned();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&block);
    let refuse = || {
        format!(
            "cannot add the Cloud sink to {} without changing your own sinks: put `sinks:` \
             last in the file, or add this under it yourself:\n{block}",
            home.delivery_config_path().display()
        )
    };
    let new = config_parse(&text, home).map_err(|_| anyhow::Error::msg(refuse()))?;
    let mut expected = ids(&old);
    expected.push(SINK_ID);
    ensure!(ids(&new) == expected, "{}", refuse());
    Ok(text)
}

/// What taking the Cloud sink out leaves.
#[derive(Debug, PartialEq, Eq)]
pub enum Removed {
    /// The file without it.
    Rewritten(String),
    /// It was the only sink: the file goes.
    Emptied,
    /// The file names no Cloud sink.
    Absent,
}

/// `current` without its Cloud sink.
pub fn remove_sink(home: &Home, current: &str) -> Result<Removed> {
    let old = config_parse(current, home)?;
    let Some(cloud) = old.sinks.iter().find(|s| s.cloud.is_some()) else {
        return Ok(Removed::Absent);
    };
    if old.sinks.len() == 1 {
        return Ok(Removed::Emptied);
    }
    let refuse = || {
        format!(
            "cannot take the Cloud sink out of {} as text; delete its entry (`- id: {}`) \
             yourself",
            home.delivery_config_path().display(),
            cloud.id
        )
    };
    let lines: Vec<&str> = current.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim() == format!("- id: {}", cloud.id))
        .ok_or_else(|| anyhow::Error::msg(refuse()))?;
    let indent = lines[start].len() - lines[start].trim_start().len();
    // The entry runs until the next line at its own depth or shallower: the
    // next sink, or the next top-level key.
    let end = lines[start + 1..]
        .iter()
        .position(|l| !l.trim().is_empty() && l.len() - l.trim_start().len() <= indent)
        .map_or(lines.len(), |i| start + 1 + i);
    let mut kept: Vec<&str> = lines[..start].to_vec();
    kept.extend_from_slice(&lines[end..]);
    let text = format!("{}\n", kept.join("\n"));
    let new = config_parse(&text, home).map_err(|_| anyhow::Error::msg(refuse()))?;
    let expected: Vec<&str> = ids(&old).into_iter().filter(|id| *id != cloud.id).collect();
    ensure!(ids(&new) == expected, "{}", refuse());
    Ok(Removed::Rewritten(text))
}
