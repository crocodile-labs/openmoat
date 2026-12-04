// The shapes the console reads. They follow OpenMoat's Cloud protocol (ADR-152,
// `openmoat-protocol`): a decision is metadata (agent, tool kind, verdict, rule ids,
// time, a keyed hash of the session and of the command); the call's text is present
// only when the machine that made it sends full text. Times are milliseconds since the
// epoch. Every string here is shown as text, never as markup.

/** Milliseconds since the Unix epoch. */
export type Millis = number;

/** OpenMoat's four verdicts (docs/POLICY.md). */
export type Verdict = 'allow' | 'defer' | 'review' | 'deny';

/** The kind of tool a call used, as policy files name it. */
export type ToolKind =
  | 'shell'
  | 'fs.read'
  | 'fs.write'
  | 'net'
  | 'fetch'
  | 'web.search'
  | 'tool.unknown'
  | 'env.read'
  | 'env.set'
  | 'mcp';

/** The time range of an overview or analytics query. */
export type Range = '24h' | '7d' | '30d' | '90d';

/**
 * What the console may show of a call.
 * - `text`: the machine sends full text (ADR-152 §5); masked there before it was sent.
 *   `cut` says the text was shortened, `redacted` that masking hid part of it.
 * - `hash`: metadata only; a keyed hash (64 hex digits) that groups equal calls.
 */
export type CallText =
  | { readonly shown: 'text'; readonly text: string; readonly cut?: boolean; readonly redacted?: boolean }
  | { readonly shown: 'hash'; readonly hash: string };

/** One decision a machine made. */
export interface Decision {
  readonly id: string;
  readonly at: Millis;
  readonly machine: string;
  readonly agent: string;
  readonly toolKind: ToolKind;
  /** The tool's name as the agent spells it (`Bash`, `Edit`); sent with full text only. */
  readonly tool?: string;
  readonly call: CallText;
  readonly verdict: Verdict;
  readonly rules: readonly string[];
  /** The keyed hash of the agent's session id. */
  readonly session: string;
  /** How long the machine took to decide, in milliseconds. */
  readonly checkMs: number;
}

/** A named count, for the "Top …" lists. */
export interface Count {
  readonly name: string;
  readonly count: number;
}

/** A rule id with how often it decided, and the verdict it gave. */
export interface RuleCount extends Count {
  readonly verdict: Verdict;
}

/** How an agent is protected on a machine (inventory v1's tier). */
export type Protection = 'hook-and-os-sandbox' | 'openmoat-run' | 'hook-only' | 'none';

/** What the "Get set up" card reads. */
export interface SetupState {
  /** Machines with OpenMoat installed and enrolled. */
  readonly machines: number;
  /** The machine where OpenMoat was first installed by the person who signed up. */
  readonly installedOn: string | null;
  /** The first machine that connected, and when. */
  readonly firstMachine: { readonly name: string; readonly at: Millis } | null;
  readonly firstDecisionAt: Millis | null;
  /** People who joined from an invite; `null` in a personal workspace. */
  readonly joined: number | null;
  readonly slackConnected: boolean;
}

/** One day of the "Decisions over time" chart. */
export interface DayBucket {
  readonly start: Millis;
  /** Allowed and deferred calls together. */
  readonly allow: number;
  readonly review: number;
  readonly deny: number;
}

export interface Overview {
  /** `personal`: one person's machines (a personal workspace, or the local console). */
  readonly workspace: 'team' | 'personal';
  readonly range: Range;
  readonly setup: SetupState;
  readonly decisions: number;
  readonly denied: number;
  readonly held: number;
  readonly waiting: number;
  readonly machines: number;
  readonly machinesReportedToday: number;
  /** The 95th percentile of check time on the machines, in milliseconds; `null` with no decisions. */
  readonly p95Ms: number | null;
  readonly days: readonly DayBucket[];
  readonly attention: {
    readonly deniedToday: number;
    readonly held: number;
    readonly offPolicy: number;
    readonly silent: number;
  };
  readonly top: {
    readonly rules: readonly RuleCount[];
    readonly agents: readonly Count[];
    readonly machines: readonly Count[];
    readonly tools: readonly Count[];
  };
  /** The newest decisions, for the personal overview. */
  readonly latest: readonly Decision[];
  /** The agents on the machines, for the personal overview. */
  readonly agents: readonly { readonly name: string; readonly protection: Protection }[];
}

export type Severity = 'critical' | 'high' | 'medium';
export type FindingStatus = 'open' | 'waiting' | 'reviewed' | 'declined';
export type FindingType = 'secrets' | 'supply-chain' | 'injected-input' | 'mcp' | 'integrity';
export type FindingView = 'needs-review' | 'reviewed' | 'all';

/** A denied or held call, grouped for review. */
export interface Finding {
  readonly id: string;
  readonly severity: Severity;
  /** What happened, in a few words (the rule's title). */
  readonly title: string;
  readonly type: FindingType;
  readonly decision: Decision;
  readonly status: FindingStatus;
  /**
   * The finding's version, which every change to its status raises. The console sends it
   * back as `ifVersion` when it marks the finding; a host without versions leaves it out.
   */
  readonly version?: number;
}

/** One finding to mark as reviewed, and the version the person saw (`Finding.version`). */
export interface FindingMark {
  readonly id: string;
  /** Refuse with a `conflict` if the finding is no longer at this version. */
  readonly ifVersion?: number;
}

export interface FindingsPage {
  readonly items: readonly Finding[];
  readonly counts: { readonly needsReview: number; readonly reviewed: number; readonly all: number };
  readonly lastEventAt: Millis | null;
}

export interface Analytics {
  readonly range: Range;
  readonly byAgent: readonly Count[];
  readonly attention: {
    readonly denied: number;
    readonly held: number;
    readonly decoys: number;
    readonly hookNotLoaded: number;
  };
  readonly top: {
    readonly agents: readonly Count[];
    readonly rules: readonly RuleCount[];
    /** Repositories are known only from machines that send full text. */
    readonly repositories: readonly Count[];
    readonly tools: readonly Count[];
  };
  /** How many machines send full text. */
  readonly fullTextMachines: number;
}

export type MachineStatus = 'reporting' | 'silent' | 'lock-drift' | 'revoked';

export interface Machine {
  readonly id: string;
  readonly name: string;
  /** The person who enrolled it, or "CI". */
  readonly person: string;
  readonly os: string;
  readonly agents: readonly { readonly name: string; readonly unattended: boolean }[];
  readonly protection: Protection;
  /** The team bundle it runs; `null` when it has not joined. */
  readonly team: { readonly name: string; readonly serial: number; readonly behind: number } | null;
  readonly version: string;
  readonly lastReportAt: Millis;
  readonly status: MachineStatus;
  readonly fullText: boolean;
}

export interface MachinesPage {
  readonly items: readonly Machine[];
  readonly counts: {
    readonly total: number;
    readonly reporting: number;
    readonly silent: number;
    readonly offPolicy: number;
    readonly revoked: number;
  };
}

export interface MachineDetail {
  readonly machine: Machine;
  readonly lastEventAt: Millis | null;
  readonly lastInventoryAt: Millis | null;
  /** The machine token: its last characters only, never the token. */
  readonly token: { readonly hint: string; readonly valid: boolean };
}

export type HookState = 'loaded' | 'not-trusted' | 'missing';

export interface AgentRow {
  readonly id: string;
  readonly agent: string;
  readonly machine: string;
  readonly version: string;
  readonly protection: Protection;
  /** The protection score (0–100), shown when it is below the level the agent needs. */
  readonly score: number | null;
  readonly hook: HookState;
  readonly mcp: { readonly pinned: number; readonly notWrapped: number };
  /** The command or step that fixes it, on the machine; `null` when nothing needs a fix. */
  readonly fix: string | null;
}

export type AgentView = 'agents' | 'needs-fix' | 'foreign-hooks' | 'advisories';

export interface AgentsPage {
  readonly items: readonly AgentRow[];
  readonly counts: {
    readonly agents: number;
    readonly needsFix: number;
    readonly foreignHooks: number;
    readonly advisories: number;
  };
  readonly machines: number;
  readonly latestInventoryAt: Millis | null;
}

/** What a session has read, which makes its later calls stricter. */
export type Taint = 'clean' | 'untrusted' | 'private' | 'private-untrusted';
export type SessionView = 'active' | 'stopped' | 'tainted' | 'all';

export interface SessionRow {
  readonly id: string;
  readonly agent: string;
  readonly machine: string;
  readonly person: string;
  readonly startedAt: Millis;
  readonly lastCallAt: Millis;
  readonly live: boolean;
  readonly calls: number;
  readonly denied: number;
  readonly held: number;
  readonly taint: Taint;
}

export interface SessionsPage {
  readonly items: readonly SessionRow[];
  readonly counts: {
    readonly active: number;
    readonly untrusted: number;
    readonly private: number;
    readonly week: number;
    readonly machines: number;
  };
}

/** One step of "Why it got stricter". */
export interface TaintStep {
  /** `null` for the session's state now. */
  readonly at: Millis | null;
  readonly tone: 'info' | 'review' | 'deny' | 'now';
  readonly title: string;
  readonly detail: string;
  readonly rule: string | null;
}

export interface SessionDetail {
  readonly session: SessionRow;
  readonly agentVersion: string;
  readonly protection: Protection;
  readonly policy: string;
  readonly counts: {
    readonly files: number;
    readonly network: number;
    readonly mcp: number;
    readonly approvals: number;
  };
  readonly verdicts: Readonly<Record<Verdict, number>>;
  readonly events: readonly Decision[];
  readonly taint: readonly TaintStep[];
}

export type ToolFilter = 'all' | 'shell' | 'file' | 'fetch' | 'mcp';

export interface DecisionFilter {
  readonly verdicts?: readonly Verdict[];
  readonly tools?: ToolFilter;
}

export interface DecisionsPage {
  readonly items: readonly Decision[];
  readonly next: string | null;
}

export interface LiveSummary {
  readonly today: Readonly<Record<Verdict, number>>;
  readonly perMinute: number;
}

/** What the approver sees of a held call's text (ADR-152 §7). */
export interface ShownText {
  readonly text: string;
  readonly cut: boolean;
  readonly redacted: boolean;
}

/** A held call waiting for a person. */
export interface Approval {
  /** The request id: 32 lowercase hex digits. */
  readonly id: string;
  /** The call digest: 64 lowercase hex digits. An answer names it; the machine checks it. */
  readonly digest: string;
  readonly machine: string;
  readonly agent: string;
  readonly person: string;
  readonly toolKind: ToolKind;
  readonly rules: readonly string[];
  readonly createdAt: Millis;
  readonly expiresAt: Millis;
  /** The call's text; `null` when the machine sends metadata only. */
  readonly text: ShownText | null;
  /** Why it was held, as the machine explains it; `null` under metadata only. */
  readonly reason: string | null;
  readonly approvers: { readonly required: number; readonly given: readonly string[] };
}

export type AnswerChannel = 'console' | 'terminal' | 'telegram' | 'slack';

export interface AnsweredApproval {
  readonly id: string;
  readonly text: string | null;
  readonly toolKind: ToolKind;
  readonly outcome: 'approved' | 'declined';
  readonly by: string;
  readonly channel: AnswerChannel;
  readonly at: Millis;
}

export interface ApprovalsPage {
  readonly waiting: readonly Approval[];
  readonly answered: readonly AnsweredApproval[];
  readonly answeredToday: number;
  readonly expired: number;
  /** Machines that take answers from Telegram. */
  readonly telegramMachines: number;
}

/** An answer to one held call: the exact request id and call digest, and the answer. */
export interface ApprovalAnswer {
  readonly id: string;
  readonly digest: string;
  readonly answer: 'approve' | 'decline';
}

/** What the machine did with an answer. The machine decides; the console only relays. */
export type ApprovalOutcome =
  | { readonly status: 'accepted'; readonly approvers: { readonly required: number; readonly given: number } }
  | { readonly status: 'refused'; readonly reason: 'rule-not-remote'; readonly machine: string; readonly person: string; readonly remoteRules: readonly string[]; readonly heldBy: readonly string[] }
  | { readonly status: 'refused'; readonly reason: 'expired' | 'used' | 'approver-not-allowed' | 'digest-mismatch'; readonly machine: string; readonly person: string };

export interface PolicyRule {
  readonly id: string;
  readonly title: string;
  readonly match: readonly string[];
  readonly why: string;
  /** Times it decided this week; `null` for a rule not yet on any machine. */
  readonly hits: number | null;
  readonly newInDraft: boolean;
}

export interface Policies {
  readonly bundle: {
    readonly name: string;
    readonly serial: number;
    readonly signedBy: string;
    readonly keyHint: string;
    readonly current: number;
    readonly machines: number;
    readonly settings: readonly string[];
  } | null;
  readonly draft: {
    readonly serial: number;
    readonly addedDeny: number;
    readonly addedReview: number;
    readonly stricterOnly: boolean;
  } | null;
  readonly deny: readonly PolicyRule[];
  readonly review: readonly PolicyRule[];
}

export type Gateway = 'sandbox' | 'wrapped' | 'none';

export interface McpServer {
  readonly name: string;
  /** The server's command line from its definition. */
  readonly command: string;
  readonly machines: number;
  readonly gateway: Gateway;
  readonly pins: { readonly tools: number; readonly instructions: boolean } | null;
  readonly status:
    | { readonly kind: 'pinned' }
    | { readonly kind: 'held'; readonly tools: number; readonly rule: string }
    | { readonly kind: 'changed'; readonly rule: string }
    | { readonly kind: 'hook-only' };
}

export interface McpPage {
  readonly items: readonly McpServer[];
  readonly counts: {
    readonly servers: number;
    readonly machines: number;
    readonly gateway: number;
    readonly held: number;
    readonly outside: number;
  };
}

export interface BrokeredSecret {
  readonly id: string;
  readonly env: string;
  readonly placeholder: string;
  readonly host: string;
  /** The requests it may be sent with; empty means all requests to the host. */
  readonly scope: readonly string[];
  readonly machines: number;
}

export interface SecretsPage {
  readonly items: readonly BrokeredSecret[];
  readonly machinesUsing: number;
  readonly machines: number;
  readonly denied: { readonly placeholderEgress: number; readonly tokenEgress: number };
}

export type SearchKind = 'machine' | 'approval' | 'member' | 'rule' | 'session';

/** One match in the command palette. `to` is a console path ("machines/lena-air"). */
export interface SearchHit {
  readonly kind: SearchKind;
  readonly title: string;
  readonly detail: string;
  readonly to: string;
}

/** What the shell shows everywhere: the enrol command and the approvals badge. */
export interface ShellInfo {
  /** The command a person runs to enrol a machine; `null` in local mode. */
  readonly enrolCommand: string | null;
  readonly approvalsWaiting: number;
}

/** The "Connect your first machine" panel. */
export interface Enrolment {
  readonly command: string;
  /** The machine the panel waits for, once its sign-in started. */
  readonly waitingFor: string | null;
  readonly connected: { readonly machine: string; readonly agents: readonly string[] } | null;
  readonly first: readonly Decision[];
}
