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
  /** How long the machine took to decide, in milliseconds; absent where the host does not keep it (Cloud). */
  readonly checkMs?: number;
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

/**
 * The kind of a change waiting for a second admin: turning SSO or two-factor off,
 * widening a rule, removing a safeguard, or anything else (`other`).
 */
export type FourEyesChange = 'sso-off' | 'two-factor-off' | 'rule-widen' | 'safeguard-off' | 'other';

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
  /** The machine takes an answer relayed from the console (ADR-152 §7); absent: answer at the machine. */
  readonly relay?: boolean;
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
  /** `holding`: how many machines hold the changed tool ("held on 18 machines"); optional. */
  | (InboxBase & { readonly kind: 'mcp-changed'; readonly server: McpServerRef; readonly tool: string; readonly pinned: string; readonly seen: string; readonly holding?: number })
  | (InboxBase & { readonly kind: 'rollout-drift'; readonly bundle: string; readonly serial: number; readonly machines: readonly string[] })
  | (InboxBase & { readonly kind: 'silent'; readonly machines: readonly { readonly name: string; readonly person: string }[]; readonly since: Millis })
  | (InboxBase & { readonly kind: 'outdated'; readonly machines: readonly string[]; readonly from: string; readonly to: string })
  | (InboxBase & { readonly kind: 'unprotected'; readonly agents: readonly { readonly agent: string; readonly machine: string }[] })
  | (InboxBase & { readonly kind: 'drift'; readonly machines: readonly string[] })
  | (InboxBase & { readonly kind: 'case'; readonly caseId: string; readonly rule: string; readonly machine: string; readonly assignee: string; readonly openedAt: Millis })
  /** Someone asked to join the team (Cloud; answered on the host's join-requests page). */
  | (InboxBase & { readonly kind: 'join-request'; readonly person: string; readonly email: string; readonly domain: string | null; readonly at: Millis })
  /** A change that needs a second admin (Cloud four-eyes; the host's pending change). */
  | (InboxBase & {
      readonly kind: 'four-eyes';
      readonly by: string;
      /** The change in words ("disabling SSO"); shown, never used to rank it. */
      readonly change: string;
      /**
       * What kind of change it is. One that lowers security (`LOWERS_SECURITY` in
       * `lib/priority.ts`) is P1 whatever `priority` says. Absent: ranked as given.
       */
      readonly changeType?: FourEyesChange;
      readonly expiresAt: Millis;
      /**
       * The host's id of the pending change, so "Review change" opens that change
       * through `links.pendingChange`. Absent: the row opens the list (`links.pendingChanges`).
       */
      readonly changeId?: string;
    })
  /**
   * A machine enrolled whose person has not accepted on it yet: it sends nothing
   * until `openmoat doctor --accept` runs there.
   */
  | (InboxBase & { readonly kind: 'enrolled'; readonly machine: string; readonly enrolledAt: Millis });

export type InboxKind = InboxItem['kind'];

export interface Inbox {
  /** `personal`: one person's machines (a personal workspace, or the local console). */
  readonly workspace: 'team' | 'personal';
  /** Highest priority first. */
  readonly items: readonly InboxItem[];
  /** "This week", from Monday to now. */
  readonly week: {
    readonly from: Millis;
    readonly stopped: number;
    readonly answered: number;
    /** The median time from hold to answer; `null` with no answer this week. */
    readonly medianAnswerMs: number | null;
    readonly inPolicy: number;
    readonly machines: number;
    /**
     * An estimate of the hours the checks saved, shown as a fifth number only when an
     * Admin turned "Show an estimate of time saved" on (off by default); `null`
     * or absent otherwise.
     */
    readonly hoursSaved?: number | null;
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

/**
 * `waiting`: enrolled and enforcing, not reporting until an admin approves it.
 * `enrolled`: enrolled, not sending yet, until its person runs `openmoat doctor --accept`
 * on it; `lastReportAt` is then when it enrolled.
 */
export type MachineStatus = 'reporting' | 'silent' | 'lock-drift' | 'waiting' | 'enrolled' | 'revoked';

/** What a machine is: CI runners and servers count as half a seat. */
export type MachineKind = 'workstation' | 'ci' | 'server';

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
  /** Absent: a workstation. */
  readonly kind?: MachineKind;
  /**
   * Who revoked its token and when (Cloud), for "Token revoked · by Lena W. · 14:32"
   * on its row. Optional: absent or `null`, a revoked row says "Revoked" only.
   */
  readonly revoked?: { readonly by: string; readonly at: Millis } | null;
}

/** The Machines page's filters besides the search; each absent or `all` filters nothing. */
export interface MachineFilter {
  readonly search: string;
  readonly protection: Protection | 'all';
  readonly status?: MachineStatus | 'all';
  readonly kind?: MachineKind | 'all';
  /** An OS as the machines report it ("macOS 15"). */
  readonly os?: string;
}

export interface MachinesPage {
  readonly items: readonly Machine[];
  /**
   * Every OS among the workspace's machines, whatever the filters, for the OS filter's
   * choices. Optional: without it the page offers the OSes of the machines it shows.
   */
  readonly facets?: { readonly os: readonly string[] };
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
  /** Who revoked the token and when (Cloud); absent while it is valid. */
  readonly revoked?: { readonly by: string; readonly at: Millis } | null;
  /** The policy it runs: the bundle's acceptance and signature, and the machine's own policy. */
  readonly policy?: {
    readonly bundle: { readonly name: string; readonly serial: number; readonly accepted: boolean; readonly keyHint: string | null } | null;
    /** The lock: matches, or files drifted from it; `null` when not reported. */
    readonly lock: 'matches' | 'drift' | null;
    /** Rules the machine added to the default ("default v1 + 2 local allows"). */
    readonly localAllows: number | null;
  };
  /** What the machine sends (ADR-153): full text, its share groups, and usage. */
  readonly shares?: { readonly fullText: boolean; readonly groups: readonly string[]; readonly usage: boolean };
  /** Whose key the machine's data is sealed with (ADR-156): Cloud's, or the company's own; `null` when unknown. */
  readonly keyMode?: 'cloud-held' | 'company' | null;
  /** The machine's MCP servers and the state of their pins. */
  readonly mcp?: readonly { readonly server: McpServerRef; readonly pin: string | null; readonly tools: number | null; readonly changed: number }[];
}

// ---- Protection: sandbox and confine per machine ----

/** One protection on a machine: on, off, or not for this OS; `null`: the machine did not report it. */
export type Switch = 'on' | 'off' | 'not-applicable' | null;

/** `openmoat proxy status`: the egress proxy service's state. */
export type ProxyState = 'running' | 'stopped' | 'drift-blocked' | 'crashlooping';

export interface MachineProtection {
  /** The agents whose own OS sandbox is on, and those without it; `null`: not reported. */
  readonly sandbox: { readonly on: readonly string[]; readonly off: readonly string[] } | null;
  readonly sandboxedStart: Switch;
  readonly strict: Switch;
  readonly managedHooks: Switch;
  /** The proxy service; `null`: not reported, `not-installed`: off. */
  readonly proxy: { readonly state: ProxyState | 'not-installed'; readonly caTrusted: boolean } | null;
  readonly decoys: Switch;
  readonly gate: Switch;
  /** The Windows agent account; `not-applicable` on other systems. */
  readonly agentAccount: Switch;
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
  /** The machine's id, which its pages are addressed by; absent from a server that does not send it yet. */
  readonly machineId?: string;
  /** The machine's name as listed. */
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

/** A session's risk: High, Medium or Low. */
export type SessionRisk = 'high' | 'medium' | 'low';

export interface SessionRow {
  /** The session's id: its keyed hash (Cloud's also names its machine). Opaque to the console. */
  readonly id: string;
  readonly agent: string;
  /** The model, only from a machine that reports usage (group `usage`); `null` otherwise. */
  readonly model: string | null;
  readonly machine: string;
  /** The machine's person; `null` for a machine with none (a CI runner, an owner who left). */
  readonly person: string | null;
  /** A CI runner's session (the "CI runs" view). Absent: not a CI runner's. */
  readonly ci?: boolean;
  readonly startedAt: Millis;
  readonly lastCallAt: Millis;
  readonly live: boolean;
  readonly calls: number;
  readonly verdicts: Readonly<Record<Verdict, number>>;
  /** What the session read, from taint steps; absent where the machine does not send them. */
  readonly taint?: Taint;
  /** The host's risk; absent, the console derives it from the verdicts (`riskOf`). */
  readonly risk?: SessionRisk;
  /**
   * The session's calls by tool kind (the list's Activity bar, Wrote files, Used MCP).
   * Absent where the host does not count them: the bar shows "—".
   */
  readonly kinds?: Readonly<Partial<Record<ToolKind, number>>>;
  /**
   * The rule ids that held or denied a call in the session, for the Rule filter (rule
   * ids only, never a call's text). Optional: absent, the Rule filter is not offered.
   */
  readonly rules?: readonly string[];
}

export interface SessionsPage {
  readonly items: readonly SessionRow[];
}

/** An open finding this session's held or denied calls count in (Cloud's findings). */
export interface SessionFinding {
  /** The finding's id: its page is `findings/<id>`. */
  readonly id: string;
  readonly ruleId: string;
  readonly severity: 'medium' | 'high' | 'critical';
}

/** A name (a file written, an MCP tool called) with how often and when last: from full text only. */
export interface NamedUse {
  readonly name: string;
  readonly calls: number;
  readonly lastAt: Millis;
}

/** Which of a session's calls the Calls and Approvals tabs ask for; every field optional. */
export interface SessionCallFilter {
  readonly verdicts?: readonly Verdict[];
  readonly kind?: ToolKind;
  readonly rule?: string;
  /** Only calls a shadow rule matched that would have held or denied them (`Decision.shadow`). */
  readonly watching?: boolean;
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
  /** The agent's version, from the machine's inventory; `null` when the host does not have it. */
  readonly agentVersion: string | null;
  /** How the agent is protected; `null` when the host does not have it. */
  readonly protection: Protection | null;
  readonly os: string;
  /** Whether the machine sends full text; otherwise every call is a keyed hash. */
  readonly fullText: boolean;
  /** The repository's keyed hash (group `identities`), and its name where the machine shares names. */
  readonly repository: { readonly hash: string; readonly name: string | null } | null;
  /** Verdicts over the session's time, in equal buckets. */
  readonly timeline: readonly { readonly start: Millis; readonly allow: number; readonly review: number; readonly deny: number }[];
  /** The calls listed (every stopped one, and the allowed ones the host keeps), newest first. */
  readonly events: readonly Decision[];
  /**
   * The cursor of the calls after `events`, for `ConsoleData.sessionCalls`; absent or
   * `null`, `events` are all the host lists.
   */
  readonly next?: string | null;
  /** `null` when the machine does not send taint steps (group `taint` off). */
  readonly taint: readonly TaintLink[] | null;
  /**
   * Files the agent wrote: a count and the writes' keyed hashes; `names` (each file's
   * writes) only from a full-text machine, to a viewer allowed to see its text.
   */
  readonly files: { readonly written: number; readonly hashes: readonly string[]; readonly names?: readonly NamedUse[] };
  /** MCP tools called, by name: only from a full-text machine, to a viewer allowed to see its text. */
  readonly mcpTools?: readonly NamedUse[];
  /** Open findings this session's calls count in; absent where the host keeps no findings. */
  readonly findings?: readonly SessionFinding[];
  /**
   * `null`: the agent does not report usage, or the machine does not send it (group `usage` off).
   * `byModel`: the same counts per model, largest first; absent where the host does not split them.
   */
  readonly usage: (TokenCounts & { readonly byModel?: readonly ModelTokens[] }) | null;
  /** Strict mode (ADR-149) was on when the session started; absent or `null`: not reported. */
  readonly strict?: boolean | null;
  /** When and why the session started, from the agent's start hook; absent or `null`: not reported. */
  readonly started?: { readonly at: Millis; readonly cause: StartCause | null } | null;
  /** When and why the session ended; absent or `null`: not ended, or not reported. */
  readonly ended?: { readonly at: Millis; readonly cause: EndCause } | null;
  /** Calls a shadow rule matched that would have held or denied them; absent: the host does not report shadow rules. */
  readonly watching?: number;
}

/** One model's token counts in a session. */
export type ModelTokens = TokenCounts & { readonly model: string };

/** Why a session started (protocol v1.1): the agent's start hook, or its first call when it has none. */
export type StartCause = 'startup' | 'resume' | 'clear' | 'compact' | 'first_call';

/** Why a session ended (protocol v1.1). */
export type EndCause = 'clear' | 'logout' | 'exit' | 'other';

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
    /** How the same call (by its keyed hash) was answered in this console in the last 30 days; `null`: not known. */
    readonly history: { readonly approved: number; readonly declined: number } | null;
  };
  /**
   * The machine takes an answer relayed from the console (ADR-152 §7, PLANNED). Absent or
   * false: the console shows the machine's own command and never an Approve button.
   */
  readonly relay?: boolean;
  /**
   * The held call is the signed-in person's own: nobody approves their own call from the
   * console or Slack. At their own terminal, or in their own Telegram chat, they can, for
   * their own machine.
   */
  readonly own?: boolean;
}

export type AnswerChannel = 'console' | 'terminal' | 'telegram' | 'slack';

export interface AnsweredApproval {
  readonly id: string;
  readonly text: string | null;
  readonly toolKind: ToolKind;
  /** `expired`: nobody answered in time; the call stayed held and the agent was told no. */
  readonly outcome: 'approved' | 'declined' | 'expired';
  readonly by: string;
  readonly channel: AnswerChannel;
  readonly at: Millis;
}

export interface ApprovalsPage {
  readonly waiting: readonly Approval[];
  /** How many wait, when `waiting` may hold only the first of them; absent: `waiting` holds all. */
  readonly waitingTotal?: number;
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

/** Who is offered a serial that is not offered to every machine yet. */
export interface BundleStage {
  /** The share of the machines, in percent; 0 while only `group` is offered it. */
  readonly share: number;
  readonly group: string | null;
  /** The machines in both. */
  readonly machines: number;
  /** Offered to no new machine for now. */
  readonly paused: boolean;
  /** The serial the other machines are offered; `null` with none. */
  readonly others: number | null;
}

export interface Policies {
  readonly bundle: {
    readonly name: string;
    readonly serial: number;
    readonly signedBy: string;
    readonly keyHint: string;
    readonly current: number;
    readonly machines: number;
    /** Set while only some machines are offered it (ADR-155 decision 4); absent once every machine is. */
    readonly stage?: BundleStage | null;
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

/**
 * OpenMoat's rule categories, in the order the facts list them (`spec/facts/rules.json`
 * `categories`, from openmoat-core's `rule_id::Category`). `RULE_CATEGORIES` in
 * `lib/rules.ts` is the ordered list; a test keeps the two equal.
 */
export type RuleCategory =
  | 'credentials'
  | 'exfiltration'
  | 'destruction'
  | 'tampering'
  | 'persistence'
  | 'supply-chain'
  | 'execution'
  | 'network'
  | 'privacy'
  | 'workspace'
  | 'policy'
  | 'operations';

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

/** A policy's prompt-check stage (ADR-154): nothing checked, counted only, or enforced. */
export type PromptCheckStage = 'off' | 'monitor' | 'enforce';

/** The prompt-check rules (ADR-154 decision 2). */
export type PromptCheckRule = 'prompt-secret' | 'prompt-private-key' | 'prompt-card' | 'prompt-personal-data';

/** Whether this host checks prompts. `planned`: ADR-154 is not built; there is nothing to count. */
export type PromptCheckStatus =
  | { readonly status: 'planned' }
  | {
      readonly status: 'available';
      readonly stage: PromptCheckStage;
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
  /** Held calls waiting in the workspace (local: on this machine). */
  readonly approvalsWaiting: number;
  /**
   * Of those, the signed-in person's own (`Approval.own`). While the console cannot relay
   * an answer (`answerApprovals` off), the amber Approvals badge counts only these: the
   * person answers their own call at their own terminal, and nobody else is alerted to a
   * call they cannot answer. Absent: 0. The local console counts every call as its own.
   */
  readonly approvalsOwn?: number;
  /** Things in the inbox, for its badge. */
  readonly inbox: number;
}

// ---- Overview (the workspace's home) ----

/** The person's own machine, as the Overview's "Your machine" shows it. */
export interface OverviewMachine {
  /** Its computer name, as it reported it. */
  readonly name: string;
  /** Its operating system as people read it ("macOS"). */
  readonly os: string;
  /** When it enrolled; `null` where nobody can tell (the local console's own machine). */
  readonly connectedAt: Millis | null;
  /** It reports; a silent machine is not online. */
  readonly online: boolean;
}

/**
 * What is left to set up, by who the person is in the workspace. Its Owner connects a
 * machine, has the built-in policy applied on it and invites the team; anyone who joined
 * connects their own machine. A step is done from what the service saw, never from a click.
 */
export type OverviewSetup =
  | {
      readonly kind: 'owner';
      /** The machine that counts: the Owner's own, else the workspace's first; `null` before one enrolled. */
      readonly connected: string | null;
      /** The Owner's own machine that enrolled and waits for an admin's approval; `null` when none does. */
      readonly pending: string | null;
      /** The built-in policy is on that machine: inferred from its enrolment, which runs after `openmoat init` applied it. */
      readonly policyApplied: boolean;
      /** Someone besides the Owner joined or was invited. */
      readonly invited: boolean;
    }
  | {
      readonly kind: 'member';
      /** The person's own machine; `null` before theirs enrolled. */
      readonly connected: string | null;
      /** Their own machine that enrolled and waits for an admin's approval; `null` when none does. */
      readonly pending: string | null;
    };

/** The workspace's home: the person's machine, what is left to set up and the team in numbers. */
export interface Overview {
  /** The person's own machine; `null` before one enrolled. */
  readonly machine: OverviewMachine | null;
  /** `null` where there is nothing to set up: the local console, or a role that enrols no machine. */
  readonly setup: OverviewSetup | null;
  /** Members who joined and invitations still open; `null` where the person cannot see them, or locally. */
  readonly team: { readonly members: number; readonly invitations: number } | null;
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

// ==================================================================================
// Cloud's pages: approval settings, machine approvals, cases, evidence,
// audit export, the activity log, CI runs, the policy library and rollout. Each is
// behind its capability, so the local console never asks for one.
// ==================================================================================

// ---- Approval settings (ADR-152 §7; tables approval_policies, approval_votes) ----

export type ApproverRole = 'admin' | 'approver';

export interface ApprovalSettings {
  /** Raised by every save; a save is sent against it (`ifVersion`). */
  readonly version: number;
  /** Which roles may answer, and who holds each. */
  readonly roles: readonly { readonly role: ApproverRole; readonly on: boolean; readonly people: readonly string[] }[];
  /** Members of a group may answer; `null` on a plan without groups. */
  readonly groups: { readonly on: boolean } | null;
  /** The team's minimum number of different approvers; a machine can ask for more, never fewer. */
  readonly minApprovers: 1 | 2;
  /** What each machine allows: set on the machine, shown read-only. An empty list: answer at the machine. */
  readonly machines: readonly { readonly id: string; readonly machine: string; readonly remoteRules: readonly string[]; readonly approvers: number | null }[];
}

/** What a save sends. Self-approval, signing and "deny is never relayed" are not settings: they always hold. */
export interface ApprovalSettingsInput {
  readonly roles: Readonly<Record<ApproverRole, boolean>>;
  readonly groups: boolean;
  readonly minApprovers: 1 | 2;
}

// ---- Machine approvals (migration 0018) ----

/** Why a machine waits for an admin. */
export type MachineWaitReason = 'password-sign-in' | 'personal-domain' | 'unknown-device';

/** Why a machine needed no admin step. */
export type PreApproval = 'sso' | 'verified-domain' | 'enrol-key';

export interface MachineApprovals {
  readonly version: number;
  /** Off by default: every enrolled machine reports at once. Personal workspaces never need approval. */
  readonly required: boolean;
  /** Enrolled and enforcing, not reporting yet. */
  readonly waiting: readonly { readonly id: string; readonly name: string; readonly person: string; readonly os: string; readonly reason: MachineWaitReason }[];
  readonly recent: readonly {
    readonly id: string;
    readonly name: string;
    /** `null`: the machine's person is not known. */
    readonly person: string | null;
    readonly outcome: 'pre-approved' | 'approved' | 'rejected';
    readonly how: PreApproval | null;
    /** Who approved or rejected it. */
    readonly by: string | null;
  }[];
}

// ---- Cases (migration 0012) ----

export type CaseStatus = 'open' | 'investigating' | 'resolved';
export type CaseSeverity = 'high' | 'medium' | 'low';
export type CaseResolution = 'fixed' | 'benign' | 'accepted-risk';

export interface CaseRow {
  /** "CASE-41". */
  readonly id: string;
  readonly title: string;
  readonly severity: CaseSeverity;
  readonly status: CaseStatus;
  readonly owner: string;
  readonly openedAt: Millis;
  readonly machines: readonly string[];
  readonly rule: string;
}

/** The Cases page's filters; each absent or `all` filters nothing. */
export interface CaseFilter {
  readonly status: CaseStatus | 'all';
  /** The owner's name as the workspace shows it ("Ravi S."). */
  readonly owner?: string;
  readonly severity?: CaseSeverity | 'all';
  readonly rule?: string;
}

export interface CasesPage {
  readonly items: readonly CaseRow[];
  /**
   * Every owner and rule among the workspace's cases, whatever the filters, for the
   * filters' choices. Optional: without it the page offers those of the rows it shows.
   */
  readonly facets?: { readonly owners: readonly string[]; readonly rules: readonly string[] };
  readonly counts: { readonly open: number; readonly investigating: number; readonly resolved: number; readonly all: number };
  readonly highOpen: number;
  /** The median time to resolve over 30 days; `null` with none resolved. */
  readonly medianResolveMs: number | null;
  readonly oldestOpen: { readonly id: string; readonly since: Millis } | null;
  /** The person most cases wait on, for "1 waiting on Ravi S.". */
  readonly waitingOn: { readonly person: string; readonly cases: number } | null;
}

/** One entry of a case's timeline: decisions and answers from machines (metadata), and people's notes. */
export type CaseEvent =
  | { readonly kind: 'decision'; readonly at: Millis; readonly verdict: 'review' | 'deny'; readonly rule: string; readonly agent: string; readonly machine: string; readonly call: string; readonly session: string | null }
  | { readonly kind: 'answer'; readonly at: Millis; readonly call: string; readonly outcome: 'approved' | 'declined' | 'expired'; readonly by: string | null; readonly channel: AnswerChannel; readonly afterMs: number }
  | { readonly kind: 'opened'; readonly at: Millis; readonly by: string; readonly severity: CaseSeverity; readonly owner: string }
  | { readonly kind: 'assigned'; readonly at: Millis; readonly to: string; readonly note: string | null }
  | { readonly kind: 'note'; readonly at: Millis; readonly by: string; readonly text: string }
  | { readonly kind: 'rule-change'; readonly at: Millis; readonly bundle: string; readonly serial: number; readonly rule: string };

export interface CaseDetail {
  readonly case: CaseRow;
  /** Raised by every change; a resolve is sent against it (`ifVersion`). */
  readonly version: number;
  readonly assignee: string | null;
  readonly timeline: readonly CaseEvent[];
  /** Log entries the case cites: their chain position and the link to the one before. */
  readonly evidence: readonly { readonly entry: number; readonly prev: string; readonly hash: string }[];
  /** The cited entries' chain checked against the machines' checkpoints; `null` before a check. */
  readonly chainVerified: boolean | null;
  readonly resolution: { readonly kind: CaseResolution; readonly note: string; readonly by: string; readonly at: Millis } | null;
}

export interface ResolveCaseInput {
  readonly id: string;
  readonly resolution: CaseResolution;
  readonly note: string;
}

// ---- Evidence (migration 0017) ----

export interface EvidencePage {
  /** The hash chain over the period: entries, gaps, and whether it verified. */
  readonly chain: { readonly entries: number; readonly gaps: number; readonly verified: boolean };
  readonly periods: readonly { readonly id: string; readonly label: string }[];
  readonly frameworks: readonly { readonly id: string; readonly label: string; readonly on: boolean }[];
  /** Controls with the evidence behind them; `counts` are one or two numbers ("36 / 28"). */
  readonly controls: readonly { readonly id: string; readonly name: string; readonly evidence: string; readonly counts: readonly number[] }[];
  readonly checkpoints: readonly { readonly at: Millis; readonly root: string; readonly witnesses: number }[];
  readonly reports: readonly { readonly id: string; readonly name: string; readonly period: string; readonly by: string; readonly pages: number; readonly packBytes: number | null }[];
  /** The workspace's plan has the full pack; otherwise a one-page summary only. */
  readonly pack: boolean;
}

// ---- Audit export ----

export type AuditSinkId = 'splunk' | 'sentinel' | 'datadog' | 'otlp' | 'webhook';

export interface AuditPage {
  readonly kept: number;
  readonly retentionDays: number;
  readonly witnessed: { readonly done: number; readonly total: number };
  readonly gaps: readonly { readonly machine: string; readonly skipped: number; readonly why: 'backlog-full' }[];
  /** SIEM streams from the console: on Business+; `plan` shows the plan state. */
  readonly siem: 'available' | 'plan';
  readonly sinks: readonly { readonly id: AuditSinkId; readonly connected: boolean }[];
  /** Each machine's latest checkpoint against what Cloud holds. */
  readonly checkpoints: readonly {
    readonly machine: string;
    readonly at: Millis;
    readonly witnesses: number;
    readonly root: string;
    readonly events: number;
    readonly status: 'matches' | 'gap' | 'mismatch';
    readonly skipped: number;
  }[];
}

// ---- The activity log (migration 0007) ----

export interface ActivityEntry {
  readonly id: string;
  /** Its position in the hash chain. */
  readonly seq: number;
  readonly at: Millis;
  /** The person, or who acted without one: the system, or a break-glass sign-in. */
  readonly actor: { readonly kind: 'person'; readonly name: string } | { readonly kind: 'system' } | { readonly kind: 'break-glass' };
  /** A dotted action id ("member.role.changed"). */
  readonly action: string;
  readonly target: string;
  readonly ip: string | null;
  readonly before: string | null;
  readonly after: string | null;
}

/** Which days the activity log shows: today, the last 7 or 30 days, or every kept day. */
export type ActivityDay = 'today' | '7d' | '30d' | 'all';

/** The activity log's filters; each absent or `all` filters nothing. */
export interface ActivityFilter {
  readonly search: string;
  /** A person's name, or `system` or `break-glass` for an entry without one. */
  readonly person?: string;
  /** A dotted action id ("member.role.changed"). */
  readonly action?: string;
  readonly day?: ActivityDay;
}

export interface ActivityPage {
  readonly items: readonly ActivityEntry[];
  /**
   * Every person and action in the kept log, whatever the filters, for the filters'
   * choices. Optional: without it the page offers those of the entries it shows.
   */
  readonly facets?: { readonly people: readonly string[]; readonly actions: readonly string[] };
  readonly chain: { readonly entries: number; readonly intact: boolean };
  readonly retentionDays: number;
}

export interface ActivityEntryDetail {
  readonly entry: ActivityEntry;
  readonly email: string | null;
  readonly signIn: string | null;
  readonly session: string | null;
  readonly place: string | null;
  readonly targetEmail: string | null;
  readonly hash: string;
  readonly prev: string;
  /** The link to the entry before holds. */
  readonly verified: boolean;
}

// ---- CI runs (table ci_runs, share: check_diff, ADR-153) ----

export interface CiRun {
  readonly id: string;
  /** The repository's keyed hash. */
  readonly repo: string;
  readonly at: Millis;
  readonly result: 'pass' | 'fail';
  readonly rules: readonly { readonly rule: string; readonly result: 'pass' | 'fail' }[];
}

export interface CiRunsPage {
  readonly items: readonly CiRun[];
}

// ---- The policy library ----

export interface LibraryEntry {
  readonly id: string;
  readonly title: string;
  readonly text: string;
  readonly category: RuleCategory;
  /** A rule of the default policy, a policy setting, or a team rule to start from. */
  readonly kind: 'rule' | 'setting' | 'template';
  /** The rule id with its verdict, or the setting's key. */
  readonly ref: string;
  readonly verdict: Verdict | null;
  /** Already on machines: by default, where a decoy is planted, or in the draft; `null` to add. */
  readonly state: 'default' | 'where-planted' | 'in-draft' | null;
}

export interface LibraryPage {
  readonly items: readonly LibraryEntry[];
  /** "Default policy v1 · 6 team settings". */
  readonly policyVersion: number;
  readonly teamSettings: number;
}

// ---- Policy rollout (ADR-155) ----

/**
 * Where a machine says it is with a published serial: accepted, fetched and waiting for its
 * person, not fetched, drifted or failed; `not-reported` where it sent no team report.
 */
export type RolloutState = 'accepted' | 'pending' | 'not-fetched' | 'not-reported' | 'drifted' | 'failed';

export interface RolloutPage {
  readonly bundle: { readonly name: string; readonly serial: number; readonly keyHint: string; readonly deny: number; readonly review: number; readonly loosened: number } | null;
  /** The serial before, for "Publish vN+2 with vN-1's rules"; `null` with none. */
  readonly previous: number | null;
  /** The next free serial. */
  readonly next: number;
  /** Who can fetch the serial: stages, or `null` where stages are off (one card). */
  readonly stages: readonly { readonly share: number; readonly group: string | null; readonly machines: number; readonly available: boolean; readonly accepted: number | null; readonly since: Millis | null }[] | null;
  readonly counts: Readonly<Record<RolloutState, number>>;
  readonly machines: readonly {
    readonly id: string;
    readonly name: string;
    readonly group: string | null;
    readonly has: number | null;
    readonly state: RolloutState;
    readonly at: Millis | null;
    readonly by: string | null;
    readonly reason: 'edited' | 'key-not-trusted' | null;
  }[];
  readonly total: number;
}
