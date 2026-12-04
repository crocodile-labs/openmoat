//! `openmoat cloud status`: whether this machine is enrolled, in which
//! organisation, what its Cloud sink shares, whether a person accepted it,
//! and when it last sent. Reads files only; prints neither the token nor the
//! key.

use std::io::Write as _;

use anyhow::Result;
use openmoat_protocol::Group;
use openmoat_protocol::enrol::KeyMode;
use serde::Serialize;

use crate::cli::{CloudStatusArgs, Format};
use crate::cloud::{Record, SINK_ID, Stored};
use crate::delivery::{CloudSink, State, config_parse};
use crate::exit::Code;
use crate::home::Home;
use crate::render::{self, Deferred};

/// What `--format json` prints.
#[derive(Debug, Serialize)]
struct Status {
    enrolled: bool,
    org: Option<String>,
    machine: Option<String>,
    name: Option<String>,
    api: Option<String>,
    /// The protocol version Cloud wrote at enrolment.
    protocol: Option<String>,
    /// Who holds the organisation key (ADR-156).
    key_mode: Option<KeyMode>,
    /// The Cloud sink of `delivery.yaml`; `null` when it has none.
    sink: Option<SinkStatus>,
}

/// The Cloud sink, and its progress.
#[derive(Debug, Serialize)]
struct SinkStatus {
    /// A person accepted `delivery.yaml` as it is: the sink may send.
    accepted: bool,
    full_text: bool,
    share: Vec<&'static str>,
    share_names: bool,
    last_sent_ms: Option<i64>,
    delivered: u64,
    last_error: Option<String>,
    paused: Option<String>,
}

pub fn status(args: &CloudStatusArgs) -> Result<Code> {
    let home = Home::locate()?;
    let record = Stored::record(&home.delivery_dir())?;
    let sink = cloud_sink(&home);
    let accepted = matches!(crate::delivery::load_pinned(&home), Ok(Some(_)));
    let state = State::load(&State::path(&home, SINK_ID)).unwrap_or_default();
    let status = build(record.as_ref(), sink.as_ref(), accepted, &state);
    if args.format == Format::Json {
        render::json(&status)?;
        return Ok(Code::Ok);
    }
    let mut out = Deferred::default();
    text(&mut out, &status, sink.as_ref())?;
    out.finish()?;
    Ok(Code::Ok)
}

/// The Cloud sink of `delivery.yaml` as it is on disk, accepted or not.
fn cloud_sink(home: &Home) -> Option<CloudSink> {
    let text = std::fs::read_to_string(home.delivery_config_path()).ok()?;
    let config = config_parse(&text, home).ok()?;
    config.sinks.into_iter().find_map(|s| s.cloud)
}

fn build(
    record: Option<&Record>,
    sink: Option<&CloudSink>,
    accepted: bool,
    state: &State,
) -> Status {
    Status {
        enrolled: record.is_some(),
        org: record.map(|r| r.org.to_string()),
        machine: record.map(|r| r.machine.to_string()),
        name: record.and_then(|r| r.name.as_ref().map(ToString::to_string)),
        api: record.map(|r| r.api.clone()),
        protocol: record.map(|r| r.protocol.to_string()),
        key_mode: record.map(|r| r.key_mode),
        sink: sink.map(|s| SinkStatus {
            accepted,
            full_text: s.full_text,
            share: s.share.groups().map(Group::name).collect(),
            share_names: s.share.names().is_some(),
            last_sent_ms: state.last_success_ms,
            delivered: state.delivered,
            last_error: state.last_error.clone(),
            paused: state.paused.clone(),
        }),
    }
}

fn text(out: &mut Deferred, status: &Status, sink: Option<&CloudSink>) -> Result<()> {
    let Some(org) = &status.org else {
        writeln!(
            out,
            "This machine is not enrolled in OpenMoat Cloud. `openmoat cloud enrol <org>` signs \
             it in."
        )?;
        return Ok(());
    };
    let who = status.name.as_deref().unwrap_or("This machine");
    writeln!(out, "✓ {who} is enrolled in {org}\n")?;
    writeln!(
        out,
        "  Machine         {}",
        status.machine.as_deref().unwrap_or("-")
    )?;
    let key = match status.key_mode {
        Some(KeyMode::CloudHeld) => "held by OpenMoat Cloud, encrypted, never used",
        _ => "held by your company; Cloud never has it",
    };
    writeln!(out, "  Key             {key}")?;
    let (Some(sink), Some(progress)) = (sink, &status.sink) else {
        writeln!(
            out,
            "  Sends           nothing: delivery.yaml has no Cloud sink"
        )?;
        return Ok(());
    };
    writeln!(
        out,
        "  Sends           {}",
        crate::cloud::sends(&sink.share, sink.full_text)
    )?;
    let accepted = if progress.accepted {
        "yes"
    } else {
        "no: run `openmoat doctor --accept` to start sending"
    };
    writeln!(out, "  Accepted        {accepted}")?;
    let last = progress
        .last_sent_ms
        .map_or_else(|| "never".to_owned(), crate::time::timestamp);
    writeln!(out, "  Last sent       {last}")?;
    if let Some(paused) = &progress.paused {
        writeln!(out, "  Paused          {paused}")?;
    } else if let Some(error) = &progress.last_error {
        writeln!(out, "  Last error      {error}")?;
    }
    writeln!(out, "  Stop any time   openmoat cloud leave")?;
    Ok(())
}
