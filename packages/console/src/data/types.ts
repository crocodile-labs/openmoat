// The shapes the console reads. They follow OpenMoat's Cloud protocol (ADR-152, ADR-153,
// `openmoat-protocol`): a decision is metadata (agent, tool kind, verdict, rule ids,
// time, a keyed hash of the session and of the command); the call's text is present
// only when the machine that made it sends full text. What protocol v1.1 adds (taint
// steps, sessions, usage, repository and MCP server hashes, shadow matches) is present
// only when the machine turned that group on, so every such field can be absent.
// Times are milliseconds since the epoch. Every string here is shown as text, never as
// markup.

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

/** The time range of an analytics or sessions query. */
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

/** A team bundle's shadow rule that matched a call, and the verdict it would have given (ADR-155 §6). */
export interface ShadowMatch {
  readonly rule: string;
  readonly would: Verdict;
}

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
  /**
   * Why, in a few words: the title of the deciding rule, from the policy the host holds
   * (the team bundle, the machine's own policy). Never text from the call itself.
   */
  readonly why?: string;
  /** Shadow rules that matched and what they would have decided (group `team`). */
  readonly shadow?: readonly ShadowMatch[];
}

/** A named count, for the "Top …" lists. */
export interface Count {
  readonly name: string;
  readonly count: number;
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

/** One day of a "Calls checked" chart. */
export interface DayBucket {
  readonly start: Millis;
  /** Allowed and deferred calls together. */
  readonly allow: number;
  readonly review: number;
  readonly deny: number;
}

// ---- Inbox (Home-Inbox, Home-Personal) ----

/** How soon an inbox item needs a person: P1 now, P2 today, P3 when there is time. */
export type InboxPriority = 'p1' | 'p2' | 'p3';

/** An MCP server as an inbox item or a table names it: its keyed hash, and its name when a machine shares names. */
export interface McpServerRef {
  /** The server's keyed hash (`McpServerHash`, 64 hex digits). */
  readonly id: string;
  /** The configured name, only from a machine with `share_names: true` (ADR-153 §6). */
  readonly name: string | null;
}

/** A held call as the inbox lists it: enough to answer it, or to open it on Approvals. */
export interface InboxCall {
  /** The request id and call digest an answer must name (`Approval.id`, `.digest`). */
  readonly id: string;
  readonly digest: string;
  readonly rule: string;
  readonly machine: string;
  readonly agent: string;
  readonly person: string;
  /** The call's keyed hash. */
  readonly call: string;
  readonly expiresAt: Millis;
}

interface InboxBase {
  /** Stable across reloads, so a row keeps its place. */
  readonly id: string;
  readonly priority: InboxPriority;
  /** Whether it is the viewer's to handle (their machine, or they may approve it). */
  readonly mine: boolean;
}

/**
 * One thing that needs a person, typed by what it is; each kind has one place where it
 * is handled (its action target): Approvals, MCP servers, Fleet health, Agents, or a
 * Cloud page (policy rollout, cases) that only shows with its capability.
 */
export type InboxItem =
  | (InboxBase & { readonly kind: 'approvals'; readonly calls: readonly InboxCall[] })
  | (InboxBase & { readonly kind: 'mcp-new'; readonly server: McpServerRef; readonly person: string; readonly machine: string; readonly agent: string; readonly tools: number })
  | (InboxBase & { readonly kind: 'mcp-changed'; readonly server: McpServerRef; readonly tool: string; readonly pinned: string; readonly seen: string })
  | (InboxBase & { readonly kind: 'rollout-drift'; readonly bundle: string; readonly serial: number; readonly machines: readonly string[] })
  | (InboxBase & { readonly kind: 'silent'; readonly machines: readonly { readonly name: string; readonly person: string }[]; readonly since: Millis })
  | (InboxBase & { readonly kind: 'outdated'; readonly machines: readonly string[]; readonly from: string; readonly to: string })
  | (InboxBase & { readonly kind: 'unprotected'; readonly agents: readonly { readonly agent: string; readonly machine: string }[] })
  | (InboxBase & { readonly kind: 'drift'; readonly machines: readonly string[] })
  | (InboxBase & { readonly kind: 'case'; readonly caseId: string; readonly rule: string; readonly machine: string; readonly assignee: string; readonly openedAt: Millis });

export type InboxKind = InboxItem['kind'];

export interface Inbox {
  /** `personal`: one person's machines (a personal workspace, or the local console). */
  readonly workspace: 'team' | 'personal';
  readonly setup: SetupState;
  /** Highest priority first. */
  readonly items: readonly InboxItem[];
  /** "This week OpenMoat…", from Monday to now. */
  readonly week: {
    readonly from: Millis;
    readonly stopped: number;
    readonly answered: number;
    /** The median time from hold to answer; `null` with no answer this week. */
    readonly medianAnswerMs: number | null;
    readonly inPolicy: number;
    readonly machines: number;
  };
  /** The team bundle machines run, for "all on acme v13"; `null` without one. */
  readonly bundle: { readonly name: string; readonly serial: number } | null;
  /** The personal inbox's "Your agents": each agent on the machine and its protection. */
  readonly agents: readonly { readonly name: string; readonly machine: string; readonly protection: Protection }[];
}

// ---- Findings ----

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

// ---- Analytics: activity (Analytics-Activity) and usage (Analytics-Usage) ----

/** What "Top rules triggered" can be broken down by. */
export type RuleBreakdown = 'agent' | 'person' | 'model' | 'repository';

export interface RuleActivity {
  readonly rule: string;
  readonly verdict: Verdict;
  readonly hits: number;
  /** Hits per agent, person, model and repository, each keyed by `Analytics.columns`' names. */
  readonly by: Readonly<Record<RuleBreakdown, Readonly<Record<string, number>>>>;
}

export type SeverityLevel = 'high' | 'medium' | 'low' | 'info';

export interface Analytics {
  readonly range: Range;
  readonly checked: number;
  /** The change against the range before, as a fraction (0.08 is +8%); `null` without one. */
  readonly checkedChange: number | null;
  readonly denied: number;
  /** How many rules denied. */
  readonly deniedRules: number;
  readonly held: number;
  readonly medianAnswerMs: number | null;
  readonly medianAnswerChangeMs: number | null;
  /** Calls held for review per hour an agent was active: how often OpenMoat asks a person. */
  readonly reviewsPerActiveHour: number | null;
  readonly inPolicy: number;
  readonly machines: number;
  readonly days: readonly DayBucket[];
  /**
   * The columns of each breakdown, most hits first. Models come only from machines that
   * report usage (group `usage`); repositories are keyed hashes, or names where a
   * machine shares names (group `identities`).
   */
  readonly columns: Readonly<Record<RuleBreakdown, readonly string[]>>;
  readonly rules: readonly RuleActivity[];
  readonly severity: readonly { readonly level: SeverityLevel; readonly count: number; readonly rules: readonly string[] }[];
}

/**
 * Token counts, each `null` when nothing in the set reported it: "not reported", never
 * zero (ADR-153 §5).
 */
export interface TokenCounts {
  readonly input: number | null;
  readonly output: number | null;
  readonly cached: number | null;
  readonly reasoning: number | null;
}

export type UsageBreakdown = 'model' | 'person' | 'agent' | 'ci';

export interface UsageRow extends TokenCounts {
  readonly name: string;
  readonly sessions: number;
}

export interface UsageReport {
  readonly range: Range;
  /**
   * Every agent on the machines and what it reports with the `usage` group on: the model
   * (Codex, Cursor and Claude Code name one) and token counts (only Claude Code's
   * transcript carries them, ADR-153 §5).
   */
  readonly agents: readonly { readonly agent: string; readonly model: boolean; readonly tokens: boolean; readonly machines: number }[];
  readonly totals: TokenCounts;
  readonly days: readonly { readonly start: Millis; readonly input: number; readonly output: number; readonly cached: number }[];
  readonly by: Readonly<Record<UsageBreakdown, readonly UsageRow[]>>;
  /** CI runners and their agent runs, for "none reported" under CI. */
  readonly ci: { readonly runners: number; readonly runs: number };
}

// ---- Machines ----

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

// ---- Fleet health (Fleet-Health) ----

/**
 * A problem a machine has that one command on it fixes: an agent with no OpenMoat hook,
 * a hook the agent does not trust yet, files drifted from the lock, an old OpenMoat, or
 * no report for over 48 hours.
 */
export type FleetIssueKind = 'unprotected' | 'not-trusted' | 'drift' | 'outdated' | 'silent';

export interface FleetIssue {
  readonly kind: FleetIssueKind;
  /** The machines it affects, as "machine" or "machine · agent". */
  readonly targets: readonly { readonly machine: string; readonly agent: string | null }[];
  /** For `outdated`: the version machines should be on. */
  readonly latest?: string;
  /** For `silent`: the last report of the longest-silent machine. */
  readonly since?: Millis;
}

export interface FleetGroup {
  readonly name: string;
  readonly machines: number;
  /** The share of the group's machines protected, current, reporting and failing closed, 0–100. */
  readonly score: number;
  readonly issues: Readonly<Partial<Record<FleetIssueKind, number>>>;
}

export interface FleetHealth {
  readonly machines: number;
  /** Groups are Cloud's (a team's groups); `[]` in local mode. */
  readonly groups: readonly FleetGroup[];
  readonly issues: readonly FleetIssue[];
}

// ---- Agent inventory (Agent-Inventory) ----

/** OpenMoat's hook in an agent's configuration: pinned by the lock, drifted from it, not trusted yet, or missing. */
export type HookState = 'pinned' | 'drift' | 'not-trusted' | 'missing';

export interface InventoryRow {
  readonly id: string;
  readonly machine: string;
  readonly agent: string;
  readonly version: string | null;
  /** The agent's configuration file by its name (`settings.json`), never its path, and its scope. */
  readonly config: { readonly file: string; readonly scope: 'user' | 'project' | 'system' } | null;
  readonly protection: Protection;
  /** The protection score (0–100: hook, sandbox, pin, version); `null` when the machine does not send one. */
  readonly score: number | null;
  readonly hook: HookState;
  /** Other tools' hooks in the same configuration, which OpenMoat records (`hooks.foreign`). */
  readonly otherHooks: number;
  readonly mcp: { readonly servers: number; readonly pinned: number };
  /** The lock's manifest digest for this agent's files, 64 hex digits; `null` when not pinned. */
  readonly manifest: string | null;
}

export interface InventoryPage {
  readonly items: readonly InventoryRow[];
  readonly counts: {
    readonly installs: number;
    readonly machines: number;
    readonly sandboxed: number;
    readonly unprotected: number;
    readonly drift: number;
    readonly mcpServers: number;
    readonly hooks: number;
  };
  readonly latestInventoryAt: Millis | null;
}

// ---- Sessions (Sessions-List, Session-Detail) ----

/** What a session has read, which makes its later calls stricter. */
export type Taint = 'clean' | 'untrusted' | 'private' | 'private-untrusted';

export interface SessionRow {
  /** The session's keyed hash. */
  readonly id: string;
  readonly agent: string;
  /** The model, only from a machine that reports usage (group `usage`); `null` otherwise. */
  readonly model: string | null;
  readonly machine: string;
  readonly person: string;
  readonly startedAt: Millis;
  readonly lastCallAt: Millis;
  readonly live: boolean;
  readonly calls: number;
  readonly verdicts: Readonly<Record<Verdict, number>>;
  readonly taint: Taint;
}

export interface SessionsPage {
  readonly items: readonly SessionRow[];
}

/** How a call tainted its session (ADR-153 §3): a closed list, never a path or a URL. */
export type TaintKind = 'secret_read' | 'untrusted_content' | 'injected_input';

/**
 * One link of a session's taint chain: a call that made the session stricter (a taint
 * step: its kind and the rule that named the source), or a later call that was held or
 * denied because of it. Rule ids and kinds only: no path, URL, host or text, even from
 * a machine that sends full text.
 */
export type TaintLink =
  | { readonly link: 'source'; readonly at: Millis; readonly taint: TaintKind; readonly rule: string; readonly toolKind: ToolKind }
  | {
      readonly link: 'stricter';
      readonly at: Millis;
      readonly verdict: 'review' | 'deny';
      readonly rule: string;
      readonly toolKind: ToolKind;
      /** How a held call was answered, and how long it waited. */
      readonly answer: { readonly outcome: 'approved' | 'declined' | 'expired'; readonly by: string | null; readonly afterMs: number } | null;
    };

export interface SessionDetail {
  readonly session: SessionRow;
  readonly agentVersion: string;
  readonly protection: Protection;
  readonly os: string;
  /** Whether the machine sends full text; otherwise every call is a keyed hash. */
  readonly fullText: boolean;
  /** The repository's keyed hash (group `identities`), and its name where the machine shares names. */
  readonly repository: { readonly hash: string; readonly name: string | null } | null;
  /** Verdicts over the session's time, in equal buckets. */
  readonly timeline: readonly { readonly start: Millis; readonly allow: number; readonly review: number; readonly deny: number }[];
  /** The calls listed (every stopped one, and the allowed ones the host keeps), newest first. */
  readonly events: readonly Decision[];
  /** `null` when the machine does not send taint steps (group `taint` off). */
  readonly taint: readonly TaintLink[] | null;
  /** Files the agent wrote: a count and the writes' keyed hashes; names only as call text from a full-text machine. */
  readonly files: { readonly written: number; readonly hashes: readonly string[] };
  /** `null`: the agent does not report usage, or the machine does not send it (group `usage` off). */
  readonly usage: TokenCounts | null;
}

// ---- Live activity ----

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

// ---- Approvals (Approvals-Fast) ----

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
  /** The context the console knows of; each `null` when the host does not. */
  readonly context?: {
    /** The call's keyed hash. */
    readonly call: string | null;
    /** The session's keyed hash, and how many calls it made so far. */
    readonly session: string | null;
    readonly sessionCalls: number | null;
    readonly os: string | null;
    readonly openmoatVersion: string | null;
    /** The person's group (Cloud). */
    readonly group: string | null;
    /** The team bundle the rule comes from. */
    readonly bundle: { readonly name: string; readonly serial: number } | null;
    /** How the same call (by its keyed hash) was answered in the last 30 days. */
    readonly history: { readonly approved: number; readonly declined: number } | null;
  };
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

// ---- Policies (and Rule-New) ----

export interface PolicyRule {
  readonly id: string;
  readonly title: string;
  readonly match: readonly string[];
  readonly why: string;
  /** Times it decided this week; `null` for a rule not yet on any machine. */
  readonly hits: number | null;
  readonly newInDraft: boolean;
  /** Shipped as a shadow rule: it records what it would decide and decides nothing (ADR-155 §6). */
  readonly shadow?: boolean;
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
    /** Raised by every change to the draft; a new rule is sent against it (`ifVersion`). */
    readonly version: number;
    readonly addedDeny: number;
    readonly addedReview: number;
    readonly stricterOnly: boolean;
  } | null;
  readonly deny: readonly PolicyRule[];
  readonly review: readonly PolicyRule[];
  /** Rules that narrow an allow the machines have; absent when there are none. */
  readonly narrow?: readonly PolicyRule[];
}

/** What a new rule does to a matching call. There is no allow: a draft only gets stricter. */
export type RuleEffect = 'narrow' | 'review' | 'deny';

/** What a new rule matches calls by. */
export type RuleMatchKind = 'command' | 'path' | 'host' | 'mcp-tool' | 'ai-service';

export type RuleCategory = 'secrets' | 'supply-chain' | 'injected-input' | 'destructive' | 'data-leaving' | 'mcp' | 'openmoat';

/** A rule to add to the team bundle's draft. */
export interface DraftRuleInput {
  readonly name: string;
  readonly category: RuleCategory;
  readonly match: { readonly kind: RuleMatchKind; readonly patterns: readonly string[] };
  readonly effect: RuleEffect;
  /** Shown to the agent and the person. */
  readonly why: string;
  /** Ship it as a shadow rule first: machines record what it would hold, and hold nothing. */
  readonly shadow: boolean;
}

// ---- MCP servers (MCP-Governance) ----

/** A team's decision on a server (Cloud): its allowlist. Machines still pin and accept each server themselves. */
export interface McpTeamDecision {
  readonly decision: 'pending' | 'allowed' | 'blocked';
  /** Who it is allowed for: the organisation, or the person who added it. */
  readonly scope: 'org' | 'person' | null;
  /** Raised by every change; a decision is sent against it (`ifVersion`). */
  readonly version: number;
}

export interface McpServer {
  readonly server: McpServerRef;
  /** The keyed hash of the command that launches it. */
  readonly launch: string | null;
  /** Machines that have it configured. */
  readonly machines: number;
  /** The pinned definition: its SHA-256 and the tools pinned; `null` while not pinned anywhere. */
  readonly pin: { readonly definition: string; readonly tools: number } | null;
  /** The pin's state on the machines: matches, or a tool definition changed since. */
  readonly state: 'matches' | 'changed' | 'not-pinned';
  /** A changed tool: its keyed hash, the pinned and the seen definition, and the machines holding it. */
  readonly change: { readonly tool: string; readonly pinned: string; readonly seen: string; readonly at: Millis; readonly holding: number; readonly accepted: number } | null;
  /** Who added it first, where (Cloud). */
  readonly added: { readonly person: string; readonly machine: string; readonly agent: string; readonly at: Millis } | null;
  /** The hosts it reaches: one host's keyed hash, or any host. */
  readonly reaches: { readonly host: string } | 'any' | null;
  /** The team's decision (Cloud, `teamAllowlist`); `null` in local mode. */
  readonly team: McpTeamDecision | null;
}

export interface McpPage {
  readonly items: readonly McpServer[];
  /** What a machine does with a server the team has not decided on (Cloud); `null` locally. */
  readonly unknownServers: 'hold' | 'allow' | null;
}

/** A team decision on one server (Cloud). */
export type McpDecisionInput =
  | { readonly server: string; readonly decision: 'allow'; readonly scope: 'org' | 'person' }
  | { readonly server: string; readonly decision: 'block' }
  /** The changed definition is approved for the team; each machine still accepts it (`openmoat mcp accept`). */
  | { readonly server: string; readonly decision: 'approve-change' }
  | { readonly server: string; readonly decision: 'keep-blocked' };

// ---- Prompt checks (Prompt-Check, ADR-154) ----

/** Whether this host checks prompts. `planned`: ADR-154 is not built; there is nothing to count. */
export type PromptCheckStatus =
  | { readonly status: 'planned' }
  | {
      readonly status: 'available';
      readonly stage: 'off' | 'monitor' | 'enforce';
      /** Prompts denied and warned this week: rule ids and verdicts only. */
      readonly week: { readonly denied: number; readonly warned: number };
    };

// ---- Secrets, search, shell, enrolment ----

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

/** What the shell shows everywhere: the enrol command and the sidebar's badges. */
export interface ShellInfo {
  /** The command a person runs to enrol a machine; `null` in local mode. */
  readonly enrolCommand: string | null;
  readonly approvalsWaiting: number;
  /** Things in the inbox, for its badge. */
  readonly inbox: number;
}

/** The "Connect your first machine" panel. */
export interface Enrolment {
  /** The commands to run, one per line, never chained with `&&`: `openmoat cloud enrol <slug>`, then `openmoat doctor --accept`. */
  readonly command: string;
  /** The machine the panel waits for, once its sign-in started. */
  readonly waitingFor: string | null;
  readonly connected: { readonly machine: string; readonly agents: readonly string[] } | null;
  readonly first: readonly Decision[];
}
