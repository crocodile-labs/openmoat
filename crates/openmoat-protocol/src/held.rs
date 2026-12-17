//! A held call's answer given on the machine (protocol v1.2, ADR-169
//! decision 5, group `answers`): how a person answered a call held for
//! review, or that nobody did before it expired, through which channel, and
//! how long it waited.
//!
//! Nothing here names the person or the call: the request is a keyed hash,
//! the channel and the outcome are closed lists, the rules are rule ids and
//! the rest are times. The approver's id on the channel (a Telegram user id)
//! is never sent; the channel is all a console learns of who answered.

use serde::{Deserialize, Serialize};

use crate::ids::{AgentId, RuleId};
use crate::keyed::{RequestHash, SessionHash};

/// Where a held call was answered: the channel's registered name mapped to
/// this closed list; a channel the list does not name is `other`, never
/// passed through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AnswerChannel {
    /// At the machine's own terminal.
    Terminal,
    /// Telegram, through `openmoat approvals listen`.
    Telegram,
    /// Slack, through `openmoat approvals listen`.
    Slack,
    /// The Cloud console, relayed to the machine (ADR-152 decision 7).
    Console,
    /// A channel this list does not name.
    Other,
}

impl AnswerChannel {
    /// The channel a registered channel name (`telegram`) stands for.
    #[must_use]
    pub fn named(name: &str) -> Self {
        match name {
            "terminal" => Self::Terminal,
            "telegram" => Self::Telegram,
            "slack" => Self::Slack,
            "console" | "cloud" => Self::Console,
            _ => Self::Other,
        }
    }
}

/// What became of a held call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AnswerOutcome {
    /// A person approved it.
    Approved,
    /// A person denied it.
    Denied,
    /// Nobody answered before the request expired.
    Expired,
}

/// One held call's answer (group `answers`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HeldAnswer {
    /// The keyed hash of the request's id.
    pub request: RequestHash,
    /// The session's keyed hash, as on its calls.
    pub session: SessionHash,
    /// The agent.
    pub agent: AgentId,
    /// Where it was answered; for an expired request, where it was waiting.
    pub channel: AnswerChannel,
    /// Approved, denied or expired.
    pub outcome: AnswerOutcome,
    /// When the call was held, in milliseconds since 1970.
    pub held_ms: i64,
    /// When it was answered or expired, in milliseconds since 1970.
    pub answered_ms: i64,
    /// The rules that held the call.
    pub rules: Vec<RuleId>,
}
