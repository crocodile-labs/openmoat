// The one interface every console screen reads through. Two implementations live
// outside this package: the local one over `openmoat-api` (`openmoat serve`) and the
// Cloud one. `createSampleData()` (./sample) is the in-memory one for development,
// tests and the gallery.
//
// Rules for an implementation:
// - Return the shapes of ./types.ts. Strings are shown as text, never as markup.
// - Never put a call's text in `CallText.text` unless the machine sent full text.
// - Put a protocol v1.1 field (taint, sessions, usage, identities, shadow) in only when
//   the machine sent it; leave it `null` or absent otherwise. Never send a zero for a
//   count the agent did not report.
// - Reject with a `ConsoleDataError`, so every screen can say what happened.
// - Honour `signal`: a screen that is left aborts its requests.
// - One instance serves one workspace. Cloud builds one per organisation, bound to its
//   id, so no call can reach another organisation's data (README, "Embedding in a host
//   app (Cloud)").
// - An edit of a versioned resource carries `ifVersion`: refuse a stale one with a
//   `conflict` error naming who changed it and when; never overwrite silently.
// - A create carries an `idempotencyKey`: answer a repeat of the same key with the first
//   answer, so a retry or a double submit creates nothing twice.

import type {
  ActivityEntryDetail,
  ActivityFilter,
  ActivityPage,
  CaseFilter,
  MachineFilter,
  Analytics,
  ApprovalAnswer,
  ApprovalOutcome,
  ApprovalSettings,
  ApprovalSettingsInput,
  ApprovalsPage,
  AuditPage,
  CaseDetail,
  CasesPage,
  CiRunsPage,
  EvidencePage,
  LibraryPage,
  MachineApprovals,
  MachineProtection,
  ResolveCaseInput,
  RolloutPage,
  Decision,
  DecisionFilter,
  DecisionsPage,
  DraftRuleInput,
  Enrolment,
  FindingMark,
  FindingType,
  FindingView,
  FindingsPage,
  FleetHealth,
  Inbox,
  InventoryPage,
  LiveSummary,
  MachineDetail,
  MachinesPage,
  McpDecisionInput,
  McpPage,
  Millis,
  Overview,
  Policies,
  PromptCheckStatus,
  Range,
  SearchHit,
  SecretsPage,
  SessionDetail,
  SessionCallFilter,
  SessionsPage,
  ShellInfo,
  UsageReport,
} from './types';

export interface RequestOptions {
  readonly signal?: AbortSignal;
}

/** What a create sends besides its input. */
export interface CreateOptions {
  /**
   * Made once per thing the person means to create, and sent again unchanged by a retry
   * or a double submit. The service answers a repeat with its first answer, and refuses
   * the same key with a different request.
   */
  readonly idempotencyKey: string;
}

/** What a change to a versioned resource sends besides its input. */
export interface EditOptions extends CreateOptions {
  /** The version the person saw; refuse with a `conflict` if it changed since. */
  readonly ifVersion: number;
}

/** Stops a subscription. */
export type Unsubscribe = () => void;

/** Whether a decision stream is flowing, or lost its connection and is trying again. */
export type StreamStatus = 'live' | 'reconnecting';

export interface ConsoleData {
  shell(opts?: RequestOptions): Promise<ShellInfo>;
  /**
   * The workspace's home for the signed-in person: their own machine, what is left to set
   * up, and how many joined and were invited. Every part from what the service holds; a
   * part it cannot know is `null`, never a guess.
   */
  overview(opts?: RequestOptions): Promise<Overview>;
  /** What needs a person now, highest priority first, and this week's numbers. */
  inbox(opts?: RequestOptions): Promise<Inbox>;
  findings(q: { readonly view: FindingView; readonly type: FindingType | 'all' }, opts?: RequestOptions): Promise<FindingsPage>;
  /**
   * Marks findings as reviewed. A mark with `ifVersion` is refused with a `conflict` if
   * its finding changed since; then none of the marks is saved.
   */
  markReviewed(marks: readonly FindingMark[]): Promise<void>;
  analytics(q: { readonly range: Range }, opts?: RequestOptions): Promise<Analytics>;
  /** Tokens per model, person and agent, from agents that report usage (group `usage`). */
  usage(q: { readonly range: Range }, opts?: RequestOptions): Promise<UsageReport>;
  /**
   * The workspace's machines. `status`, `kind` and `os` are optional filters: an
   * implementation that does not apply them returns more rows, and the page filters
   * those itself, so every implementation shows the same rows.
   */
  machines(q: MachineFilter, opts?: RequestOptions): Promise<MachinesPage>;
  machine(id: string, opts?: RequestOptions): Promise<MachineDetail>;
  /**
   * Revokes a machine's token: the service refuses its events from now on. The machine
   * keeps enforcing its own policy; Cloud only (`capabilities.revokeMachines`).
   */
  revokeMachine(id: string): Promise<void>;
  fleet(opts?: RequestOptions): Promise<FleetHealth>;
  inventory(opts?: RequestOptions): Promise<InventoryPage>;
  sessions(q: { readonly range: Range }, opts?: RequestOptions): Promise<SessionsPage>;
  session(id: string, opts?: RequestOptions): Promise<SessionDetail>;
  /**
   * A page of one session's calls, newest first, from `cursor` (`null`: the first page),
   * those `filter` picks. Optional: a host without it lists `SessionDetail.events` alone.
   */
  sessionCalls?(id: string, q: { readonly filter: SessionCallFilter; readonly cursor: string | null; readonly limit: number }, opts?: RequestOptions): Promise<DecisionsPage>;
  /** A page of decisions, newest first. */
  decisions(q: { readonly filter: DecisionFilter; readonly cursor: string | null; readonly limit: number }, opts?: RequestOptions): Promise<DecisionsPage>;
  /**
   * New decisions as machines make them, newest last. `onStatus` is optional both ways:
   * an implementation that knows its stream dropped calls it with `reconnecting`, and
   * with `live` once decisions flow again, so Live activity can say "Reconnecting to the
   * stream…". One that never calls it is always shown as streaming.
   */
  subscribeDecisions(filter: DecisionFilter, onDecision: (d: Decision) => void, onStatus?: (status: StreamStatus) => void): Unsubscribe;
  liveSummary(opts?: RequestOptions): Promise<LiveSummary>;
  approvals(opts?: RequestOptions): Promise<ApprovalsPage>;
  /**
   * Relays one answer for one exact held call. The machine checks it (approver, rule,
   * digest, expiry, used once) and says whether it took it; the console never decides.
   * An answer is a create: a repeat with the same `idempotencyKey` gets the first
   * outcome back, not a second answer.
   */
  answerApproval(answer: ApprovalAnswer, opts?: CreateOptions): Promise<ApprovalOutcome>;
  policies(opts?: RequestOptions): Promise<Policies>;
  /**
   * Adds a rule to the team bundle's draft (Cloud, `capabilities.policyDrafts`), against
   * the draft's version: a stale one is refused with a `conflict`. The draft is signed
   * and rolled out elsewhere; nothing reaches a machine here.
   */
  addDraftRule(rule: DraftRuleInput, opts: EditOptions): Promise<{ readonly serial: number; readonly version: number }>;
  mcpServers(opts?: RequestOptions): Promise<McpPage>;
  /**
   * Records the team's decision on a server (Cloud, `capabilities.teamAllowlist`), against
   * its version. It changes the team's allowlist only: each machine still pins the server
   * and accepts a changed definition itself (`openmoat mcp accept`).
   */
  decideMcpServer(decision: McpDecisionInput, opts: EditOptions): Promise<{ readonly version: number; readonly at: Millis }>;
  promptChecks(opts?: RequestOptions): Promise<PromptCheckStatus>;
  secrets(opts?: RequestOptions): Promise<SecretsPage>;
  search(query: string, opts?: RequestOptions): Promise<readonly SearchHit[]>;
  enrolment(opts?: RequestOptions): Promise<Enrolment>;
  /**
   * A machine's sandbox and confine state (inventory and `share: local_state`).
   * A protection the machine did not report is `null`, never "off".
   */
  machineProtection(id: string, opts?: RequestOptions): Promise<MachineProtection>;

  // ---- Cloud only: each behind its capability, never asked for in local mode ----

  /** Who may answer held calls (`approvalSettings`). */
  approvalSettings(opts?: RequestOptions): Promise<ApprovalSettings>;
  /** Saves who may answer against the version the person saw; a stale one is a `conflict`. */
  saveApprovalSettings(input: ApprovalSettingsInput, opts: EditOptions): Promise<{ readonly version: number }>;
  /** Machines waiting before they report, and recent decisions (`machineApprovals`). */
  machineApprovals(opts?: RequestOptions): Promise<MachineApprovals>;
  /** Turns approval for new machines on or off. Protection never waits on it. */
  setMachineApproval(required: boolean, opts: EditOptions): Promise<{ readonly version: number }>;
  /** Lets one waiting machine report, or refuses its reports; it enforces either way. */
  decideMachine(input: { readonly id: string; readonly decision: 'approve' | 'reject' }, opts: CreateOptions): Promise<void>;
  /** Cases by status; `owner`, `severity` and `rule` are optional filters, applied by the page too. */
  cases(q: CaseFilter, opts?: RequestOptions): Promise<CasesPage>;
  case(id: string, opts?: RequestOptions): Promise<CaseDetail>;
  /** Adds a person's note to a case's timeline. */
  addCaseNote(input: { readonly id: string; readonly text: string }, opts: CreateOptions): Promise<void>;
  /** Resolves a case against the version the person saw. */
  resolveCase(input: ResolveCaseInput, opts: EditOptions): Promise<{ readonly version: number }>;
  evidence(opts?: RequestOptions): Promise<EvidencePage>;
  audit(opts?: RequestOptions): Promise<AuditPage>;
  /** The log, newest first; `person`, `action` and `day` are optional filters, applied by the page too. */
  activity(q: ActivityFilter, opts?: RequestOptions): Promise<ActivityPage>;
  activityEntry(id: string, opts?: RequestOptions): Promise<ActivityEntryDetail>;
  ciRuns(opts?: RequestOptions): Promise<CiRunsPage>;
  library(opts?: RequestOptions): Promise<LibraryPage>;
  rollout(opts?: RequestOptions): Promise<RolloutPage>;
}

/**
 * Every reason a request can fail, so a screen can say what still works and the next
 * step. Tested against `spec/facts/errors.json`'s `console_kinds` (ADR-160).
 */
export const CONSOLE_ERROR_KINDS = ['offline', 'unauthorised', 'forbidden', 'not-found', 'conflict', 'server'] as const;

/** Why a request failed. */
export type ConsoleDataErrorKind = (typeof CONSOLE_ERROR_KINDS)[number];

/** Who changed a resource since the person loaded it, so an edit with `ifVersion` was refused. */
export interface ConflictDetails {
  /** The person who made the change, as the workspace names them ("Lena W."). */
  readonly changedBy: string;
  readonly changedAt: Millis;
  /** The resource's version now; "Keep mine" sends the change again against it. */
  readonly version?: number;
  /** Which resource, when the edit named several (a finding's id). */
  readonly id?: string;
}

export class ConsoleDataError extends Error {
  readonly kind: ConsoleDataErrorKind;
  /** Set for `conflict`. */
  readonly conflict: ConflictDetails | undefined;
  /** Why the change was refused, as the host says it to the person; the screen shows it beside what was refused. */
  readonly reason: string | undefined;

  constructor(kind: ConsoleDataErrorKind, message?: string, conflict?: ConflictDetails, reason?: string) {
    super(message ?? kind);
    this.name = 'ConsoleDataError';
    this.kind = kind;
    this.conflict = conflict;
    this.reason = reason;
  }
}

/** The kind of any thrown value: a `ConsoleDataError`'s own, `server` otherwise. */
export function errorKind(error: unknown): ConsoleDataErrorKind {
  return error instanceof ConsoleDataError ? error.kind : 'server';
}

/** The host's sentence for a refused change, or `null` when it gave none. */
export function reasonOf(error: unknown): string | null {
  return error instanceof ConsoleDataError ? (error.reason ?? null) : null;
}

/** The conflict a refused edit reports, or `null` for any other error. */
export function conflictOf(error: unknown): ConflictDetails | null {
  return error instanceof ConsoleDataError && error.kind === 'conflict' && error.conflict ? error.conflict : null;
}
