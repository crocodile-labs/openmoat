// The one interface every console screen reads through. Two implementations live
// outside this package: the local one over `openmoat-api` (`openmoat serve`) and the
// Cloud one. `createSampleData()` (./sample) is the in-memory one for development,
// tests and the gallery.
//
// Rules for an implementation:
// - Return the shapes of ./types.ts. Strings are shown as text, never as markup.
// - Never put a call's text in `CallText.text` unless the machine sent full text.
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
  AgentView,
  AgentsPage,
  Analytics,
  ApprovalAnswer,
  ApprovalOutcome,
  ApprovalsPage,
  Decision,
  DecisionFilter,
  DecisionsPage,
  Enrolment,
  FindingMark,
  FindingType,
  FindingView,
  FindingsPage,
  LiveSummary,
  MachineDetail,
  MachinesPage,
  McpPage,
  Overview,
  Policies,
  Protection,
  Range,
  SearchHit,
  SecretsPage,
  SessionDetail,
  SessionView,
  SessionsPage,
  Millis,
  ShellInfo,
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

/** Stops a subscription. */
export type Unsubscribe = () => void;

export interface ConsoleData {
  shell(opts?: RequestOptions): Promise<ShellInfo>;
  overview(q: { readonly range: Range }, opts?: RequestOptions): Promise<Overview>;
  findings(q: { readonly view: FindingView; readonly type: FindingType | 'all' }, opts?: RequestOptions): Promise<FindingsPage>;
  /**
   * Marks findings as reviewed. A mark with `ifVersion` is refused with a `conflict` if
   * its finding changed since; then none of the marks is saved.
   */
  markReviewed(marks: readonly FindingMark[]): Promise<void>;
  analytics(q: { readonly range: Range }, opts?: RequestOptions): Promise<Analytics>;
  machines(q: { readonly search: string; readonly protection: Protection | 'all' }, opts?: RequestOptions): Promise<MachinesPage>;
  machine(id: string, opts?: RequestOptions): Promise<MachineDetail>;
  /**
   * Revokes a machine's token: the service refuses its events from now on. The machine
   * keeps enforcing its own policy; Cloud only (`capabilities.revokeMachines`).
   */
  revokeMachine(id: string): Promise<void>;
  agents(q: { readonly view: AgentView }, opts?: RequestOptions): Promise<AgentsPage>;
  sessions(q: { readonly view: SessionView }, opts?: RequestOptions): Promise<SessionsPage>;
  session(id: string, opts?: RequestOptions): Promise<SessionDetail>;
  /** A page of decisions, newest first. */
  decisions(q: { readonly filter: DecisionFilter; readonly cursor: string | null; readonly limit: number }, opts?: RequestOptions): Promise<DecisionsPage>;
  /** New decisions as machines make them, newest last. */
  subscribeDecisions(filter: DecisionFilter, onDecision: (d: Decision) => void): Unsubscribe;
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
  mcpServers(opts?: RequestOptions): Promise<McpPage>;
  secrets(opts?: RequestOptions): Promise<SecretsPage>;
  search(query: string, opts?: RequestOptions): Promise<readonly SearchHit[]>;
  enrolment(opts?: RequestOptions): Promise<Enrolment>;
}

/** Why a request failed, so a screen can say what still works and the next step. */
export type ConsoleDataErrorKind = 'offline' | 'unauthorised' | 'forbidden' | 'not-found' | 'conflict' | 'server';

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

  constructor(kind: ConsoleDataErrorKind, message?: string, conflict?: ConflictDetails) {
    super(message ?? kind);
    this.name = 'ConsoleDataError';
    this.kind = kind;
    this.conflict = conflict;
  }
}

/** The kind of any thrown value: a `ConsoleDataError`'s own, `server` otherwise. */
export function errorKind(error: unknown): ConsoleDataErrorKind {
  return error instanceof ConsoleDataError ? error.kind : 'server';
}

/** The conflict a refused edit reports, or `null` for any other error. */
export function conflictOf(error: unknown): ConflictDetails | null {
  return error instanceof ConsoleDataError && error.kind === 'conflict' && error.conflict ? error.conflict : null;
}
