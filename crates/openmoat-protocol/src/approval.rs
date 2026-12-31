//! Approvals of held calls through Cloud (ADR-152 decision 7): Cloud is one
//! more channel of ADR-078's remote approvals, with the same rules.
//!
//! The machine sends an [`ApprovalRequest`] for a call held for review: its
//! id, the call digest, the expiry, the rules that held it and the call's
//! metadata, and the call's masked text only when the machine sends full text.
//! A `deny` is never sent for approval, so a request has no verdict.
//!
//! An [`ApprovalAnswer`] names the request id, the digest and the approver.
//! The machine's own listener accepts it only from an approver its signed
//! settings allow, for a rule its configuration lets be approved remotely,
//! and records it signed under the machine's approval key, which never leaves
//! the machine; the guard then checks that record as ADR-078 says: bound to
//! the exact call digest, unexpired, used once. The machine decides; Cloud
//! only relays.
//!
//! v1.5 (ADR-181) adds the request's `deny_only` and [`ApprovalAnswers`],
//! what the machine reads when it polls Cloud for the answers to its open
//! requests.

use serde::{Deserialize, Serialize};

use crate::decision::CallMetadata;
use crate::ids::{ApproverId, CallDigest, MachineId, RequestId, RuleId};
use crate::version::Version;
use crate::{Mask, ProtocolError};

/// A person's answer to a held call. The same two answers on every channel:
/// the machine's signed record of an answer (`openmoat approvals listen`)
/// uses this type too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Let the call run, once.
    Approve,
    /// Block it until the request expires.
    Deny,
}

impl Verdict {
    /// The answer as a person reads it: `approved` or `denied`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Approve => "approved",
            Self::Deny => "denied",
        }
    }
}

/// What an approver is shown of a held call when the machine sends full
/// text: masked by the machine before it is sent (`ShownText::masked`), and
/// whether part of it is hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ShownText {
    /// The call as the approver reads it.
    text: String,
    /// The text was longer than the machine shows and is cut.
    cut: bool,
    /// Masking changed the text: part of the call is hidden.
    redacted: bool,
}

impl ShownText {
    /// `text` through `mask`; `cut` when the machine cut it. Either one
    /// makes the call deny-only on the machine (ADR-078): what is hidden may
    /// be the part that runs.
    pub fn masked(mask: &dyn Mask, text: &str, cut: bool) -> Self {
        let shown = mask.mask(text);
        Self {
            redacted: shown != text,
            text: shown,
            cut,
        }
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether it is cut.
    #[must_use]
    pub fn cut(&self) -> bool {
        self.cut
    }

    /// Whether masking hid part of it.
    #[must_use]
    pub fn redacted(&self) -> bool {
        self.redacted
    }
}

/// A call held for review, sent for a remote answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApprovalRequest {
    /// The protocol version.
    pub v: Version,
    /// The machine that holds the call.
    pub machine: MachineId,
    /// The request's id: an answer is used under it once.
    pub id: RequestId,
    /// The call's digest: an answer answers this call and no other.
    pub digest: CallDigest,
    /// When the call was held, in milliseconds since 1970.
    pub created_ms: i64,
    /// When the request expires; no answer counts after it.
    pub expires_ms: i64,
    /// The rules that held the call.
    pub rules: Vec<RuleId>,
    /// The call's metadata.
    pub call: CallMetadata,
    /// The call's masked text, when the machine sends full text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<ShownText>,
    /// v1.5 (ADR-181): the machine uses no approval for this call, only a
    /// deny, because the approver cannot read all of it (ADR-078 Decision
    /// 5: its text was cut or masking hid part of it). Set whether or not
    /// the text is sent; a console offers Deny alone. Left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deny_only: bool,
}

/// An approver's answer, relayed by Cloud to the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApprovalAnswer {
    /// The protocol version.
    pub v: Version,
    /// The request answered.
    pub id: RequestId,
    /// The digest of the call answered.
    pub digest: CallDigest,
    /// The answer.
    pub verdict: Verdict,
    /// Who answered.
    pub approver: ApproverId,
    /// When, in milliseconds since 1970.
    pub answered_ms: i64,
}

impl ApprovalAnswer {
    /// Whether this answers exactly `request`: its id and its call digest.
    /// The machine's further checks (approver, rule, expiry, use once) are
    /// its own.
    #[must_use]
    pub fn answers(&self, request: &ApprovalRequest) -> bool {
        self.id == request.id && self.digest == request.digest
    }

    /// The answer, refused unless it [answers](Self::answers) `request`.
    pub fn for_request(self, request: &ApprovalRequest) -> Result<Self, ProtocolError> {
        if self.answers(request) {
            Ok(self)
        } else {
            Err(ProtocolError::Invalid {
                what: "ApprovalAnswer",
                why: "an answer names the request's id and its call digest",
            })
        }
    }
}

/// v1.5 (ADR-181): the answers Cloud holds for the machine's open requests,
/// as the machine polls for them with its token. Each one is an
/// [`ApprovalAnswer`]; where the machine needs two approvers, one call has
/// one answer from each. Cloud may repeat an answer on every poll until the
/// request expires; the machine takes each one once. Nothing here is
/// trusted for more than [`ApprovalAnswer`] is: the machine's listener
/// checks every answer against the request it signed and its own
/// approvers, and records what it accepts under its own key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApprovalAnswers {
    /// The protocol version.
    pub v: Version,
    /// The answers, oldest first; empty when nobody answered yet.
    pub answers: Vec<ApprovalAnswer>,
}
