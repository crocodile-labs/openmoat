//! Approving one call held for review: the newest (`--last`) or one named by
//! its held call's id (`openmoat allow 5be1c0`, [`held`]). Either way the
//! person is shown the call and asked before anything is granted.

use std::io::Write as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use openmoat_audit::Event;
use openmoat_core::rule_id::{SESSION_TAINT, SESSION_WRITTEN_CODE};
use openmoat_core::{Action, Verdict};

use super::{Approval, Who, approve};
use crate::approvals;
use crate::cli::AllowArgs;
use crate::context::{absolute, path_string};
use crate::exit::Code;
use crate::home::Home;
use crate::integrity;
use crate::remote::held;
use crate::render::{self, Deferred};

/// How many recent events `--last` searches for the newest `review` it can approve.
const LAST_ASK_SEARCH: usize = 200;

/// How the review being approved was chosen: the line that names it
/// (`last review`, `held call 5be1c0, sent over telegram`), and the command
/// that takes it again.
#[derive(Clone, Copy)]
struct Seen<'a> {
    label: &'a str,
    again: &'a str,
}

/// `openmoat allow <call-id>`: exactly the held call `id` names, not the
/// newest review.
pub(super) fn by_id(
    home: &Home,
    checkpoint: &integrity::Checkpoint,
    args: &AllowArgs,
    id: &str,
    out: Deferred,
) -> Result<Code> {
    let remote = crate::remote::Store::of(home);
    let (request, channel) = held::find(&remote, id, crate::time::now_ms())?;
    let event = held::row(&home.open_audit()?, &request)?;
    let code = request.code();
    let seen = Seen {
        label: &format!("held call {code}, sent over {channel}"),
        again: &format!("openmoat allow {code}"),
    };
    approve_review(home, checkpoint, args, &event, seen, out)
}

/// `openmoat allow --last`: the newest review of any agent session.
pub(super) fn last(
    home: &Home,
    checkpoint: &integrity::Checkpoint,
    args: &AllowArgs,
    out: Deferred,
) -> Result<Code> {
    let event = newest_review(&home.open_audit()?)?
        .context("no recent `review` for a shell command or a file in the audit log")?;
    let seen = Seen {
        label: "last review",
        again: "openmoat allow --last",
    };
    approve_review(home, checkpoint, args, &event, seen, out)
}

/// Approve the call `event` held for review, as `--last` and a held call's id
/// do: say which call it is, ask, then grant it for its session (or for good
/// with --always), with the same refusals either way.
fn approve_review(
    home: &Home,
    checkpoint: &integrity::Checkpoint,
    args: &AllowArgs,
    event: &Event,
    seen: Seen<'_>,
    mut out: Deferred,
) -> Result<Code> {
    let action = reviewed(event)?;
    let named = format!(
        "{}: {} on {} (session {}), {} ago, wanted to {}",
        seen.label,
        event.id,
        event.host,
        event.session_id,
        crate::time::duration(crate::time::now_ms().saturating_sub(event.ts_ms)),
        approvals::describe(&action)
    );
    render::line(&mut out, &named)?;
    // A permanent rule is an allow, and code the session wrote needs review
    // whatever allows the command (ADR-039): only a session grant answers it.
    if args.always && event.rules.iter().any(|r| r == SESSION_WRITTEN_CODE) {
        out.finish()?;
        bail!(
            "it runs code this session wrote, which needs review whatever a rule allows; run \
             `{}` without --always to approve it for this session",
            seen.again
        );
    }
    // Say which call it is before approving it, so a person never approves a
    // call they did not see.
    let taint = !args.always && event.rules.iter().any(|r| r == SESSION_TAINT);
    let answer = if taint {
        writeln!(
            out,
            "  it needs review because the session read untrusted content earlier; `s` \
             approves every protected write of this session until it reads \
             untrusted content again"
        )?;
        super::super::edit::answer(&mut out, "Approve it? [y/s/N] ")?
    } else {
        super::super::edit::answer(&mut out, "Approve it? [y/N] ")?
    };
    let covers_taint = match answer.as_str() {
        "y" | "yes" => false,
        "s" if taint => true,
        _ => {
            writeln!(out, "nothing approved")?;
            out.finish()?;
            return Ok(Code::Ok);
        }
    };
    // The person read the lock's state before the question; what changed
    // since is not what they approved over.
    checkpoint.verify(home, &[])?;
    let who = Who::of(event)?;
    let approval = Approval {
        always: args.always,
        covers_taint,
        for_ms: args.for_ms,
    };
    approve(home, checkpoint, who, &action, approval, out)
}

/// The action a review named, as a grant or rule approves it ([`approvals::approvable`]).
pub(in crate::commands) fn reviewed(event: &Event) -> Result<Action> {
    let cwd = match event.cwd.as_deref() {
        Some(cwd) => Some(path_string(&absolute(Path::new(cwd))?)),
        None => None,
    };
    let home = path_string(&crate::home::user_home()?);
    event
        .action
        .as_ref()
        .and_then(|a| approvals::approvable(a, cwd.as_deref(), &home))
        .with_context(|| {
            format!(
                "review {} names no file `openmoat allow` can approve (none, or a relative path \
                 without a working directory); allow it with `openmoat policy edit` instead",
                event.id
            )
        })
}

/// The most recent `review` for a shell command or a file: what `--last` takes.
pub(in crate::commands) fn newest_review(store: &openmoat_audit::Store) -> Result<Option<Event>> {
    Ok(store.recent(LAST_ASK_SEARCH)?.into_iter().find(|e| {
        e.verdict == Verdict::Review
            && matches!(
                e.action,
                Some(
                    Action::Shell { .. }
                        | Action::FsRead { .. }
                        | Action::FsWrite { .. }
                        | Action::Patch { .. }
                        | Action::ReadFiles { .. }
                )
            )
    }))
}
