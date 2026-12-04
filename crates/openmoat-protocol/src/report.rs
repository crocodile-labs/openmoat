//! The messages protocol v1.1 adds (ADR-153 decisions 7, 9 and 10). A
//! sender holds each until its receiver reads 1.1 ([`Since`]), and sends
//! [`TeamApplyReport`] and [`CheckDiffReport`] only when their group is on.

use serde::{Deserialize, Serialize};

use crate::ids::{MachineId, PackName, RuleId, Sha256Hex};
use crate::repository::RepositoryHash;
use crate::share::Group;
use crate::version::{V1_1, Version};

/// A message that exists from one protocol version on.
pub trait Since {
    /// The first version that has it.
    const SINCE: Version;
    /// The group that must be on for it to be sent; `None` for one always
    /// sent (`machine-leave`).
    const GROUP: Option<Group>;
}

/// Why a team bundle was not applied: a code, never the error's text, which
/// could name a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ApplyFailure {
    /// The bundle could not be downloaded.
    FetchFailed,
    /// It has no signature.
    Unsigned,
    /// Its signature is not the team's key's.
    WrongSigner,
    /// A file's digest is not the one the manifest states.
    DigestMismatch,
    /// Its serial is not higher than the installed one.
    SerialNotNewer,
    /// It is another team's bundle.
    OtherTeam,
    /// It does not parse.
    DoesNotParse,
    /// It is larger than a bundle may be.
    TooLarge,
    /// A person declined it.
    RefusedByPerson,
    /// The policy lock had drifted.
    LockDrift,
}

/// What became of a team bundle on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ApplyOutcome {
    /// `team update --from <url>` downloaded and verified a newer serial.
    Fetched,
    /// A verified newer serial waits for a person's `team update`.
    PendingAcceptance,
    /// A person installed it.
    Accepted,
    /// It was not applied.
    Failed {
        /// Why.
        reason: ApplyFailure,
    },
    /// The installed bundle's files no longer match the lock or the record.
    Drifted,
}

/// A machine's report on a team bundle (group `team`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TeamApplyReport {
    /// The protocol version.
    pub v: Version,
    /// The machine.
    pub machine: MachineId,
    /// When, in milliseconds since 1970.
    pub ts_ms: i64,
    /// The team's name.
    pub team: PackName,
    /// The serial reported about.
    pub serial: u64,
    /// SHA-256 of that bundle's manifest.
    pub manifest_sha256: Sha256Hex,
    /// What became of it.
    pub outcome: ApplyOutcome,
}

impl Since for TeamApplyReport {
    const SINCE: Version = V1_1;
    const GROUP: Option<Group> = Some(Group::Team);
}

/// How often one rule fired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RuleCount {
    /// The rule.
    pub rule: RuleId,
    /// How many findings it gave.
    pub count: u32,
}

/// The merge check's result in CI (group `check_diff`): counts and rule ids,
/// no file name, line or reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CheckDiffReport {
    /// The protocol version.
    pub v: Version,
    /// The repository, under the repository key CI holds.
    pub repository: RepositoryHash,
    /// When, in milliseconds since 1970.
    pub ts_ms: i64,
    /// SHA-256 of the policy the check ran under.
    pub policy_sha256: Sha256Hex,
    /// Findings denied.
    pub deny: u32,
    /// Findings held for review.
    pub review: u32,
    /// Changes that widen a policy (`diff-widens`).
    pub widens: u32,
    /// The rules that fired, and how often.
    pub rules: Vec<RuleCount>,
}

impl Since for CheckDiffReport {
    const SINCE: Version = V1_1;
    const GROUP: Option<Group> = Some(Group::CheckDiff);
}

/// A machine leaves its organisation (`openmoat cloud leave`): Cloud revokes
/// the token it came with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MachineLeave {
    /// The protocol version.
    pub v: Version,
    /// The machine.
    pub machine: MachineId,
    /// When, in milliseconds since 1970.
    pub ts_ms: i64,
}

impl Since for MachineLeave {
    const SINCE: Version = V1_1;
    const GROUP: Option<Group> = None;
}
