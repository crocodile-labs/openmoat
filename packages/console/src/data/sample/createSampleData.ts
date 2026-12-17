// An in-memory ConsoleData for development, tests and the gallery. Deterministic: the
// same seed and start time give the same data. It waits a realistic, seeded delay before
// each answer and can be told to fail, so every screen's loading and error states can be
// seen. Metadata only, except the calls shown from full-text machines.

import { ConsoleDataError } from '../ConsoleData';
import type { ConsoleData, ConsoleDataErrorKind, RequestOptions, StreamStatus, Unsubscribe } from '../ConsoleData';
import type {
  Analytics,
  ApprovalAnswer,
  ApprovalOutcome,
  DayBucket,
  Decision,
  DecisionFilter,
  DraftRuleInput,
  Enrolment,
  FindingsPage,
  FleetHealth,
  FleetIssue,
  Inbox,
  InboxItem,
  InventoryPage,
  Machine,
  MachineFilter,
  MachinesPage,
  McpDecisionInput,
  McpPage,
  McpServer,
  Overview,
  Policies,
  PolicyRule,
  Range,
  RuleActivity,
  RuleBreakdown,
  SearchHit,
  SessionDetail,
  SessionRow,
  TokenCounts,
  UsageReport,
  UsageRow,
  Verdict,
} from '../types';
import { distinct, filterMachines, matchesCall } from '../filters';
import { rankInbox } from '../../lib/priority';
import { LATEST, MY_TEAM, RULE_TITLES, STREAM_TEMPLATES, TOOL_KINDS, buildFixtures, dayAt } from './fixtures';
import { createCloudSample } from './cloudSample';
import { createRandom } from './random';

/** Which organisation the sample shows. */
/**
 * Which organisation the sample shows: Acme Labs, Maya's Personal workspace, a team with
 * no machine yet, or one whose machines enrolled and none reports yet.
 */
export type SampleScenario = 'team' | 'personal' | 'empty' | 'enrolled';

export interface SampleOptions {
  readonly scenario?: SampleScenario;
  readonly seed?: number;
  /** The sample's "now". Default: 2 December 2026, 14:09:20, local time. */
  readonly start?: number;
  /** `running` moves the sample's clock with the real one; `fixed` stays at `start`. */
  readonly clock?: 'running' | 'fixed';
  /** The delay of each answer, in milliseconds: `[min, max]`, or `0` for none. */
  readonly latency?: readonly [number, number] | 0;
  /** A new live decision every this many milliseconds; `0` for none. */
  readonly streamEvery?: number;
  /** The enrolment panel connects this long after the sample starts. */
  readonly connectAfter?: number;
  /** The held calls' machines take an answer relayed from the console (ADR-152 §7, PLANNED); default: none does. */
  readonly relay?: boolean;
  /** An Admin turned "Show an estimate of time saved" on; default off. */
  readonly hoursSaved?: boolean;
}

export interface SampleData extends ConsoleData {
  /** The sample's clock: pass it to `ConsoleApp` as `clock`. */
  now(): number;
  /** Makes every request fail with `kind`, or work again with `null`. */
  failWith(kind: ConsoleDataErrorKind | null): void;
}

export const SAMPLE_START = new Date(2026, 11, 2, 14, 9, 20).getTime();

type Method = Exclude<keyof ConsoleData, 'subscribeDecisions'>;

/** Acme Labs' whole fleet: 214 machines, 212 in policy, 2 revoked. */
const TEAM_MACHINES = 214;
const TEAM_OFF_POLICY = 2;
/** Acme Labs' members and the invitations still open, as its Members page lists them. */
const TEAM_MEMBERS = 12;
const TEAM_INVITATIONS = 3;
/** Revoked machines beyond the one the sample lists (old-laptop). */
const TEAM_REVOKED_UNLISTED = 1;

/** `total` split over `weights` in whole numbers that add up to `total`. */
function split(total: number, weights: readonly number[]): number[] {
  const sum = weights.reduce((n, w) => n + w, 0) || 1;
  const parts = weights.map((w) => Math.floor((total * w) / sum));
  const rest = total - parts.reduce((n, p) => n + p, 0);
  if (parts.length > 0) parts[0] = (parts[0] ?? 0) + rest;
  return parts;
}

/** The older of two "x.y.z" versions comes first. */
function olderThan(version: string, than: string): boolean {
  const a = version.split('.').map(Number);
  const b = than.split('.').map(Number);
  for (let i = 0; i < 3; i += 1) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d !== 0) return d < 0;
  }
  return false;
}

export function createSampleData(options: SampleOptions = {}): SampleData {
  const scenario = options.scenario ?? 'team';
  const rnd = createRandom(options.seed ?? 20261202);
  const start = options.start ?? SAMPLE_START;
  const createdAt = Date.now();
  const now = (): number => (options.clock === 'fixed' ? start : start + (Date.now() - createdAt));
  const latency = options.latency ?? [120, 420];
  const streamEvery = options.streamEvery ?? 1500;
  const connectAfter = options.connectAfter ?? 8000;
  let failure: ConsoleDataErrorKind | null = null;

  const fx = buildFixtures(start, rnd);
  const team = scenario === 'team';
  const personal = scenario === 'personal';
  // A team whose machines enrolled and none reports yet: nothing has arrived, as with no machine.
  const enrolling = scenario === 'enrolled';
  const empty = scenario === 'empty' || enrolling;
  const mine = (machine: string): boolean => !personal || machine === 'maya-mbp';
  // Maya's Personal workspace is her one machine with its own agents.
  const machines = enrolling ? fx.enrolling : empty ? [] : personal ? [fx.personalMaya] : fx.machines;
  const inventory = empty ? [] : personal ? fx.personalInventory : fx.inventory;
  const decisions = empty ? [] : fx.decisions.filter((d) => mine(d.machine));
  const findings = empty ? [] : fx.findings.filter((f) => mine(f.decision.machine));
  const sessions = empty ? [] : fx.sessions.filter((s) => mine(s.machine));
  const approvals = empty ? [] : fx.approvals.filter((a) => mine(a.machine)).map((a) => (options.relay ? { ...a, relay: true } : a));
  const answered = empty ? [] : [...fx.answered];
  const mcp: McpServer[] = empty ? [] : team ? fx.mcp.map((s) => ({ ...s })) : fx.mcp.filter((s) => s.team?.decision === 'allowed' && s.server.name !== null).map((s) => ({ ...s, team: null, added: null }));
  const policies: { current: Policies } = {
    current: empty ? { bundle: null, draft: null, deny: [], review: [] } : personal ? { ...fx.policies, bundle: null, draft: null } : fx.policies,
  };
  const reviewed = new Set<string>();
  /** Each finding's version (1 until it changes) and who changed it last. */
  const findingChanges = new Map<string, { readonly version: number; readonly by: string; readonly at: number }>();
  const findingVersion = (id: string): number => findingChanges.get(id)?.version ?? 1;
  /** The first outcome per idempotency key, and the request it answered. */
  const answersByKey = new Map<string, { readonly request: string; readonly outcome: unknown }>();
  /** Revoked tokens: who revoked each and when. The sample's old laptop was revoked by Lena W. */
  const revoked = new Map<string, { readonly by: string; readonly at: number }>(
    machines.filter((m) => m.status === 'revoked').map((m) => [m.id, { by: 'Lena W.', at: m.lastReportAt + 60_000 }] as const),
  );
  const withRevoked = (m: Machine): Machine => {
    const r = revoked.get(m.id);
    return r === undefined ? m : { ...m, status: 'revoked', revoked: r };
  };
  const listeners = new Set<(d: Decision) => void>();
  const streamStatus = new Set<(s: StreamStatus) => void>();
  const cloud =createCloudSample({ start, now, empty, personal, machines });

  /** Waits the sample's delay, then answers or fails. */
  async function answer<T>(method: Method, make: () => T, opts?: RequestOptions): Promise<T> {
    const delay = latency === 0 ? 0 : rnd.int(latency[0], latency[1]);
    if (delay > 0) {
      await new Promise<void>((resolve, reject) => {
        const timer = setTimeout(resolve, delay);
        opts?.signal?.addEventListener('abort', () => {
          clearTimeout(timer);
          reject(new DOMException('aborted', 'AbortError'));
        });
      });
    }
    if (failure) throw new ConsoleDataError(failure, `${method}: ${failure}`);
    return make();
  }

  /** A create answered once per idempotency key: a repeat gets the first answer, another request under the key is refused. */
  function once<T>(key: string, request: string, make: () => T): T {
    const first = answersByKey.get(key);
    if (first) {
      if (first.request !== request) throw new ConsoleDataError('server', 'idempotency key reused for a different request');
      return first.outcome as T;
    }
    const outcome = make();
    answersByKey.set(key, { request, outcome });
    return outcome;
  }

  const matches = (d: Decision, f: DecisionFilter): boolean => {
    if (f.verdicts && f.verdicts.length > 0 && !f.verdicts.includes(d.verdict)) return false;
    switch (f.tools ?? 'all') {
      case 'shell':
        return d.toolKind === 'shell';
      case 'file':
        return d.toolKind === 'fs.read' || d.toolKind === 'fs.write';
      case 'fetch':
        return d.toolKind === 'fetch' || d.toolKind === 'net' || d.toolKind === 'web.search';
      case 'mcp':
        return d.toolKind === 'mcp';
      default:
        return true;
    }
  };

  // ---- what needs a person ----

  const silentMachines = (): Machine[] => machines.filter((m) => withRevoked(m).status === 'silent');
  // A revoked machine reports nothing more, so it is not asked to upgrade.
  const outdatedMachines = (): Machine[] => machines.filter((m) => withRevoked(m).status !== 'revoked' && olderThan(m.version, LATEST));

  function fleetIssues(): FleetIssue[] {
    const issues: FleetIssue[] = [];
    const unprotected = inventory.filter((a) => a.protection === 'none');
    if (unprotected.length > 0) issues.push({ kind: 'unprotected', targets: unprotected.map((a) => ({ machine: a.machine, agent: a.agent })) });
    const notTrusted = inventory.filter((a) => a.hook === 'not-trusted');
    if (notTrusted.length > 0) issues.push({ kind: 'not-trusted', targets: notTrusted.map((a) => ({ machine: a.machine, agent: a.agent })) });
    const drift = machines.filter((m) => m.status === 'lock-drift');
    if (drift.length > 0) issues.push({ kind: 'drift', targets: drift.map((m) => ({ machine: m.name, agent: null })) });
    const outdated = outdatedMachines();
    if (outdated.length > 0) issues.push({ kind: 'outdated', targets: outdated.map((m) => ({ machine: m.name, agent: null })), latest: LATEST });
    const silent = silentMachines();
    if (silent.length > 0) issues.push({ kind: 'silent', targets: silent.map((m) => ({ machine: m.name, agent: null })), since: Math.min(...silent.map((m) => m.lastReportAt)) });
    return issues;
  }

  function inboxItems(): InboxItem[] {
    if (enrolling) {
      return machines.filter((m) => m.status === 'enrolled').map((m): InboxItem => ({ id: `enrolled:${m.id}`, kind: 'enrolled', priority: 'p2', mine: m.person === 'Maya R.', machine: m.name, enrolledAt: m.lastReportAt }));
    }
    if (empty) return [];
    const items: InboxItem[] = [];
    const waiting = approvals.filter((a) => a.expiresAt > now());
    if (waiting.length > 0) {
      items.push({
        id: 'approvals',
        kind: 'approvals',
        priority: 'p1',
        mine: true,
        calls: waiting.map((a) => ({
          id: a.id,
          digest: a.digest,
          rule: a.rules[0] ?? '',
          machine: a.machine,
          agent: a.agent,
          person: a.person,
          call: a.context?.call ?? a.digest,
          expiresAt: a.expiresAt,
          ...(a.relay ? { relay: true } : {}),
        })),
      });
    }
    // In the sample's order; the sort below keeps it within a priority.
    for (const s of mcp) {
      if (s.team?.decision === 'pending' && s.added) {
        items.push({ id: `mcp-new:${s.server.id}`, kind: 'mcp-new', priority: 'p1', mine: false, server: s.server, person: s.added.person, machine: s.added.machine, agent: s.added.agent, tools: s.pin?.tools ?? 0 });
      }
    }
    if (team) items.push({ id: 'join:priya', kind: 'join-request', priority: 'p1', mine: false, person: 'Priya N.', email: 'priya@acme.example', domain: 'acme.example', at: now() - 2 * 3_600_000 });
    for (const s of mcp) {
      if (s.change && s.team?.decision !== 'blocked') {
        items.push({ id: `mcp-changed:${s.server.id}`, kind: 'mcp-changed', priority: 'p2', mine: true, server: s.server, tool: s.change.tool, pinned: s.change.pinned, seen: s.change.seen, ...(team ? { holding: s.change.holding } : {}) });
      }
    }
    const bundle = policies.current.bundle;
    const behind = machines.filter((m) => m.team !== null && m.team.behind > 0);
    if (bundle && behind.length > 0) items.push({ id: 'rollout', kind: 'rollout-drift', priority: 'p2', mine: false, bundle: bundle.name, serial: bundle.serial, machines: behind.map((m) => m.name) });
    const drift = machines.filter((m) => m.status === 'lock-drift');
    if (drift.length > 0) items.push({ id: 'drift', kind: 'drift', priority: 'p2', mine: false, machines: drift.map((m) => m.name) });
    // One person's unprotected agent is theirs to fix now (P1); in a team it is one of the fleet's (P2).
    const unprotected = inventory.filter((a) => a.protection === 'none');
    if (unprotected.length > 0) items.push({ id: 'unprotected', kind: 'unprotected', priority: team ? 'p2' : 'p1', mine: unprotected.some((a) => a.machine === 'maya-mbp'), agents: unprotected.map((a) => ({ agent: a.agent, machine: a.machine })) });
    const silent = silentMachines();
    if (silent.length > 0) items.push({ id: 'silent', kind: 'silent', priority: 'p2', mine: false, machines: silent.map((m) => ({ name: m.name, person: m.person })), since: Math.min(...silent.map((m) => m.lastReportAt)) });
    // Given P3 as a host might; its type lowers security, so it ranks P1 (`inboxPriority`).
    if (team) items.push({ id: 'four-eyes:sso', kind: 'four-eyes', priority: 'p3', mine: false, by: 'Lena W.', change: 'disabling SSO', changeType: 'sso-off', expiresAt: now() + 47 * 3_600_000, changeId: 'chg_sso_off' });
    const outdated = outdatedMachines();
    if (outdated.length > 0) items.push({ id: 'outdated', kind: 'outdated', priority: 'p3', mine: outdated.some((m) => m.name === 'maya-mbp'), machines: outdated.map((m) => m.name), from: outdated.map((m) => m.version).sort()[0] ?? LATEST, to: LATEST });
    if (team) items.push({ id: 'case-41', kind: 'case', priority: 'p3', mine: false, caseId: 'CASE-41', rule: 'token-egress', machine: 'maya-mbp', assignee: 'Ravi S.', openedAt: dayAt(start, 3, '10:12') });
    return rankInbox(items);
  }

  function inbox(): Inbox {
    const t = now();
    const monday = dayAt(t, (new Date(t).getDay() + 6) % 7, '00:00');
    const inPolicy = machines.filter((m) => m.status !== 'lock-drift' && m.status !== 'silent' && (m.team === null || m.team.behind === 0)).length;
    return {
      workspace: team || empty ? 'team' : 'personal',
      items: inboxItems(),
      week: empty
        ? { from: monday, stopped: 0, answered: 0, medianAnswerMs: null, inPolicy: 0, machines: 0 }
        : personal
          ? { from: monday, stopped: 9, answered: 4, medianAnswerMs: 38_000, inPolicy, machines: machines.length }
          : { from: monday, stopped: 47, answered: 38, medianAnswerMs: 112_000, inPolicy: TEAM_MACHINES - TEAM_OFF_POLICY, machines: TEAM_MACHINES, hoursSaved: options.hoursSaved ? 31 : null },
      bundle: policies.current.bundle ? { name: policies.current.bundle.name, serial: policies.current.bundle.serial } : null,
      agents: personal ? inventory.map((a) => ({ name: a.agent, machine: a.machine, protection: a.protection })) : [],
    };
  }

  // ---- analytics ----

  function analytics(range: Range): Analytics {
    if (empty) {
      return {
        range, checked: 0, checkedChange: null, denied: 0, deniedRules: 0, held: 0, medianAnswerMs: null, medianAnswerChangeMs: null,
        reviewsPerActiveHour: null, inPolicy: 0, machines: 0, days: [], columns: { agent: [], person: [], model: [], repository: [] }, rules: [], severity: [],
      };
    }
    const rows: [string, Verdict, number][] = personal
      ? [['secrets-paths', 'deny', 1], ['pipe-to-shell', 'deny', 1], ['injected-input', 'review', 2], ['package-near-miss', 'review', 1]]
      : [
          ['secrets-paths', 'deny', 24], ['pipe-to-shell', 'deny', 19], ['token-egress', 'deny', 11], ['canary', 'deny', 7],
          ['package-near-miss', 'review', 14], ['injected-input', 'review', 11], ['destructive', 'review', 8], ['runs-later', 'review', 4],
        ];
    const columns: Record<RuleBreakdown, string[]> = personal
      ? { agent: ['Claude Code', 'Codex', 'Cursor'], person: ['Maya R.'], model: ['claude-opus-4-5', 'gpt-5-codex'], repository: ['acme/shop-api', 'repo#' + 'a41c9e'] }
      : {
          agent: ['Claude Code', 'Codex', 'Cursor', 'Gemini CLI'],
          person: ['Maya R.', 'Sam O.', 'Lena W.', 'Arjun K.'],
          model: ['claude-sonnet-4-5', 'gpt-5-codex', 'claude-opus-4-5'],
          repository: ['acme/shop-api', 'acme/payments-api', 'repo#a41c9e'],
        };
    const weights: Record<RuleBreakdown, number[]> = { agent: [5, 3, 2, 1], person: [4, 3, 2, 1], model: [5, 3, 1], repository: [4, 2, 1] };
    const rules: RuleActivity[] = rows.map(([rule, verdict, hits]) => {
      const by = {} as Record<RuleBreakdown, Record<string, number>>;
      for (const k of ['agent', 'person', 'model', 'repository'] as const) {
        const parts = split(hits, weights[k].slice(0, columns[k].length));
        by[k] = Object.fromEntries(columns[k].map((c, i) => [c, parts[i] ?? 0]));
      }
      return { rule, verdict, hits, by };
    });
    const denied = rules.filter((r) => r.verdict === 'deny').reduce((n, r) => n + r.hits, 0);
    const held = rules.filter((r) => r.verdict === 'review').reduce((n, r) => n + r.hits, 0);
    const allows = personal ? [380, 412, 455, 120, 96, 470, 401] : [6120, 7340, 9389, 1210, 880, 8810, 7900];
    const denies = split(denied, [9, 12, 14, 1, 1, 13, 12]);
    const reviews = split(held, [4, 6, 9, 1, 1, 8, 9]);
    const days: DayBucket[] = allows.map((allow, i) => ({ start: dayAt(start, 6 - i, '00:00'), allow, review: reviews[i] ?? 0, deny: denies[i] ?? 0 }));
    const checked = days.reduce((n, d) => n + d.allow + d.review + d.deny, 0);
    const level = (r: string): 'high' | 'medium' | 'low' => (['token-egress', 'secrets-paths', 'canary'].includes(r) ? 'high' : ['pipe-to-shell', 'injected-input', 'destructive'].includes(r) ? 'medium' : 'low');
    const severity = (['high', 'medium', 'low'] as const).map((l) => {
      const of = rules.filter((r) => level(r.rule) === l);
      return { level: l, count: of.reduce((n, r) => n + r.hits, 0), rules: of.map((r) => r.rule) };
    });
    const inPolicy = inbox().week.inPolicy;
    return {
      range,
      checked,
      checkedChange: personal ? null : 0.08,
      denied,
      deniedRules: rules.filter((r) => r.verdict === 'deny').length,
      held,
      medianAnswerMs: personal ? 38_000 : 112_000,
      medianAnswerChangeMs: personal ? null : -24_000,
      reviewsPerActiveHour: personal ? 0.4 : 0.9,
      inPolicy,
      machines: team ? TEAM_MACHINES : machines.length,
      days,
      columns,
      rules,
      severity: [...severity, { level: 'info', count: checked - denied - held, rules: [] }],
    };
  }

  function usage(range: Range): UsageReport {
    if (empty) {
      return { range, agents: [], totals: { input: null, output: null, cached: null, reasoning: null }, days: [], by: { model: [], person: [], agent: [], ci: [] }, ci: { runners: 0, runs: 0 } };
    }
    // Only Claude Code's transcript carries token counts; Codex and Cursor name the model only (ADR-153 §5).
    const reportsModel = new Set(['Claude Code', 'Codex', 'Cursor']);
    const agentNames = [...new Set(inventory.map((a) => a.agent))];
    const agents = agentNames.map((agent) => ({ agent, model: reportsModel.has(agent), tokens: agent === 'Claude Code', machines: new Set(inventory.filter((a) => a.agent === agent).map((a) => a.machine)).size }));
    const scale = personal ? 0.05 : 1;
    const n = (x: number): number => Math.round(x * scale);
    const tokens = (input: number, output: number, cached: number): TokenCounts => ({ input: n(input), output: n(output), cached: n(cached), reasoning: null });
    const none: TokenCounts = { input: null, output: null, cached: null, reasoning: null };
    const r = (name: string, sessionsCount: number, t: TokenCounts): UsageRow => ({ name, sessions: sessionsCount, ...t });
    const byModel: UsageRow[] = personal
      ? [r('claude-opus-4-5', 6, tokens(96_200_000, 14_900_000, 301_100_000)), r('gpt-5-codex', 3, none)]
      : [
          r('claude-sonnet-4-5', 140, tokens(71_000_000, 10_900_000, 228_000_000)),
          r('claude-opus-4-5', 31, tokens(25_200_000, 4_000_000, 73_100_000)),
          r('gpt-5-codex', 64, none),
          r('cursor', 22, none),
        ];
    const totals: TokenCounts = byModel.reduce<TokenCounts>(
      (acc, row) => ({
        input: row.input === null ? acc.input : (acc.input ?? 0) + row.input,
        output: row.output === null ? acc.output : (acc.output ?? 0) + row.output,
        cached: row.cached === null ? acc.cached : (acc.cached ?? 0) + row.cached,
        reasoning: row.reasoning === null ? acc.reasoning : (acc.reasoning ?? 0) + row.reasoning,
      }),
      none,
    );
    const daySplit = [0.12, 0.15, 0.19, 0.03, 0.02, 0.27, 0.22];
    const days = daySplit.map((w, i) => ({ start: dayAt(start, 6 - i, '00:00'), input: Math.round((totals.input ?? 0) * w), output: Math.round((totals.output ?? 0) * w), cached: Math.round((totals.cached ?? 0) * w) }));
    const byPerson: UsageRow[] = personal
      ? [r('Maya R.', 6, tokens(96_200_000, 14_900_000, 301_100_000))]
      : [
          r('Sam O.', 48, tokens(31_000_000, 4_800_000, 98_000_000)),
          r('Maya R.', 41, tokens(26_400_000, 4_100_000, 83_000_000)),
          r('Lena W.', 37, tokens(21_800_000, 3_300_000, 70_100_000)),
          r('Priya N.', 45, tokens(17_000_000, 2_700_000, 50_000_000)),
        ];
    const byAgent: UsageRow[] = agents.map((a) => {
      const sessionsOf = sessions.filter((s) => s.agent === a.agent).length;
      return a.tokens ? r(a.agent, sessionsOf, totals) : r(a.agent, sessionsOf, none);
    });
    return {
      range,
      agents,
      totals,
      days,
      by: { model: byModel, person: byPerson, agent: byAgent, ci: [] },
      ci: personal ? { runners: 0, runs: 0 } : { runners: 2, runs: 61 },
    };
  }

  // ---- findings, machines, sessions ----

  function findingsPage(view: string, type: string): FindingsPage {
    const status = (id: string, s: string): string => (reviewed.has(id) ? 'reviewed' : s);
    const needs = (id: string, s: string): boolean => ['open', 'waiting'].includes(status(id, s));
    const all = findings.map((f) => ({ ...f, status: status(f.id, f.status) as typeof f.status, version: findingVersion(f.id) }));
    const items = all.filter(
      (f) => (type === 'all' || f.type === type) && (view === 'all' || (view === 'needs-review') === needs(f.id, f.status)),
    );
    const needsReview = all.filter((f) => needs(f.id, f.status)).length;
    const extra = personal || empty ? 0 : 14;
    return {
      items,
      counts: { needsReview, reviewed: all.length - needsReview + extra, all: all.length + extra },
      lastEventAt: decisions[0]?.at ?? null,
    };
  }

  /** What the machine does with one answer: the checks, then the count of approvers. */
  function answerOnce(ans: ApprovalAnswer): ApprovalOutcome {
    const i = approvals.findIndex((a) => a.id === ans.id);
    const a = approvals[i];
    if (!a) return { status: 'refused', reason: 'used', machine: '', person: '' };
    if (a.digest !== ans.digest) return { status: 'refused', reason: 'digest-mismatch', machine: a.machine, person: a.person };
    if (a.expiresAt <= now()) return { status: 'refused', reason: 'expired', machine: a.machine, person: a.person };
    const given = a.approvers.given.length + 1;
    if (ans.answer === 'approve' && given < a.approvers.required) {
      approvals[i] = { ...a, approvers: { ...a.approvers, given: [...a.approvers.given, 'You'] } };
      return { status: 'accepted', approvers: { required: a.approvers.required, given } };
    }
    approvals.splice(i, 1);
    answered.unshift({
      id: a.id,
      text: a.text?.text.split('\n')[0] ?? null,
      toolKind: a.toolKind,
      outcome: ans.answer === 'approve' ? 'approved' : 'declined',
      by: 'You',
      channel: 'console',
      at: now(),
    });
    return { status: 'accepted', approvers: { required: a.approvers.required, given } };
  }

  function machinesPage(q: MachineFilter): MachinesPage {
    const items = filterMachines(machines.map(withRevoked), q);
    return {
      items,
      facets: { os: distinct(machines.map((m) => m.os)) },
      // A team's list is one page of a 214-machine fleet: its counts are the
      // fleet's, and the rows this sample holds add what the person changes (a revoke).
      counts: (() => {
        const shown = machines.map(withRevoked);
        const of = (s: Machine['status']): number => shown.filter((m) => m.status === s).length;
        const total = team ? TEAM_MACHINES : machines.length;
        const revokedNow = of('revoked') + (team ? TEAM_REVOKED_UNLISTED : 0);
        return {
          total,
          reporting: total - of('silent') - of('waiting') - revokedNow,
          silent: of('silent'),
          offPolicy: team ? TEAM_OFF_POLICY : machines.filter((m) => m.team === null || m.team.behind > 0).length,
          revoked: revokedNow,
        };
      })(),
    };
  }

  function inventoryPage(): InventoryPage {
    return {
      items: inventory,
      counts: {
        installs: inventory.length,
        machines: new Set(inventory.map((a) => a.machine)).size,
        sandboxed: inventory.filter((a) => a.protection === 'hook-and-os-sandbox').length,
        unprotected: inventory.filter((a) => a.protection === 'none').length,
        drift: inventory.filter((a) => a.hook === 'drift').length,
        mcpServers: inventory.reduce((n, a) => n + a.mcp.servers, 0),
        hooks: inventory.filter((a) => a.hook !== 'missing').length + inventory.reduce((n, a) => n + a.otherHooks, 0),
      },
      latestInventoryAt: empty ? null : start - 5 * 60_000,
    };
  }

  function fleet(): FleetHealth {
    return {
      machines: team ? TEAM_MACHINES : machines.length,
      // Fleet health's groups (their machine counts are the fleet's, beyond the rows listed here)
      groups: team
        ? [
            { name: 'Platform', machines: 38, score: 98, issues: { outdated: 1 } },
            { name: 'Mobile', machines: 52, score: 91, issues: { outdated: 3, silent: 1 } },
            { name: 'Data', machines: 61, score: 76, issues: { unprotected: 2 } },
            { name: 'CI runners', machines: 63, score: 84, issues: { outdated: 5, silent: 1 } },
          ]
        : [],
      issues: empty ? [] : fleetIssues(),
    };
  }

  /** The verdicts of a session spread over twelve equal stretches of its time. */
  function timeline(s: SessionRow): SessionDetail['timeline'] {
    const buckets = 12;
    const step = Math.max(1, (s.lastCallAt - s.startedAt) / buckets);
    const allow = split(s.verdicts.allow + s.verdicts.defer, [3, 5, 6, 4, 7, 8, 6, 5, 9, 7, 4, 3]);
    const review = split(s.verdicts.review, [0, 1, 0, 1, 0, 1, 0, 1, 1, 1, 1, 0]);
    const deny = split(s.verdicts.deny, [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
    return Array.from({ length: buckets }, (_, i) => ({ start: Math.round(s.startedAt + i * step), allow: allow[i] ?? 0, review: review[i] ?? 0, deny: deny[i] ?? 0 }));
  }

  function sessionDetail(s: SessionRow): SessionDetail {
    const machine = machines.find((m) => m.name === s.machine);
    const extra = fx.sessionExtra.get(s.id);
    const events = extra?.events ?? decisions.filter((d) => d.machine === s.machine && d.agent === s.agent).map((d) => ({ ...d, session: s.id }));
    const usageOn = s.model !== null;
    const open = findings.filter((f) => f.status === 'open' && f.decision.machine === s.machine && f.decision.rules.some((r) => s.rules?.includes(r)));
    return {
      session: s,
      agentVersion: inventory.find((a) => a.machine === s.machine && a.agent === s.agent)?.version ?? null,
      protection: machine?.protection ?? null,
      os: machine?.os ?? '',
      fullText: machine?.fullText ?? false,
      repository: extra?.repository ?? null,
      timeline: timeline(s),
      events,
      // A machine without the taint group sends no steps: `null`, not an empty chain.
      taint: extra ? extra.taint : s.taint === 'clean' ? [] : null,
      files: extra?.files ?? { written: events.filter((e) => e.toolKind === 'fs.write').length, hashes: [] },
      ...(extra?.mcpTools === undefined ? {} : { mcpTools: extra.mcpTools }),
      findings: open.map((f) => ({ id: f.id, ruleId: f.decision.rules[0] ?? f.type, severity: f.severity })),
      usage: extra ? extra.usage : usageOn && s.agent === 'Claude Code' ? { input: s.calls * 2900, output: s.calls * 210, cached: s.calls * 8200, reasoning: null } : null,
      // Claude Code reports a session's end; the sample's ended ones exited after their last call.
      ...(s.live || s.agent !== 'Claude Code' ? {} : { ended: { at: s.lastCallAt, cause: 'exit' as const } }),
      ...extra?.v11,
    };
  }

  function searchHits(query: string): SearchHit[] {
    const q = query.trim().toLowerCase();
    if (q === '') return [];
    const hits: SearchHit[] = [];
    for (const m of machines) {
      if (m.name.includes(q) || m.person.toLowerCase().includes(q)) {
        hits.push({ kind: 'machine', title: m.name, detail: `${m.person} · ${m.agents.map((a) => a.name).join(', ')}`, to: `machines/${m.id}` });
      }
    }
    for (const a of approvals) {
      if (a.machine.includes(q) || a.person.toLowerCase().includes(q) || a.rules.some((r) => r.includes(q))) {
        hits.push({ kind: 'approval', title: a.text?.text ?? a.rules.join(', '), detail: `${a.machine} · ${a.rules.join(', ')}`, to: 'approvals' });
      }
    }
    const people = [...new Set(machines.map((m) => m.person).filter((p) => p !== 'CI'))];
    for (const p of people) if (p.toLowerCase().includes(q)) hits.push({ kind: 'member', title: p, detail: machines.filter((m) => m.person === p).map((m) => m.name).join(', '), to: 'machines' });
    for (const r of [...policies.current.deny, ...policies.current.review]) if (r.id.includes(q) || r.title.toLowerCase().includes(q)) hits.push({ kind: 'rule', title: r.title, detail: r.id, to: 'policies' });
    for (const s of sessions) if (s.id.startsWith(q)) hits.push({ kind: 'session', title: `${s.agent} on ${s.machine}`, detail: s.id, to: `sessions/${s.id}` });
    return hits.slice(0, 8);
  }

  function enrolment(): Enrolment {
    const connected = now() - start >= connectAfter;
    const t = now();
    const hash = (): { shown: 'hash'; hash: string } => ({ shown: 'hash', hash: rnd.hex(64) });
    const first: Decision[] = connected
      ? [
          ['14:04:12', 'allow', 'Claude Code', 'Bash', 'dev-shell'],
          ['14:04:05', 'defer', 'Codex', 'Bash', 'default'],
          ['14:03:58', 'deny', 'Codex', 'Read', 'secrets-paths'],
          ['14:03:51', 'allow', 'Cursor', 'Edit', 'project-fs'],
        ].map(([hms = '', verdict = 'allow', agent = '', tool = '', rule = ''], i) => ({
          id: `ev_first_${i}`,
          at: dayAt(t, 0, hms),
          machine: 'maya-mbp',
          agent,
          toolKind: TOOL_KINDS[tool] ?? 'tool.unknown',
          call: hash(),
          verdict: verdict as Verdict,
          rules: [rule],
          session: rnd.hex(64),
          checkMs: 1,
        }))
      : [];
    return {
      command: 'openmoat cloud enrol acme-labs\nopenmoat doctor --accept',
      waitingFor: 'maya-mbp',
      connected: connected ? { machine: 'maya-mbp', agents: ['Claude Code', 'Codex', 'Cursor'] } : null,
      first,
    };
  }

  // ---- edits ----

  function addDraftRule(rule: DraftRuleInput, ifVersion: number): { serial: number; version: number } {
    const p = policies.current;
    if (!p.draft) throw new ConsoleDataError('not-found', 'no draft');
    if (ifVersion !== p.draft.version) throw new ConsoleDataError('conflict', 'draft changed', { changedBy: 'Sam O.', changedAt: now() - 5 * 60_000, version: p.draft.version });
    const added: PolicyRule = {
      id: `team:${p.bundle?.name ?? 'team'}:policy:${rule.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'rule'}`,
      title: rule.name,
      match: rule.match.patterns,
      why: rule.why,
      hits: null,
      newInDraft: true,
      shadow: rule.shadow,
    };
    const draft = {
      ...p.draft,
      version: p.draft.version + 1,
      addedDeny: p.draft.addedDeny + (rule.effect === 'deny' ? 1 : 0),
      addedReview: p.draft.addedReview + (rule.effect === 'review' ? 1 : 0),
    };
    policies.current = {
      ...p,
      draft,
      deny: rule.effect === 'deny' ? [...p.deny, added] : p.deny,
      review: rule.effect === 'review' ? [...p.review, added] : p.review,
      narrow: rule.effect === 'narrow' ? [...(p.narrow ?? []), added] : p.narrow ?? [],
    };
    return { serial: draft.serial, version: draft.version };
  }

  function decideMcp(d: McpDecisionInput, ifVersion: number): { version: number; at: number } {
    const i = mcp.findIndex((s) => s.server.id === d.server);
    const s = mcp[i];
    if (!s || !s.team) throw new ConsoleDataError('not-found', `server ${d.server}`);
    if (s.team.version !== ifVersion) throw new ConsoleDataError('conflict', 'server changed', { changedBy: 'Lena W.', changedAt: now() - 2 * 60_000, version: s.team.version });
    const version = s.team.version + 1;
    const next: McpServer['team'] =
      d.decision === 'allow'
        ? { decision: 'allowed', scope: d.scope, version }
        : d.decision === 'block' || d.decision === 'keep-blocked'
          ? { decision: 'blocked', scope: null, version }
          : { ...s.team, version };
    // Approving a change is the team's record only: machines keep holding the tool until each accepts it.
    mcp[i] = { ...s, team: next };
    return { version, at: now() };
  }

  let timer: ReturnType<typeof setInterval> | null = null;
  function ensureStream(): void {
    if (timer !== null || streamEvery <= 0 || machines.length === 0) return;
    timer = setInterval(() => {
      const live = machines.filter((m) => m.status !== 'silent');
      const m = live[rnd.int(0, live.length - 1)];
      if (!m || failure !== null) return;
      const agent = m.agents[rnd.int(0, m.agents.length - 1)]?.name ?? 'Claude Code';
      const tpl = rnd.pick(STREAM_TEMPLATES);
      const why = RULE_TITLES[tpl.rule];
      const base = {
        id: `ev_live_${rnd.hex(12)}`,
        at: now(),
        machine: m.name,
        agent,
        toolKind: TOOL_KINDS[tpl.tool] ?? 'tool.unknown',
        verdict: tpl.verdict,
        rules: [tpl.rule],
        session: rnd.hex(64),
        checkMs: rnd.int(6, 24) / 10,
        ...(why !== undefined ? { why } : {}),
      };
      const d: Decision = m.fullText
        ? { ...base, tool: tpl.tool, call: { shown: 'text', text: tpl.text } }
        : { ...base, call: { shown: 'hash', hash: rnd.hex(64) } };
      decisions.unshift(d);
      for (const l of listeners) l(d);
    }, streamEvery);
  }

  return {
    now,
    failWith(kind) {
      const was = failure;
      failure = kind;
      // The live stream drops with the rest of the service, and comes back with it.
      if ((was === null) !== (kind === null)) for (const s of streamStatus) s(kind === null ? 'live' : 'reconnecting');
    },
    shell: (o) =>
      answer(
        'shell',
        () => {
          const waiting = approvals.filter((a) => a.expiresAt > now());
          // A Personal workspace is one person's: every held call in it is their own.
          const own = personal ? waiting : waiting.filter((a) => a.own === true);
          return { enrolCommand: personal ? null : 'openmoat cloud enrol acme-labs', approvalsWaiting: waiting.length, approvalsOwn: own.length, inbox: inboxItems().length };
        },
        o,
      ),
    // The sample's person is Maya R., the Owner: her own machine, and the setup an Owner sees.
    overview: (o) =>
      answer(
        'overview',
        (): Overview => {
          const enrolled = machines.filter((m) => m.status !== 'revoked');
          const own = enrolled.find((m) => m.person === MY_TEAM[0]) ?? null;
          const counted = own ?? enrolled[0] ?? null;
          // The built-in policy is inferred from enrolment: `openmoat init` applies it first.
          return {
            machine: own === null ? null : { name: own.name, os: own.os, connectedAt: own.lastReportAt, online: own.status !== 'silent' },
            setup: { kind: 'owner', connected: counted?.name ?? null, pending: null, policyApplied: counted !== null, invited: team },
            team: team ? { members: TEAM_MEMBERS, invitations: TEAM_INVITATIONS } : { members: 1, invitations: 0 },
          };
        },
        o,
      ),
    inbox: (o) => answer('inbox', inbox, o),
    findings: (q, o) => answer('findings', () => findingsPage(q.view, q.type), o),
    markReviewed: (marks) =>
      answer('markReviewed', () => {
        // All or nothing: one stale mark refuses the whole request.
        for (const { id, ifVersion } of marks) {
          const change = findingChanges.get(id);
          if (ifVersion !== undefined && ifVersion !== findingVersion(id)) {
            throw new ConsoleDataError('conflict', `finding ${id}`, {
              changedBy: change?.by ?? 'Someone',
              changedAt: change?.at ?? now(),
              version: findingVersion(id),
              id,
            });
          }
        }
        for (const { id } of marks) {
          reviewed.add(id);
          findingChanges.set(id, { version: findingVersion(id) + 1, by: 'You', at: now() });
        }
      }),
    analytics: (q, o) => answer('analytics', () => analytics(q.range), o),
    usage: (q, o) => answer('usage', () => usage(q.range), o),
    machines: (q, o) => answer('machines', () => machinesPage(q), o),
    machine: (id, o) =>
      answer(
        'machine',
        () => {
          const found = machines.find((x) => x.id === id);
          if (!found) throw new ConsoleDataError('not-found', `machine ${id}`);
          const m = withRevoked(found);
          const silent = m.status === 'silent';
          return {
            machine: m,
            lastEventAt: silent ? dayAt(start, 2, '11:58') : m.lastReportAt,
            lastInventoryAt: silent ? dayAt(start, 2, '09:00') : start - 5 * 60_000,
            token: { hint: `om_mach_…${m.name.length.toString(16)}f1`, valid: !revoked.has(m.id) },
            revoked: revoked.get(m.id) ?? null,
            policy: {
              bundle: m.team === null ? null : { name: m.team.name, serial: m.team.serial, accepted: m.team.behind === 0, keyHint: '…Q3vX' },
              lock: m.status === 'lock-drift' ? 'drift' : silent ? null : 'matches',
              localAllows: silent ? null : 2,
            },
            shares: { fullText: m.fullText, groups: ['decisions', 'inventory', 'local_state'], usage: false },
            keyMode: 'cloud-held',
            mcp: mcp
              .filter((s) => s.machines > 0)
              .slice(0, 3)
              .map((s) => ({ server: s.server, pin: s.pin?.definition ?? null, tools: s.pin?.tools ?? null, changed: s.state === 'changed' ? 1 : 0 })),
          };
        },
        o,
      ),
    revokeMachine: (id) =>
      answer('revokeMachine', () => {
        if (!machines.some((x) => x.id === id)) throw new ConsoleDataError('not-found', `machine ${id}`);
        if (!revoked.has(id)) revoked.set(id, { by: 'You', at: now() });
      }),
    fleet: (o) => answer('fleet', fleet, o),
    inventory: (o) => answer('inventory', inventoryPage, o),
    sessions: (q, o) =>
      answer(
        'sessions',
        () => {
          const span = { '24h': 1, '7d': 7, '30d': 30, '90d': 90 }[q.range] * 86_400_000;
          return { items: sessions.filter((s) => s.lastCallAt >= now() - span) };
        },
        o,
      ),
    session: (id, o) =>
      answer(
        'session',
        () => {
          const s = sessions.find((x) => x.id === id);
          if (!s) throw new ConsoleDataError('not-found', `session ${id}`);
          return sessionDetail(s);
        },
        o,
      ),
    // A session's calls a page at a time: the cursor is the index of the next call.
    sessionCalls: (id, q, o) =>
      answer(
        'sessionCalls',
        () => {
          const s = sessions.find((x) => x.id === id);
          if (!s) throw new ConsoleDataError('not-found', `session ${id}`);
          const all = sessionDetail(s).events.filter((e) => matchesCall(e, q.filter));
          const from = q.cursor === null ? 0 : Number(q.cursor);
          const end = from + q.limit;
          return { items: all.slice(from, end), next: end < all.length ? String(end) : null };
        },
        o,
      ),
    decisions: (q, o) =>
      answer(
        'decisions',
        () => {
          const all = decisions.filter((d) => matches(d, q.filter));
          const from = q.cursor === null ? 0 : Number(q.cursor);
          const items = all.slice(from, from + q.limit);
          const next = from + q.limit < all.length ? String(from + q.limit) : null;
          return { items, next };
        },
        o,
      ),
    subscribeDecisions(filter, onDecision, onStatus): Unsubscribe {
      const listener = (d: Decision): void => {
        if (matches(d, filter)) onDecision(d);
      };
      listeners.add(listener);
      if (onStatus !== undefined) {
        streamStatus.add(onStatus);
        if (failure !== null) onStatus('reconnecting');
      }
      ensureStream();
      return () => {
        listeners.delete(listener);
        if (onStatus !== undefined) streamStatus.delete(onStatus);
        if (listeners.size === 0 && timer !== null) {
          clearInterval(timer);
          timer = null;
        }
      };
    },
    liveSummary: (o) =>
      answer(
        'liveSummary',
        () =>
          empty
            ? { today: { allow: 0, defer: 0, review: 0, deny: 0 }, perMinute: 0 }
            : personal
              ? { today: { allow: 380, defer: 29, review: 1, deny: 2 }, perMinute: 6 }
              : { today: { allow: 8610, defer: 412, review: 6, deny: 9 }, perMinute: 41 },
        o,
      ),
    approvals: (o) =>
      answer(
        'approvals',
        () => ({
          waiting: approvals.filter((a) => a.expiresAt > now()),
          answered,
          answeredToday: personal ? answered.length : answered.length + 3,
          expired: (personal || empty ? 0 : 1) + approvals.filter((a) => a.expiresAt <= now()).length,
          telegramMachines: empty ? 0 : personal ? 1 : 3,
        }),
        o,
      ),
    answerApproval: (ans, opts) =>
      answer('answerApproval', (): ApprovalOutcome => {
        const request = `${ans.id}:${ans.digest}:${ans.answer}`;
        return opts ? once(opts.idempotencyKey, request, () => answerOnce(ans)) : answerOnce(ans);
      }),
    policies: (o) => answer('policies', () => policies.current, o),
    addDraftRule: (rule, opts) => answer('addDraftRule', () => once(opts.idempotencyKey, JSON.stringify(rule), () => addDraftRule(rule, opts.ifVersion))),
    mcpServers: (o) => answer('mcpServers', (): McpPage => ({ items: [...mcp], unknownServers: team ? 'hold' : null }), o),
    decideMcpServer: (d, opts) => answer('decideMcpServer', () => once(opts.idempotencyKey, JSON.stringify(d), () => decideMcp(d, opts.ifVersion))),
    promptChecks: (o) => answer('promptChecks', () => ({ status: 'planned' as const }), o),
    secrets: (o) =>
      answer(
        'secrets',
        () =>
          empty
            ? { items: [], machinesUsing: 0, machines: 0, denied: { placeholderEgress: 0, tokenEgress: 0 } }
            : {
                items: personal ? fx.secrets.map((s) => ({ ...s, machines: 1 })) : fx.secrets,
                machinesUsing: personal ? 1 : 11,
                machines: personal ? 1 : TEAM_MACHINES,
                denied: personal ? { placeholderEgress: 0, tokenEgress: 0 } : { placeholderEgress: 2, tokenEgress: 1 },
              },
        o,
      ),
    search: (q, o) => answer('search', () => searchHits(q), o),
    enrolment: (o) => answer('enrolment', enrolment, o),
    machineProtection: (id, o) => answer('machineProtection', () => cloud.protection(id), o),
    approvalSettings: (o) => answer('approvalSettings', cloud.settings, o),
    saveApprovalSettings: (input, opts) => answer('saveApprovalSettings', () => once(opts.idempotencyKey, JSON.stringify(input), () => cloud.saveSettings(input, opts.ifVersion))),
    machineApprovals: (o) => answer('machineApprovals', cloud.machineApprovals, o),
    setMachineApproval: (required, opts) => answer('setMachineApproval', () => once(opts.idempotencyKey, String(required), () => cloud.setRequired(required, opts.ifVersion))),
    decideMachine: (input, opts) => answer('decideMachine', () => once(opts.idempotencyKey, JSON.stringify(input), () => cloud.decideMachine(input.id, input.decision))),
    cases: (q, o) => answer('cases', () => cloud.casesPage(q), o),
    case: (id, o) => answer('case', () => cloud.caseDetail(id), o),
    addCaseNote: (input, opts) => answer('addCaseNote', () => once(opts.idempotencyKey, JSON.stringify(input), () => cloud.addNote(input.id, input.text))),
    resolveCase: (input, opts) => answer('resolveCase', () => once(opts.idempotencyKey, JSON.stringify(input), () => cloud.resolve(input, opts.ifVersion))),
    evidence: (o) => answer('evidence', cloud.evidence, o),
    audit: (o) => answer('audit', cloud.audit, o),
    activity: (q, o) => answer('activity', () => cloud.activity(q), o),
    activityEntry: (id, o) => answer('activityEntry', () => cloud.activityEntry(id), o),
    ciRuns: (o) => answer('ciRuns', cloud.ciRuns, o),
    library: (o) => answer('library', cloud.library, o),
    rollout: (o) => answer('rollout', cloud.rollout, o),
  };
}
