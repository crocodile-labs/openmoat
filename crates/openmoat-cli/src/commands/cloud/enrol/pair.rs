//! What `openmoat cloud enrol <org> --pair <code>` shows (ADR-163): no
//! browser and no question. The code to compare with the onboarding page
//! (`super::compare`, ADR-174), a wait with the time the code has left while the
//! person approves on the onboarding page, then one of: connected and sending,
//! refused on the page, or the code expired.

use std::io::Write as _;
use std::time::Duration;

use anyhow::Result;

use super::Plan;
use crate::cloud::Failure;
use crate::render::Deferred;
use crate::report::{Mark, Style};

/// The frames the waiting line turns through, one per redraw.
const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// The waiting line and the line under it; on a terminal ([`Plan::live`])
/// redrawn in place before each poll with the time left, elsewhere written once.
pub(super) struct Countdown {
    live: bool,
    shown: usize,
}

impl Countdown {
    pub(super) fn new(live: bool) -> Self {
        Self { live, shown: 0 }
    }

    /// Show `left`, the time the code has left.
    pub(super) fn show(&mut self, out: &mut Deferred, left: Duration) -> Result<()> {
        let style = Style::detect();
        let frame = FRAMES[self.shown % FRAMES.len()];
        let secs = left.as_secs();
        let line = format!(
            "{frame} Waiting for approval on your onboarding page… {}",
            style.dim(&format!("{}:{:02}", secs / 60, secs % 60))
        );
        match (self.shown, self.live) {
            (0, _) => {
                writeln!(out, "\n{line}")?;
                writeln!(out, "{}", style.dim("  ctrl+c cancel"))?;
            }
            // Up the two lines, clear the waiting line, write it, and back down.
            (_, true) => write!(out, "\x1b[2A\r\x1b[2K{line}\x1b[2B\r")?,
            (_, false) => {}
        }
        self.shown += 1;
        out.flush()?;
        Ok(())
    }
}

/// Whether Cloud's refusal of the start says the code is not one it takes
/// now: unknown, used or expired. Any `4xx` but `404`, which says there is no
/// such workspace; a Cloud that predates the field refuses the start the same
/// way, and the browser way the message names still works there.
pub(super) fn code_refused(failure: &Failure) -> bool {
    failure
        .refused_status()
        // 404: no such workspace; 429: too many tries, wait. Neither is the code's
        // fault, so each keeps its own message.
        .is_some_and(|status| (400..500).contains(&status) && !matches!(status, 404 | 429))
}

/// The code expired or was refused: how to start again, and what to do when
/// someone else's machine used the code first, which the page then shows.
pub(super) fn expired(plan: &Plan<'_>, out: &mut Deferred) -> Result<()> {
    let style = Style::detect();
    let again = if plan.api == crate::cloud::DEFAULT_API {
        format!("openmoat cloud enrol {}", plan.org)
    } else {
        format!("openmoat cloud enrol {} --api {}", plan.org, plan.api)
    };
    writeln!(
        out,
        "\n{} This pairing code has expired. Copy the command again from",
        style.tint(Mark::Broken, "✗")
    )?;
    writeln!(
        out,
        "  the onboarding page, or run {again} to approve in a browser."
    )?;
    writeln!(
        out,
        "  If that page asks you to approve a machine now, deny it: it is not this one."
    )?;
    Ok(())
}

/// The person refused on the onboarding page.
pub(super) fn refused(out: &mut Deferred) -> Result<()> {
    writeln!(
        out,
        "\n{} Refused on the onboarding page. Nothing was connected.",
        Style::detect().tint(Mark::Broken, "✗")
    )?;
    Ok(())
}

/// How the sink stands once the machine is connected.
pub(super) enum Sending {
    /// Accepted: sending now; `others` when `openmoat doctor` still has
    /// changes of other files to review.
    Now { others: bool },
    /// Not accepted: `delivery.yaml` held changes no one accepted before
    /// enrolment, or there is no policy lock.
    Held,
}

/// The machine is connected: what is sent, and how to stop.
pub(super) fn connected(
    plan: &Plan<'_>,
    org_name: &str,
    sending: &Sending,
    out: &mut Deferred,
) -> Result<()> {
    let style = Style::detect();
    let who = plan.name.as_ref().map_or("This machine", |n| n.as_str());
    let line = format!("✓ {who} is connected to {org_name}");
    writeln!(out, "\n{}", style.tint(Mark::Ok, &line))?;
    let held = matches!(sending, Sending::Held);
    if held {
        writeln!(
            out,
            "  Nothing is sent yet: delivery.yaml holds other changes no one accepted."
        )?;
        writeln!(
            out,
            "  openmoat doctor has them to review; `openmoat doctor --accept` then starts sending."
        )?;
    } else {
        writeln!(
            out,
            "  Sending decision metadata now. Never your code, prompts or file contents."
        )?;
    }
    let leave = style.bold("openmoat cloud leave");
    writeln!(out, "  Stop any time with {leave}.")?;
    if matches!(sending, Sending::Now { others: true }) {
        let note = "openmoat doctor has other changes to review; they were not accepted.";
        writeln!(out, "\n{}", style.tint(Mark::Attention, note))?;
    }
    Ok(())
}
