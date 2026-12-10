//! Accepting the Cloud sink at the end of `openmoat cloud enrol --pair`
//! (ADR-163). The person approved this machine on the onboarding page, which
//! showed what Cloud receives, so the command accepts the one change it made
//! itself, as `openmoat doctor --accept` would have, and nothing else:
//!
//! - only when `delivery.yaml`, before the sink was added, was the file a
//!   person last accepted (the lock pinned those bytes, or pinned it as
//!   missing). Otherwise the new file holds changes no one saw: nothing is
//!   accepted and `openmoat doctor` is named;
//! - only the bytes enrol wrote, read back and refused if they changed since
//!   (`integrity::absent::pin_written`), and no other file: other drift stays
//!   for `openmoat doctor --accept`;
//! - after the possession code when the gate is on (ADR-117), as `doctor
//!   --accept` asks for it, and recorded in the policy-change ledger.
//!
//! `enrol` has made the person check (`commands::cloud::person`) before any of
//! it, so an agent cannot reach this path.

use anyhow::Result;

use crate::gate::Pass;
use crate::home::Home;
use crate::integrity;

/// The command, as the gate and its ledger name it.
const COMMAND: &str = "openmoat cloud enrol --pair";

/// Whether `current`, `delivery.yaml` as enrol read it before adding the sink
/// (`None`: no file), is the file a person last accepted. No readable lock is
/// never accepted.
pub(super) fn was_accepted(home: &Home, current: Option<&str>) -> bool {
    let path = home.delivery_config_path();
    home.lock_path().is_file()
        && match current {
            Some(text) => super::super::pinned_as(home, &path, text),
            None => super::super::pinned_absent(home, &path),
        }
}

/// The gate's pass for accepting the sink: at once when no possession factor
/// is enrolled, else after the person's code.
pub(super) fn gate(home: &Home) -> Result<Pass> {
    crate::gate::pass(home, COMMAND)
}

/// Pin `written`, the `delivery.yaml` enrol just wrote, under `pass`; whether
/// pinned files still differ from the lock (`openmoat doctor` names them).
pub(super) fn accept(home: &Home, pass: Pass, written: &str, sends: &str) -> Result<bool> {
    let path = home.delivery_config_path();
    let lock = integrity::absent::pin_written(home, &path, written.as_bytes())?;
    integrity::accepted::record_delivery(home, &lock);
    pass.record(
        home,
        "delivery.yaml re-pinned: the Cloud sink approved on the onboarding page",
        &[format!("Cloud sink: {sends}")],
    );
    Ok(!lock.verify().is_empty())
}
