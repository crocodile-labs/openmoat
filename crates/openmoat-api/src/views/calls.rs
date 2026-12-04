//! One audit event as the console's `Decision`: metadata only by default,
//! the call and session as keyed hashes under the run's key; the masked
//! call text only with full text on.

use openmoat_audit::Event;
use openmoat_core::{Action, Kind, Policy, RuleGroup};
use openmoat_hosts::Host;
use openmoat_protocol::keyed::{CommandHash, McpServerHash, SessionHash};

use super::View;
use crate::model::{CallText, Decision, ToolKind, Verdict};

/// The longest call text shown; longer text is cut and says so.
const MAX_TEXT: usize = 2000;

/// What a hash stands for when the protocol refuses to make one (it never
/// does for these inputs): 64 zeros, still the shape the console reads.
const NO_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

impl View<'_> {
    /// The person's name for an agent's host id: its display name.
    pub fn agent_name(host: &str) -> String {
        Host::ALL
            .into_iter()
            .find(|h| h.id() == host)
            .map_or_else(|| host.to_owned(), |h| h.display_name().to_owned())
    }

    /// The keyed hash of a session id.
    pub fn session_hash(&self, session_id: &str) -> String {
        SessionHash::of(&self.api.key, session_id)
            .map_or_else(|_| NO_HASH.to_owned(), |h| h.as_str().to_owned())
    }

    /// The keyed hash of an MCP server's name.
    pub fn server_hash(&self, name: &str) -> String {
        McpServerHash::of(&self.api.key, name)
            .map_or_else(|_| NO_HASH.to_owned(), |h| h.as_str().to_owned())
    }

    /// The keyed hash of a call's action.
    pub fn action_hash(&self, action: &Action) -> String {
        CommandHash::of(&self.api.key, action)
            .map_or_else(|_| NO_HASH.to_owned(), |h| h.as_str().to_owned())
    }

    /// The action of `event`, or what stands for it when the log could not
    /// read one: the tool, as an unknown tool of its host.
    fn action_of(event: &Event) -> Action {
        event.action.clone().unwrap_or_else(|| Action::UnknownTool {
            host: event.host.clone(),
            tool: event.tool.clone(),
            reads: Vec::new(),
            writes: Vec::new(),
            hosts: Vec::new(),
            commands: Vec::new(),
        })
    }

    /// What the console may show of `event`'s call.
    pub fn call_text(&self, event: &Event) -> CallText {
        let action = Self::action_of(event);
        if !self.api.full_text {
            return CallText::Hash {
                hash: self.action_hash(&action),
            };
        }
        let (text, cut) = shown(&summary(&action));
        let masked = openmoat_audit::redact(&text);
        CallText::Text {
            redacted: masked != text,
            text: masked,
            cut,
        }
    }

    /// `event` as a decision.
    pub fn decision(&self, event: &Event) -> Decision {
        let kind = event
            .action
            .as_ref()
            .map_or(Kind::UnknownTool, Action::kind);
        Decision {
            id: event.id.0.to_string(),
            at: event.ts_ms,
            machine: self.machine_name(),
            agent: Self::agent_name(&event.host),
            tool_kind: ToolKind(kind),
            tool: self.api.full_text.then(|| event.tool.clone()),
            call: self.call_text(event),
            verdict: Verdict::of(event.verdict),
            rules: event.rules.clone(),
            session: self.session_hash(&event.session_id),
            // Microseconds to milliseconds, to a tenth.
            #[expect(
                clippy::cast_precision_loss,
                reason = "a check's time is far below 2^52 µs"
            )]
            check_ms: (event.latency_us.max(0) / 100) as f64 / 10.0,
            why: event.rules.first().and_then(|r| self.rule_title(r)),
        }
    }

    /// The title of the policy's rule group `id`, as the policy writes it.
    pub fn rule_title(&self, id: &str) -> Option<String> {
        let policy = self.facts.policy.as_ref()?;
        let group = groups(policy).find(|(_, g)| g.id == id)?.1;
        group
            .title
            .clone()
            .or_else(|| group.reason.clone())
            .or_else(|| group.why.clone())
    }
}

/// Every rule group of `policy`, with the verdict of its list.
pub fn groups(policy: &Policy) -> impl Iterator<Item = (Verdict, &RuleGroup)> {
    policy
        .deny
        .iter()
        .map(|g| (Verdict::Deny, g))
        .chain(policy.review.iter().map(|g| (Verdict::Review, g)))
        .chain(policy.allow.iter().map(|g| (Verdict::Allow, g)))
        .chain(policy.defer.iter().map(|g| (Verdict::Defer, g)))
}

/// `text` cut to [`MAX_TEXT`] characters, and whether it was.
fn shown(text: &str) -> (String, bool) {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => (text[..at].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

/// The call as a line a person reads: a command, a path, a URL, a tool's
/// name; the action's JSON for anything else.
fn summary(action: &Action) -> String {
    // `{"shell": {"command": …}}`: the variant's fields.
    let value = serde_json::to_value(action).unwrap_or_default();
    let value = value
        .as_object()
        .and_then(|m| m.values().next())
        .cloned()
        .unwrap_or(value);
    for key in [
        "command", "path", "url", "host", "name", "query", "var", "tool",
    ] {
        if let Some(text) = value.get(key).and_then(serde_json::Value::as_str) {
            return text.to_owned();
        }
    }
    value.to_string()
}
