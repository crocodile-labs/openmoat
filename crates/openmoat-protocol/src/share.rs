//! What a machine shares beyond metadata only (ADR-153 decision 2): the
//! groups its Cloud sink's `share:` lists, and `share_names`. Each group is
//! off until the machine's accepted `delivery.yaml` turns it on; Cloud
//! cannot turn one on.
//!
//! [`Limit::limit`] takes out of a message everything a group that is off
//! would add, and [`Message::written_for`] writes a message for an older
//! receiver by taking out everything later minors added (1.5's for a 1.4
//! receiver, 1.4's and 1.5's for a 1.3 one, and so on): the sink calls both before
//! anything is sent, so what leaves is never more than `share:` allows nor
//! more than the receiver reads.

use std::collections::BTreeSet;

use crate::ProtocolError;
use crate::approval::{ApprovalAnswers, ApprovalRequest};
use crate::decision::{CallMetadata, DecisionBatch, Events, MetadataEvent};
use crate::inventory::InventorySnapshot;
use crate::names::ShareNames;
use crate::report::Since;
use crate::version::{CURRENT, Refusal, V1_1, V1_2, V1_3, V1_4, V1_5, Version};

/// A group of v1.1 additions one entry of `share:` turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Session start and end.
    Sessions,
    /// Taint steps.
    Taint,
    /// Model and token counts.
    Usage,
    /// Repository and MCP server hashes.
    Identities,
    /// Team bundle apply results and shadow matches.
    Team,
    /// Local grants and the secret broker, as counts.
    LocalState,
    /// The merge check's result, from CI.
    CheckDiff,
    /// v1.2: how long the guard took to decide each call.
    CheckTime,
    /// v1.2: how held calls were answered on the machine, and through which
    /// channel.
    Answers,
}

impl Group {
    /// Every group, in the order `delivery.yaml` documents them.
    pub const ALL: [Self; 9] = [
        Self::Sessions,
        Self::Taint,
        Self::Usage,
        Self::Identities,
        Self::Team,
        Self::LocalState,
        Self::CheckDiff,
        Self::CheckTime,
        Self::Answers,
    ];

    /// The groups `openmoat cloud enrol` offers with its one question
    /// (ADR-169 decision 5): what a workspace's analytics show, each a
    /// number, a closed list or a keyed hash, never text.
    pub const ANALYTICS: [Self; 4] = [Self::Sessions, Self::Usage, Self::CheckTime, Self::Answers];

    /// The group's name in `share:`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sessions => "sessions",
            Self::Taint => "taint",
            Self::Usage => "usage",
            Self::Identities => "identities",
            Self::Team => "team",
            Self::LocalState => "local_state",
            Self::CheckDiff => "check_diff",
            Self::CheckTime => "check_time",
            Self::Answers => "answers",
        }
    }

    /// What turning it on sends, in a line a person reads.
    #[must_use]
    pub fn sends(self) -> &'static str {
        match self {
            Self::Sessions => "when each session started and ended",
            Self::Taint => "which calls made a session stricter, as rule id and kind",
            Self::Usage => "each session's model name and token counts",
            Self::Identities => "keyed hashes of each call's repository and MCP server",
            Self::Team => "whether this machine took the team's newest bundle",
            Self::LocalState => "how many local grants and brokered secrets this machine has",
            Self::CheckDiff => "the merge check's counts, from CI",
            Self::CheckTime => "how long OpenMoat took to decide each call",
            Self::Answers => "how held calls were answered, through which channel and how fast",
        }
    }

    /// The group named `name`.
    pub fn parse(name: &str) -> Result<Self, ProtocolError> {
        Self::ALL
            .into_iter()
            .find(|g| g.name() == name)
            .ok_or(ProtocolError::Invalid {
                what: "share group",
                why: "one of sessions, taint, usage, identities, team, local_state, check_diff, \
                      check_time, answers",
            })
    }
}

/// The groups a machine shares, and whether display names go with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Share {
    groups: BTreeSet<Group>,
    names: Option<ShareNames>,
}

impl Share {
    /// Metadata only: no group, no names. What `share: []` and v1.0 send.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The `share:` list and `share_names` of a sink. Refused: a name that
    /// is no group, a group named twice, and names without `identities`
    /// (a name goes beside its hash).
    pub fn parse<'a>(
        groups: impl IntoIterator<Item = &'a str>,
        share_names: bool,
    ) -> Result<Self, ProtocolError> {
        let mut set = BTreeSet::new();
        for name in groups {
            if !set.insert(Group::parse(name)?) {
                return Err(ProtocolError::Invalid {
                    what: "share",
                    why: "each group once",
                });
            }
        }
        if share_names && !set.contains(&Group::Identities) {
            return Err(ProtocolError::Invalid {
                what: "share_names",
                why: "display names go beside their hashes: add `identities` to `share:`",
            });
        }
        Ok(Self {
            groups: set,
            names: share_names.then_some(ShareNames(())),
        })
    }

    /// Whether `group` is on.
    #[must_use]
    pub fn has(&self, group: Group) -> bool {
        self.groups.contains(&group)
    }

    /// The groups on, in order.
    pub fn groups(&self) -> impl Iterator<Item = Group> + '_ {
        self.groups.iter().copied()
    }

    /// The proof that names are shared, when they are.
    #[must_use]
    pub fn names(&self) -> Option<&ShareNames> {
        self.names.as_ref()
    }

    /// Whether a message of type `T` may be sent to a receiver at
    /// `receiver`: its group is on and the receiver reads its version.
    #[must_use]
    pub fn sends<T: Since>(&self, receiver: Version) -> bool {
        T::GROUP.is_none_or(|g| self.has(g))
            && CURRENT.negotiate(receiver).is_ok_and(|v| v >= T::SINCE)
    }
}

/// A message part some groups add to.
pub trait Limit {
    /// Take out everything a group `share` leaves off would add.
    fn limit(&mut self, share: &Share);

    /// Take out everything v1.2 added (ADR-169), for a receiver at 1.0 or
    /// 1.1. Nothing, for a part v1.2 did not change.
    fn before_1_2(&mut self) {}

    /// Take out everything v1.3 added (ADR-172), for a receiver at 1.2 or
    /// older. Nothing, for a part v1.3 did not change.
    fn before_1_3(&mut self) {}

    /// Take out everything v1.4 added (ADR-179), for a receiver at 1.3 or
    /// older. Nothing, for a part v1.4 did not change.
    fn before_1_4(&mut self) {}

    /// Take out everything v1.5 added (ADR-181), for a receiver at 1.4 or
    /// older. Nothing, for a part v1.5 did not change.
    fn before_1_5(&mut self) {}
}

/// A whole message, with its version.
pub trait Message: Limit + Sized {
    /// Its `v`.
    fn version_mut(&mut self) -> &mut Version;

    /// The message as written for a receiver at `receiver`: at 1.4, without
    /// anything 1.5 added; at 1.3, without anything 1.4 added either; at
    /// 1.2, without anything 1.3 added either; at 1.1, without anything 1.2
    /// added either; at 1.0, without anything 1.1 added either (a receiver
    /// refuses fields it does not know).
    fn written_for(mut self, receiver: Version) -> Result<Self, Refusal> {
        let version = CURRENT.negotiate(receiver)?;
        if version < V1_5 {
            self.before_1_5();
        }
        if version < V1_4 {
            self.before_1_4();
        }
        if version < V1_3 {
            self.before_1_3();
        }
        if version < V1_2 {
            self.before_1_2();
        }
        if version < V1_1 {
            self.limit(&Share::none());
        }
        *self.version_mut() = version;
        Ok(self)
    }
}

impl Limit for CallMetadata {
    fn limit(&mut self, share: &Share) {
        if !share.has(Group::Identities) {
            self.repository = None;
            self.repository_previous = None;
            self.mcp_server = None;
        }
        if share.names().is_none() {
            self.names = None;
        }
    }
}

impl Limit for MetadataEvent {
    fn limit(&mut self, share: &Share) {
        self.call.limit(share);
        if !share.has(Group::Taint) {
            self.taint.clear();
        }
        if !share.has(Group::Team) {
            self.shadow.clear();
        }
        if !share.has(Group::CheckTime) {
            self.check_us = None;
        }
    }

    fn before_1_2(&mut self) {
        self.check_us = None;
    }
}

impl DecisionBatch {
    /// Each event's metadata, whichever form the batch takes.
    fn each_event(&mut self, mut apply: impl FnMut(&mut MetadataEvent)) {
        match &mut self.events {
            Events::MetadataOnly(events) => events.iter_mut().for_each(&mut apply),
            Events::FullText(events) => events.iter_mut().for_each(|e| apply(&mut e.metadata)),
        }
    }
}

impl Limit for DecisionBatch {
    fn limit(&mut self, share: &Share) {
        self.each_event(|event| event.limit(share));
        if !share.has(Group::Sessions) {
            self.sessions.clear();
        }
        if !share.has(Group::Usage) {
            self.usage.clear();
        }
        if !share.has(Group::Answers) {
            self.answers.clear();
        }
    }

    fn before_1_2(&mut self) {
        self.each_event(Limit::before_1_2);
        for usage in &mut self.usage {
            usage.cache_write = None;
        }
        self.answers.clear();
    }
}

impl Message for DecisionBatch {
    fn version_mut(&mut self) -> &mut Version {
        &mut self.v
    }
}

impl Limit for ApprovalRequest {
    fn limit(&mut self, share: &Share) {
        self.call.limit(share);
    }

    fn before_1_5(&mut self) {
        // The request refuses fields it does not define, so a 1.4 receiver
        // would refuse it whole; it learns of a cut or hidden call only
        // from the text, as before (the machine refuses its approval either way).
        self.deny_only = false;
    }
}

impl Message for ApprovalRequest {
    fn version_mut(&mut self) -> &mut Version {
        &mut self.v
    }
}

/// No group adds to it; it is a 1.5 message, which only a machine at 1.5
/// or newer asks for.
impl Limit for ApprovalAnswers {
    fn limit(&mut self, _: &Share) {}
}

impl Message for ApprovalAnswers {
    fn version_mut(&mut self) -> &mut Version {
        &mut self.v
    }
}

impl Limit for InventorySnapshot {
    fn limit(&mut self, share: &Share) {
        if !share.has(Group::Identities) {
            self.mcp.servers_hashed.clear();
            for agent in &mut self.agents {
                for file in &mut agent.configs {
                    file.digest = None;
                }
            }
        }
        if !share.has(Group::Team)
            && let Some(team) = self.policy.team.as_mut()
        {
            team.pending_serial = None;
        }
        if !share.has(Group::LocalState) {
            self.grants = None;
            self.broker = None;
        }
    }

    fn before_1_3(&mut self) {
        // `AgentState` refuses fields it does not define, so a 1.2 receiver
        // would refuse the whole snapshot rather than half-read it.
        for agent in &mut self.agents {
            agent.hook = None;
            agent.hook_trust = None;
            agent.liveness = None;
            agent.hosted_mcp = None;
            agent.mcp_pinned = None;
            agent.foreign_hooks = None;
            agent.configs.clear();
        }
    }

    fn before_1_4(&mut self) {
        // `AuditState` refuses fields it does not define, as `AgentState` does.
        self.audit.verifier_key = None;
    }
}

impl Message for InventorySnapshot {
    fn version_mut(&mut self) -> &mut Version {
        &mut self.v
    }
}
