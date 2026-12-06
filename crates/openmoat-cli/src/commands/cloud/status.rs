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
use crate::delivery::{CloudSink, State, UNAUTHORIZED, config_parse, http_error};
use crate::exit::Code;
use crate::home::Home;
use crate::render::{self, Deferred};
use crate::report::{Mark, Style};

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

/// What the Cloud sink sends: full call text or metadata, and the share groups.
#[derive(Debug, Serialize)]
struct SinkSends {
    full_text: bool,
    share: Vec<&'static str>,
    share_names: bool,
}

/// The Cloud sink, and its progress.
#[derive(Debug, Serialize)]
struct SinkStatus {
    /// A person accepted `delivery.yaml` as it is: the sink may send.
    accepted: bool,
    /// What the sink sends; flattened, so the JSON keeps its fields at this level.
    #[serde(flatten)]
    sends: SinkSends,
    last_sent_ms: Option<i64>,
    delivered: u64,
    last_error: Option<String>,
    paused: Option<String>,
    /// Cloud refused the machine token (`HTTP 401`): it was revoked in the
    /// console or has expired. The sink is paused; nothing is sent until the
    /// machine leaves and enrols again.
    token_refused: bool,
}

pub fn status(args: &CloudStatusArgs) -> Result<Code> {
    let home = Home::locate()?;
    let (status, sink) = load(&home)?;
    if args.format == Format::Json {
        render::json(&status)?;
        return Ok(Code::Ok);
    }
    let mut out = Deferred::default();
    text(&mut out, &status, sink.as_ref(), crate::time::now_ms())?;
    out.finish()?;
    Ok(Code::Ok)
}

/// What `status` prints as text for `home`, as at `now_ms` (the tests').
#[cfg(test)]
pub(super) fn shown(home: &Home, now_ms: i64) -> Result<String> {
    let (status, sink) = load(home)?;
    let mut out = Deferred::capturing();
    text(&mut out, &status, sink.as_ref(), now_ms)?;
    Ok(out.captured())
}

/// The status of `home`'s enrolment, and its Cloud sink as it is on disk.
fn load(home: &Home) -> Result<(Status, Option<CloudSink>)> {
    let record = Stored::record(&home.delivery_dir())?;
    let sink = cloud_sink(home);
    let accepted = matches!(crate::delivery::load_pinned(home), Ok(Some(_)));
    let state = State::load(&State::path(home, SINK_ID)).unwrap_or_default();
    let status = build(record.as_ref(), sink.as_ref(), accepted, &state);
    Ok((status, sink))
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
            sends: SinkSends {
                full_text: s.full_text,
                share: s.share.groups().map(Group::name).collect(),
                share_names: s.share.names().is_some(),
            },
            last_sent_ms: state.last_success_ms,
            delivered: state.delivered,
            last_error: state.last_error.clone(),
            paused: state.paused.clone(),
            token_refused: state.paused.as_deref() == Some(http_error(UNAUTHORIZED).as_str()),
        }),
    }
}

fn text(out: &mut Deferred, status: &Status, sink: Option<&CloudSink>, now_ms: i64) -> Result<()> {
    let Some(org) = &status.org else {
        writeln!(
            out,
            "This machine is not enrolled in OpenMoat Cloud. `openmoat cloud enrol <org>` signs \
             it in."
        )?;
        return Ok(());
    };
    let who = status.name.as_deref().unwrap_or("This machine");
    let refused = status.sink.as_ref().is_some_and(|s| s.token_refused);
    let style = Style::detect();
    if refused {
        let line = format!(
            "✗ {who} is enrolled in {org}, but Cloud refuses its token: it was revoked or has \
             expired"
        );
        writeln!(out, "{}\n", style.tint(Mark::Broken, &line))?;
    } else {
        let line = format!("✓ {who} is enrolled in {org}");
        writeln!(out, "{}\n", style.tint(Mark::Ok, &line))?;
    }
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
    let last = progress.last_sent_ms.map_or_else(
        || "never".to_owned(),
        |ms| {
            format!(
                "{} · {}",
                crate::time::timestamp(ms),
                crate::time::ago(ms, now_ms)
            )
        },
    );
    writeln!(out, "  Last sent       {last}")?;
    if refused {
        writeln!(
            out,
            "  Last error      token revoked or expired ({})",
            http_error(UNAUTHORIZED)
        )?;
    } else if let Some(paused) = &progress.paused {
        writeln!(out, "  Paused          {paused}")?;
    } else if let Some(error) = &progress.last_error {
        writeln!(out, "  Last error      {error}")?;
    }
    writeln!(out, "  Stop any time   openmoat cloud leave")?;
    if let Some(note) = closing(progress.accepted, progress.paused.is_some(), refused, org) {
        writeln!(out, "\n{note}")?;
    }
    Ok(())
}

/// F-11-3: signing out of the console (or out everywhere) never touches the
/// machine token, so a sending machine says so after the table.
pub(super) const SIGNED_OUT_NOTE: &str = "Nothing changed on the machine: it keeps checking every \
                                          call and keeps reporting.\nA machine token is not a \
                                          browser session.";

/// The lines after the table: the next step for a refused token, the
/// sign-out note while the machine sends, and nothing otherwise.
pub(super) fn closing(accepted: bool, paused: bool, refused: bool, org: &str) -> Option<String> {
    if refused {
        return Some(format!(
            "This machine keeps checking every call; Cloud refuses only its reports.\nNext: stop \
             sending, then join again if you should:\n  openmoat cloud leave\n  openmoat cloud \
             enrol {org}"
        ));
    }
    (accepted && !paused).then(|| SIGNED_OUT_NOTE.to_owned())
}
