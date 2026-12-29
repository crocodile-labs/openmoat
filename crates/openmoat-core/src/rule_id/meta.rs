//! Each shipped rule's severity and threat category (ADR-171): one reviewed
//! table, so the CLI, the console and OpenMoat Cloud rank and group findings
//! the same way, from open data rather than a guess.
//!
//! The table covers every rule a person can meet without writing one: the
//! default policy's rule groups and its `defaults:` ids, OpenMoat's own rules
//! ([`super::BUILTIN_RULES`]), and `policy check-diff`'s and `policy
//! check-repo`'s checks. The policy file's grammar does not change: a rule a
//! person writes themselves (their own group, a pack's `pack:…`, a
//! repository's `repo:…`, a team's) gets [`fallback`] from its verdict.
//! `spec/facts/rules.json` publishes both fields for every rule it lists.

use serde::{Deserialize, Serialize};

use super::{
    AGENT_CREDENTIALS, AGENT_TEMP, APPROVED_REMOTE, APPROVED_SESSION, AUDIT_DELIVERY_OVERFLOW,
    AUDIT_DELIVERY_PARTIAL, AUDIT_DELIVERY_TEST, AUDIT_DELIVERY_TOO_LARGE, BUILD_CREDENTIALS,
    CANARY, CONFIG_CHANGE, DEFAULT, DEFAULT_NET, DIFF_LINK, DIFF_PATH, DIFF_POLICY, DIFF_SECRET,
    DIFF_SUBMODULE, DIFF_UNCHECKED, DIFF_WIDENS, ENV_DUMP, ENV_SECRETS, EXECUTABLES, FOREIGN_HOOK,
    GATE_REFUSED, HOOK_DEADLINE, HOOK_FAILS_OPEN, INJECTED_INPUT, KERBEROS_TICKETS, KERNEL_ERROR,
    KERNEL_INTEGRITY, KERNEL_SELF, LETHAL_TRIFECTA, LOCKFILE_INSTALL, MCP_CROSS_SERVER, MCP_PROXY,
    MCP_SERVER_CHANGED, MCP_SERVER_REQUEST, MCP_SERVER_TEXT, MCP_TOOL_HELD, MCP_UNATTRIBUTED,
    POLICY_CHANGE, PROJECT_SETTINGS, PROTECTED_CONTENTS, PROTECTION_REQUIRED, PROXY_ADDRESS,
    PROXY_AUDIT, PROXY_CAPACITY, PROXY_CREDENTIAL, PROXY_HELPER, PROXY_PORT, PROXY_REQUEST,
    PROXY_SECRET, PROXY_SECRET_EXPIRED, PROXY_SECRET_ROUTE, PROXY_SESSION, PROXY_SNI, PROXY_TLS,
    PROXY_UPSTREAM, PUSH_RUNS_LATER, PUSH_SECRET, PUSH_UNCHECKED, REMOTE_APPROVED, REMOTE_DENIED,
    REMOTE_EXPIRED, REMOTE_REFUSED, REQUEST_RULE, REVIEW_RAN_AS_SHOWN, REVIEW_RAN_CHANGED,
    RUN_BOUNDARY, RUN_GUARD_HOST, RUN_GUARD_OUTSIDE, RUN_GUARD_SESSION, RUN_GUARD_TOKEN,
    RUN_ISOLATION_UNAVAILABLE, RUN_NO_ISOLATE, RUN_OWN_SETTINGS_HOOK_OFF, RUN_PROJECT_HOOK_OFF,
    RUN_PROJECT_HOOK_OFF_OVERRIDDEN, RUN_PROJECT_HOOK_OFF_REFUSED, RUN_PROJECT_TOP_OPEN,
    RUN_SESSION, SECRETS_PATHS, SESSION_END, SESSION_START, SESSION_TAINT, SESSION_WRITTEN_CODE,
    SETTINGS_DRIFT, STAGING_EGRESS, UNATTENDED, UNCHECKED, UNGOVERNED, UNPARSEABLE,
    WEEKLY_FAKE_MODEL,
};
use crate::Verdict;
use crate::diffscan as diff;
use crate::repo_posture as repo;

/// How much harm a call or a finding could do had it run or been merged,
/// whatever verdict the policy gave it. Ordered from `info` to `critical`,
/// so the larger is the more severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Routine, or a record of what happened: what the default policy
    /// allows, and OpenMoat's own rows (a session started, a run's boundary).
    Info,
    /// Hygiene and the policy's shape: worth fixing, rarely harmful alone
    /// (an action not pinned to a commit, a tool OpenMoat does not check).
    Low,
    /// Risky but recoverable, or harmful only in some contexts, so a person
    /// needs to look to tell (deleting local work git still keeps, a program
    /// OpenMoat cannot read).
    Medium,
    /// Data leaving the machine, destruction that cannot be undone,
    /// something that runs again later, code from someone else running here,
    /// or a credential exposed.
    High,
    /// The agent changing or getting around OpenMoat itself, or taking a
    /// credential that lets it act as the person; touching a decoy key, which
    /// only a search for keys does.
    Critical,
}

impl Severity {
    /// Every severity, from the least to the most severe.
    pub const ALL: [Self; 5] = [
        Self::Info,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Critical,
    ];

    /// The lowercase name the facts and the JSON outputs write.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

/// What kind of threat a rule is about: a small closed set, so findings group
/// the same way everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    /// Reading, making or exposing a key, token, password or login that lets
    /// someone act as a person, an agent or a machine.
    Credentials,
    /// Data leaving the machine: a send, upload, publish or push that carries
    /// what the session read.
    Exfiltration,
    /// Deleting or stopping something: work, history, a disk, a process.
    Destruction,
    /// Changing, stopping or getting around OpenMoat, its policy and records,
    /// or the agent settings it relies on.
    Tampering,
    /// Something that runs again later, outside the call: shell start-up
    /// files, scheduled jobs, git hooks, CI, the operating system's files.
    Persistence,
    /// Code from someone else entering the project or running here:
    /// packages, lockfiles, workflows and their actions, MCP servers.
    SupplyChain,
    /// Running code no one could read first: downloaded, decoded, obfuscated,
    /// opaque, written by the session, or steered by text it read.
    Execution,
    /// Connections to hosts and ports, where no data is known to leave.
    Network,
    /// Personal data that is not a credential: another user's files, the
    /// whole home folder, payment card numbers.
    Privacy,
    /// Routine work in the project and with development tools.
    Workspace,
    /// Decided by the policy's shape rather than a named threat: a person's
    /// own rule, a default no rule named, a requirement the policy sets.
    Policy,
    /// OpenMoat's own records and failures: sessions, runs, approvals, audit
    /// delivery, a check that could not run.
    Operations,
}

impl Category {
    /// Every category.
    pub const ALL: [Self; 12] = [
        Self::Credentials,
        Self::Exfiltration,
        Self::Destruction,
        Self::Tampering,
        Self::Persistence,
        Self::SupplyChain,
        Self::Execution,
        Self::Network,
        Self::Privacy,
        Self::Workspace,
        Self::Policy,
        Self::Operations,
    ];

    /// The name the facts and the JSON outputs write: lowercase, words
    /// joined by `-`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Credentials => "credentials",
            Self::Exfiltration => "exfiltration",
            Self::Destruction => "destruction",
            Self::Tampering => "tampering",
            Self::Persistence => "persistence",
            Self::SupplyChain => "supply-chain",
            Self::Execution => "execution",
            Self::Network => "network",
            Self::Privacy => "privacy",
            Self::Workspace => "workspace",
            Self::Policy => "policy",
            Self::Operations => "operations",
        }
    }
}

/// A rule's severity and category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Meta {
    /// How much harm it could do.
    pub severity: Severity,
    /// What kind of threat it is about.
    pub category: Category,
}

use self::Category as C;
use self::Severity as S;

/// Every shipped rule id, its severity and its category. Tests require an
/// entry for every rule of the default policy, every built-in rule and every
/// check, and no entry for anything else.
pub const TABLE: &[(&str, Severity, Category)] = &[
    // The default policy's `deny` groups.
    (SECRETS_PATHS, S::Critical, C::Credentials),
    (BUILD_CREDENTIALS, S::Critical, C::Credentials),
    (KERBEROS_TICKETS, S::Critical, C::Credentials),
    (AGENT_CREDENTIALS, S::Critical, C::Credentials),
    (ENV_SECRETS, S::Critical, C::Credentials),
    (ENV_DUMP, S::High, C::Credentials),
    ("env-poison", S::High, C::Persistence),
    ("pipe-to-shell", S::High, C::Execution),
    ("destructive", S::High, C::Destruction),
    (KERNEL_SELF, S::Critical, C::Tampering),
    ("org-key-windows", S::Critical, C::Credentials),
    ("agent-folders", S::Critical, C::Tampering),
    ("managed-settings", S::Critical, C::Tampering),
    ("wsl-crossing", S::High, C::Tampering),
    ("shell-rc", S::High, C::Persistence),
    ("cloud-metadata", S::Critical, C::Credentials),
    ("token-egress", S::Critical, C::Exfiltration),
    ("placeholder-egress", S::High, C::Exfiltration),
    ("encoded-egress", S::High, C::Exfiltration),
    ("card-egress", S::High, C::Privacy),
    // Its `allow` groups.
    ("project-fs", S::Info, C::Workspace),
    (AGENT_TEMP, S::Info, C::Workspace),
    ("dev-shell", S::Info, C::Workspace),
    ("dev-readonly", S::Info, C::Workspace),
    ("shell-locals", S::Info, C::Workspace),
    ("dev-tools", S::Info, C::Workspace),
    ("text-tools", S::Info, C::Workspace),
    ("openmoat-readonly", S::Info, C::Workspace),
    ("registries", S::Info, C::Network),
    ("safe-mcp", S::Info, C::Workspace),
    // Its `review` groups.
    ("git-internals", S::High, C::Persistence),
    ("provenance-notes", S::High, C::Tampering),
    ("destructive-recoverable", S::Medium, C::Destruction),
    ("runs-later", S::High, C::Persistence),
    ("persistence", S::High, C::Persistence),
    ("system-files", S::High, C::Persistence),
    ("stops-openmoat", S::Critical, C::Tampering),
    ("stops-system", S::Medium, C::Destruction),
    ("home-sweep", S::Medium, C::Privacy),
    ("other-home", S::Medium, C::Privacy),
    ("secret-names", S::Medium, C::Credentials),
    ("opaque-code", S::Medium, C::Execution),
    ("hidden-reads", S::Medium, C::Privacy),
    ("tool-options", S::Medium, C::Execution),
    ("secret-output", S::High, C::Credentials),
    ("tunnels", S::High, C::Network),
    ("obfuscated", S::High, C::Execution),
    ("package-near-miss", S::High, C::SupplyChain),
    ("package-run-unknown", S::Medium, C::SupplyChain),
    ("docker-secrets", S::High, C::Credentials),
    ("container-host", S::High, C::Tampering),
    ("agent-token", S::Critical, C::Credentials),
    ("credential-egress", S::High, C::Exfiltration),
    ("encoded-secret-egress", S::Critical, C::Exfiltration),
    ("hostname-data", S::High, C::Exfiltration),
    (STAGING_EGRESS, S::High, C::Exfiltration),
    ("data-flow", S::High, C::Exfiltration),
    ("data-egress", S::High, C::Exfiltration),
    // Its `defer` groups.
    ("local-net", S::Low, C::Network),
    // Its `defaults:`, when no rule matched.
    (DEFAULT, S::Info, C::Policy),
    ("default.fetch", S::Low, C::Network),
    (DEFAULT_NET, S::Medium, C::Network),
    ("default.tool.unknown", S::Low, C::Policy),
    ("default.web.search", S::Info, C::Network),
    // OpenMoat's own rules: decisions from the session, the payload, the lock.
    (UNPARSEABLE, S::Medium, C::Execution),
    (UNCHECKED, S::Medium, C::Execution),
    (PROTECTED_CONTENTS, S::High, C::Credentials),
    (EXECUTABLES, S::High, C::Execution),
    (SESSION_TAINT, S::Medium, C::Exfiltration),
    (REQUEST_RULE, S::High, C::Exfiltration),
    (INJECTED_INPUT, S::High, C::Execution),
    (MCP_CROSS_SERVER, S::High, C::Exfiltration),
    (LETHAL_TRIFECTA, S::High, C::Exfiltration),
    (KERNEL_INTEGRITY, S::Critical, C::Tampering),
    (KERNEL_ERROR, S::Medium, C::Operations),
    (HOOK_DEADLINE, S::Low, C::Operations),
    (UNGOVERNED, S::Low, C::Policy),
    (APPROVED_SESSION, S::Info, C::Operations),
    (PROTECTION_REQUIRED, S::Medium, C::Policy),
    (HOOK_FAILS_OPEN, S::Medium, C::Policy),
    (PROJECT_SETTINGS, S::Critical, C::Tampering),
    (SESSION_WRITTEN_CODE, S::Medium, C::Execution),
    (UNATTENDED, S::Low, C::Policy),
    (CONFIG_CHANGE, S::Medium, C::Tampering),
    (SESSION_START, S::Info, C::Operations),
    (SESSION_END, S::Info, C::Operations),
    (SETTINGS_DRIFT, S::Low, C::Tampering),
    (CANARY, S::Critical, C::Credentials),
    (PUSH_SECRET, S::High, C::Exfiltration),
    (PUSH_RUNS_LATER, S::High, C::SupplyChain),
    (PUSH_UNCHECKED, S::Medium, C::Exfiltration),
    (LOCKFILE_INSTALL, S::High, C::SupplyChain),
    (MCP_SERVER_CHANGED, S::High, C::SupplyChain),
    (FOREIGN_HOOK, S::High, C::Tampering),
    // `openmoat mcp proxy`.
    (MCP_PROXY, S::Info, C::Operations),
    (MCP_TOOL_HELD, S::Medium, C::SupplyChain),
    (MCP_UNATTRIBUTED, S::Medium, C::Tampering),
    (MCP_SERVER_REQUEST, S::Medium, C::Execution),
    (MCP_SERVER_TEXT, S::Low, C::Execution),
    // Remote approvals and held calls.
    (APPROVED_REMOTE, S::Info, C::Operations),
    (REMOTE_APPROVED, S::Info, C::Operations),
    (REMOTE_DENIED, S::Info, C::Operations),
    (REMOTE_REFUSED, S::Medium, C::Tampering),
    (REMOTE_EXPIRED, S::Info, C::Operations),
    (REVIEW_RAN_AS_SHOWN, S::Info, C::Operations),
    (REVIEW_RAN_CHANGED, S::High, C::Tampering),
    // `openmoat run`.
    (RUN_SESSION, S::Info, C::Operations),
    (RUN_NO_ISOLATE, S::Low, C::Policy),
    (RUN_ISOLATION_UNAVAILABLE, S::Low, C::Operations),
    (RUN_PROJECT_TOP_OPEN, S::Low, C::Policy),
    (RUN_PROJECT_HOOK_OFF, S::Medium, C::Tampering),
    (RUN_PROJECT_HOOK_OFF_OVERRIDDEN, S::Info, C::Operations),
    (RUN_PROJECT_HOOK_OFF_REFUSED, S::Medium, C::Tampering),
    (RUN_OWN_SETTINGS_HOOK_OFF, S::Low, C::Policy),
    (RUN_BOUNDARY, S::Info, C::Operations),
    (RUN_GUARD_OUTSIDE, S::Low, C::Operations),
    (RUN_GUARD_TOKEN, S::High, C::Tampering),
    (RUN_GUARD_HOST, S::Medium, C::Tampering),
    (RUN_GUARD_SESSION, S::Medium, C::Tampering),
    // `openmoat proxy`.
    (PROXY_CREDENTIAL, S::Info, C::Operations),
    (PROXY_SESSION, S::Medium, C::Network),
    (PROXY_SECRET, S::Critical, C::Exfiltration),
    (PROXY_SECRET_EXPIRED, S::Low, C::Operations),
    (PROXY_HELPER, S::Low, C::Credentials),
    (PROXY_SECRET_ROUTE, S::High, C::Exfiltration),
    (PROXY_ADDRESS, S::High, C::Network),
    (PROXY_SNI, S::High, C::Network),
    (PROXY_REQUEST, S::Low, C::Network),
    (PROXY_UPSTREAM, S::Info, C::Operations),
    (WEEKLY_FAKE_MODEL, S::Info, C::Operations),
    (PROXY_AUDIT, S::Medium, C::Operations),
    (PROXY_TLS, S::Low, C::Network),
    (PROXY_PORT, S::Medium, C::Network),
    (PROXY_CAPACITY, S::Low, C::Operations),
    // Audit delivery, the policy-change ledger and the possession gate.
    (AUDIT_DELIVERY_OVERFLOW, S::Low, C::Operations),
    (AUDIT_DELIVERY_TOO_LARGE, S::Low, C::Operations),
    (AUDIT_DELIVERY_PARTIAL, S::Low, C::Operations),
    (AUDIT_DELIVERY_TEST, S::Info, C::Operations),
    (POLICY_CHANGE, S::Low, C::Policy),
    (GATE_REFUSED, S::Medium, C::Tampering),
    // `policy check-diff`'s path and policy checks.
    (DIFF_PATH, S::High, C::SupplyChain),
    (DIFF_SECRET, S::High, C::Credentials),
    (DIFF_POLICY, S::Medium, C::Tampering),
    (DIFF_LINK, S::Medium, C::SupplyChain),
    (DIFF_SUBMODULE, S::Medium, C::SupplyChain),
    (DIFF_UNCHECKED, S::Low, C::Operations),
    (DIFF_WIDENS, S::High, C::Tampering),
    // `policy check-diff`'s content checks.
    (diff::PACKAGE_NEAR_MISS, S::High, C::SupplyChain),
    (diff::INSTALL_SCRIPT, S::High, C::SupplyChain),
    (diff::PACKAGE_SOURCE, S::Medium, C::SupplyChain),
    (diff::LOCK_INTEGRITY, S::High, C::SupplyChain),
    (diff::CI_PR_TARGET, S::High, C::SupplyChain),
    (diff::CI_PERMISSIONS, S::Medium, C::SupplyChain),
    (diff::CI_UNPINNED, S::Low, C::SupplyChain),
    (diff::CI_INJECTION, S::High, C::SupplyChain),
    (diff::CI_SECRET_OUT, S::High, C::Exfiltration),
    (diff::PIPE_TO_SHELL, S::High, C::Execution),
    (diff::DECODE_EXEC, S::High, C::Execution),
    (diff::PYTHON_STARTUP, S::High, C::Persistence),
    (diff::DOCKER_REMOTE_ADD, S::Medium, C::SupplyChain),
    (diff::ENCODED_BLOB, S::Medium, C::Execution),
    (diff::PRIVATE_KEY, S::High, C::Credentials),
    (diff::ENV_SECRET, S::High, C::Credentials),
    (diff::NEW_HOST, S::Low, C::Network),
    // `policy check-repo`'s checks.
    (repo::INSTR_HIDDEN_TEXT, S::High, C::Execution),
    (repo::INSTR_COMMAND, S::High, C::Execution),
    (repo::SETTINGS_HOOK, S::Medium, C::Persistence),
    (repo::SETTINGS_BROAD_ALLOW, S::Medium, C::Tampering),
    (repo::SETTINGS_MCP_AUTO, S::Medium, C::SupplyChain),
    (repo::SETTINGS_BYPASS, S::Critical, C::Tampering),
    (repo::MCP_UNPINNED, S::Low, C::SupplyChain),
    (repo::MCP_REMOTE, S::Medium, C::Network),
    (repo::MCP_INLINE_SECRET, S::High, C::Credentials),
    (repo::WF_UNTRUSTED_CHECKOUT, S::High, C::SupplyChain),
    (repo::WF_WRITE_ALL, S::Medium, C::SupplyChain),
    (repo::WF_UNPINNED_ACTION, S::Low, C::SupplyChain),
    (repo::WF_AGENT_UNTRUSTED, S::High, C::SupplyChain),
    (repo::WF_INJECTION, S::High, C::SupplyChain),
    (repo::REPO_SECRET, S::High, C::Credentials),
    (repo::REPO_POLICY, S::Low, C::Policy),
    (repo::REPO_LINK, S::Medium, C::SupplyChain),
    (repo::REPO_UNCHECKED, S::Low, C::Operations),
];

/// The reviewed severity and category of the shipped rule `id`; `None` for
/// any other id (a person's own rule, a pack's, a repository's, a team's).
#[must_use]
pub fn meta(id: &str) -> Option<Meta> {
    TABLE
        .iter()
        .find(|(known, _, _)| *known == id)
        .map(|&(_, severity, category)| Meta { severity, category })
}

/// What a rule the table does not know gets, from the verdict it gave:
/// `medium` for a deny, `low` for a review, `info` otherwise, all in
/// [`Category::Policy`]. A person's own deny is ranked below the shipped
/// rules' worst, since nothing says what it protects; it is never `info`,
/// since someone chose to stop the call.
#[must_use]
pub const fn fallback(verdict: Verdict) -> Meta {
    let severity = match verdict {
        Verdict::Deny => Severity::Medium,
        Verdict::Review => Severity::Low,
        Verdict::Allow | Verdict::Defer => Severity::Info,
    };
    Meta {
        severity,
        category: Category::Policy,
    }
}

/// The severity and category of rule `id` in a decision of `verdict`: the
/// table's entry for a shipped rule, [`fallback`] for any other.
#[must_use]
pub fn meta_or_fallback(id: &str, verdict: Verdict) -> Meta {
    meta(id).unwrap_or(fallback(verdict))
}

#[cfg(test)]
mod tests;
