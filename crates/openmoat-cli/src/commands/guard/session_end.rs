//! Claude Code's `SessionEnd` hook: the end of the session's `openmoat proxy`
//! credential (ADR-150).
//!
//! The session-start hook gives a session's sandboxed commands a credential
//! that lasts a day (`proxy_session.rs`), and every process the session
//! starts inherits it, a background one too. So when the session ends the
//! guard records a row with [`SESSION_END`], and the proxy refuses every
//! credential issued to the session before that row (`taint/issued.rs`): a
//! process the session left running can no longer use the proxy as that
//! session. A later start of the session (`claude --resume`) records a new
//! issue, whose credential the proxy accepts again.
//!
//! The row is recorded whatever the policy says: it only ever narrows what
//! the proxy accepts, and a proxy may serve the session even if the policy
//! changed since it started. Nothing is decided and nothing is shown: Claude
//! Code cannot block a session from ending.

use openmoat_audit::SessionMark;
use openmoat_core::rule_id::SESSION_END;
use openmoat_core::{Decision, Verdict};
use openmoat_hosts::{HookEvent, HookRequest};
use openmoat_protocol::session::{SessionCause, SessionEdge};

use crate::home::Home;

/// The edge a session end records (ADR-167): Claude Code's `reason` mapped
/// to the protocol's closed list (`prompt_input_exit` is the person leaving
/// the prompt), anything else to `other`, never passed through.
pub(super) fn mark(home: &Home, request: &HookRequest, within_run: bool) -> SessionMark {
    let cause = match &request.event {
        HookEvent::SessionEnd { reason } => match reason.as_str() {
            "clear" => SessionCause::Clear,
            "logout" => SessionCause::Logout,
            "prompt_input_exit" => SessionCause::Exit,
            _ => SessionCause::Other,
        },
        _ => SessionCause::Other,
    };
    SessionMark {
        edge: SessionEdge::End,
        cause,
        under_run: within_run,
        strict: super::session_start::strict_in_force(home),
    }
}

/// The row a session end records.
pub(super) fn decision(request: &HookRequest, within_run: bool) -> Decision {
    let reason = match &request.event {
        HookEvent::SessionEnd { reason } if !reason.is_empty() => reason.as_str(),
        _ => "no reason given",
    };
    let why = if within_run {
        format!(
            "the session ended ({reason}) inside `openmoat run`, whose own proxy credential ends \
             with the run"
        )
    } else {
        format!(
            "the session ended ({reason}): `openmoat proxy` accepts no credential issued to it \
             before now"
        )
    };
    Decision::single(Verdict::Allow, SESSION_END, why)
}

#[cfg(test)]
mod tests {
    use openmoat_hosts::{Host, ProxySessions};

    use super::*;

    /// A session end of the host whose sessions take an `openmoat proxy`
    /// credential, as its hook sends it.
    fn request(reason: &str) -> HookRequest {
        let host = Host::ALL
            .iter()
            .find(|h| {
                h.spec()
                    .sandbox
                    .as_ref()
                    .is_some_and(|s| matches!(s.proxy_sessions, ProxySessions::EnvFile(_)))
            })
            .expect("a host whose sessions take a proxy credential");
        let payload = format!(
            r#"{{"hook_event_name": "SessionEnd", "session_id": "s-1", "cwd": "/p", "reason": "{reason}"}}"#
        );
        host.parse_request(&payload).unwrap()
    }

    #[test]
    fn a_session_end_is_an_allow_row_that_names_its_reason() {
        let decision = decision(&request("logout"), false);
        assert_eq!(decision.verdict, Verdict::Allow);
        assert_eq!(decision.rules, vec![SESSION_END.to_owned()]);
        assert!(decision.reasons[0].contains("(logout)"), "{decision:?}");
        assert!(decision.reasons[0].contains("before now"), "{decision:?}");
        let inside = super::decision(&request(""), true);
        assert!(inside.reasons[0].contains("no reason given"), "{inside:?}");
        assert!(inside.reasons[0].contains("openmoat run"), "{inside:?}");
    }

    #[test]
    fn an_end_records_its_reason_as_the_closed_list_says_it() {
        let dir = tempfile::tempdir().unwrap();
        let home = Home::at(dir.path().join("state"));
        for (reason, cause) in [
            ("logout", SessionCause::Logout),
            ("prompt_input_exit", SessionCause::Exit),
            ("clear", SessionCause::Clear),
            ("/Users/someone/secret", SessionCause::Other),
        ] {
            let mark = mark(&home, &request(reason), true);
            assert_eq!(
                (mark.edge, mark.cause, mark.under_run, mark.strict),
                (SessionEdge::End, cause, true, false),
                "{reason}"
            );
        }
    }
}
