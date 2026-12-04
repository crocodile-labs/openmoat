//! `openmoat cloud leave` (ADR-153 decision 10): tell Cloud to revoke this
//! machine's token (`machine-leave`), take the Cloud sink out of
//! `delivery.yaml`, delete the token, the organisation key and the record,
//! and say what was removed.
//!
//! Leaving only ever sends less, so the lock is re-pinned for
//! `delivery.yaml` alone, and only when the file matched its pin before:
//! a file with changes no person accepted is left for `openmoat doctor
//! --accept`, never accepted on the way out. When Cloud cannot be reached,
//! everything local is still removed and the person is told that the token
//! stays valid until someone revokes it in the console.

use std::io::Write as _;
use std::path::Path;

use anyhow::Result;
use openmoat_protocol::report::MachineLeave;
use openmoat_protocol::{CURRENT, Share};

use crate::cloud::{self, CloudEndpoint, HttpEndpoint, Removed, SINK_ID, Stored};
use crate::delivery::State;
use crate::exit::Code;
use crate::home::{self, Home};
use crate::integrity::{self, Lock, sha256_hex};
use crate::render::Deferred;

const COMMAND: &str = "openmoat cloud leave";

pub fn leave() -> Result<Code> {
    super::person(COMMAND)?;
    let home = Home::locate()?;
    let mut out = Deferred::default();
    let Some(stored) = Stored::load(&home.delivery_dir())? else {
        writeln!(
            out,
            "This machine is not enrolled in OpenMoat Cloud; nothing to remove."
        )?;
        out.finish()?;
        return Ok(Code::Ok);
    };
    // A record whose API no longer parses still leaves locally.
    let endpoint = cloud::api(&stored.record.api).and_then(HttpEndpoint::new);
    let endpoint: Option<&dyn CloudEndpoint> = endpoint.as_ref().ok().map(|e| e as _);
    run(&home, &stored, endpoint, &mut out)?;
    out.finish()?;
    Ok(Code::Ok)
}

/// Leave, telling Cloud through `endpoint` when there is one.
pub(super) fn run(
    home: &Home,
    stored: &Stored,
    endpoint: Option<&dyn CloudEndpoint>,
    out: &mut Deferred,
) -> Result<()> {
    writeln!(out, "Leaving {}\n", stored.record.org)?;
    writeln!(out, "  Cloud           {}", tell(stored, endpoint))?;
    writeln!(out, "  delivery.yaml   {}", take_out_sink(home)?)?;
    let deleted = Stored::delete(&home.delivery_dir())?;
    let state = State::path(home, SINK_ID);
    let _ = std::fs::remove_file(&state);
    writeln!(
        out,
        "  Deleted         {}",
        if deleted.is_empty() {
            "nothing: the token and the key were gone already".to_owned()
        } else {
            "the machine token, the organisation key and the enrolment record".to_owned()
        }
    )?;
    writeln!(
        out,
        "\n✓ This machine left {}; it stays protected locally.",
        stored.record.org
    )?;
    Ok(())
}

/// Send `machine-leave`; what became of it, as a person reads it.
fn tell(stored: &Stored, endpoint: Option<&dyn CloudEndpoint>) -> String {
    if !Share::none().sends::<MachineLeave>(stored.record.protocol) {
        return format!(
            "not told: it reads protocol {}, which has no leave message; revoke this \
             machine's token in the console",
            stored.record.protocol
        );
    }
    let Some(endpoint) = endpoint else {
        return "not told: its address no longer reads; revoke this machine's token in the \
                console"
            .to_owned();
    };
    let leave = MachineLeave {
        v: CURRENT,
        machine: stored.record.machine.clone(),
        ts_ms: crate::time::now_ms(),
    };
    match endpoint.leave(&stored.token, &leave) {
        Ok(()) => "told: this machine's token is revoked".to_owned(),
        Err(why) => format!(
            "could not be told ({why}): the token stays valid until someone revokes it in the \
             console"
        ),
    }
}

/// Take the Cloud sink out of `delivery.yaml`; what was done.
fn take_out_sink(home: &Home) -> Result<String> {
    let path = home.delivery_config_path();
    let Some(current) = super::enrol::read_optional(&path)? else {
        return Ok("no file: nothing to take out".to_owned());
    };
    let intact = pinned_as(home, &path, &current);
    let removed = match cloud::remove_sink(home, &current) {
        Ok(removed) => removed,
        Err(e) => return Ok(format!("left as it is: {e:#}")),
    };
    match removed {
        Removed::Absent => Ok("names no Cloud sink: left as it is".to_owned()),
        Removed::Emptied => {
            std::fs::remove_file(&path)?;
            let done = "the Cloud sink was its only sink: file removed";
            if intact {
                integrity::absent::pin_absent(home, &path)?;
                Ok(done.to_owned())
            } else if pinned_absent(home, &path) {
                // Enrolled and left before anyone accepted it: as before.
                Ok(done.to_owned())
            } else {
                Ok(format!(
                    "{done}; the file held other changes no one accepted: run `openmoat doctor \
                     --accept`"
                ))
            }
        }
        Removed::Rewritten(text) => {
            home::write_private(&path, text.as_bytes())?;
            let done = "the Cloud sink taken out; your other sinks are as they were";
            if intact {
                integrity::unpin(home, &[], &[path])?;
                Ok(done.to_owned())
            } else if pinned_as(home, &path, &text) {
                // The sink was the only change since a person accepted it.
                Ok(done.to_owned())
            } else {
                Ok(format!(
                    "{done}; it holds other changes no one accepted: run `openmoat doctor \
                     --accept`"
                ))
            }
        }
    }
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
