// An in-memory ConsoleData for development, tests and the gallery. Deterministic: the
// same seed and start time give the same data. It waits a realistic, seeded delay before
// each answer and can be told to fail, so every screen's loading and error states can be
// seen. Metadata only, except the calls the boards show from full-text machines.

import { ConsoleDataError } from '../ConsoleData';
import type { ConsoleData, ConsoleDataErrorKind, RequestOptions, Unsubscribe } from '../ConsoleData';
import type {
  AgentsPage,
  Analytics,
  ApprovalAnswer,
  ApprovalOutcome,
  Decision,
  DecisionFilter,
  Enrolment,
  FindingsPage,
  Machine,
  MachinesPage,
  Overview,
  Range,
  SearchHit,
  SessionsPage,
  Verdict,
} from '../types';
import { STREAM_TEMPLATES, TOOL_KINDS, buildFixtures, dayAt } from './fixtures';
import { createRandom } from './random';

/** Which organisation the sample shows. */
export type SampleScenario = 'team' | 'personal' | 'empty';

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
}

export interface SampleData extends ConsoleData {
  /** The sample's clock: pass it to `ConsoleApp` as `clock`. */
  now(): number;
  /** Makes every request fail with `kind`, or work again with `null`. */
  failWith(kind: ConsoleDataErrorKind | null): void;
}

export const SAMPLE_START = new Date(2026, 11, 2, 14, 9, 20).getTime();

type Method = Exclude<keyof ConsoleData, 'subscribeDecisions'>;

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
  const personal = scenario === 'personal';
  const empty = scenario === 'empty';
  const mine = (machine: string): boolean => !personal || machine === 'maya-mbp';
  const machines = empty ? [] : fx.machines.filter((m) => mine(m.name));
  const agents = empty ? [] : fx.agents.filter((a) => mine(a.machine));
  const decisions = empty ? [] : fx.decisions.filter((d) => mine(d.machine));
  const findings = empty ? [] : fx.findings.filter((f) => mine(f.decision.machine));
  const sessions = empty ? [] : fx.sessions.filter((s) => mine(s.machine));
  const approvals = empty || personal ? [] : [...fx.approvals];
  const answered = empty ? [] : [...fx.answered];
  const reviewed = new Set<string>();
  /** Each finding's version (1 until it changes) and who changed it last. */
  const findingChanges = new Map<string, { readonly version: number; readonly by: string; readonly at: number }>();
  const findingVersion = (id: string): number => findingChanges.get(id)?.version ?? 1;
  /** The first outcome per idempotency key, and the request it answered. */
  const answersByKey = new Map<string, { readonly request: string; readonly outcome: ApprovalOutcome }>();
  const revoked = new Set<string>();
  const withRevoked = (m: Machine): Machine => (revoked.has(m.id) ? { ...m, status: 'revoked' } : m);
  const listeners = new Set<(d: Decision) => void>();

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

  const counts = <K extends string>(list: readonly K[]): Record<Verdict, number> => {
    const out: Record<Verdict, number> = { allow: 0, defer: 0, review: 0, deny: 0 };
    for (const v of list) if (v in out) out[v as Verdict] += 1;
    return out;
  };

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

  function overview(range: Range): Overview {
    const t = now();
    const days = [
      [6120, 4, 9],
      [7340, 6, 12],
      [9389, 9, 14],
      [1210, 0, 1],
      [880, 1, 0],
      [8810, 8, 13],
      [7900, 9, 12],
    ].map(([allow = 0, review = 0, deny = 0], i) => ({ start: dayAt(start, 7 - i, '00:00'), allow, review, deny }));
    if (empty) {
      return {
        workspace: 'team',
        range,
        setup: { machines: 0, installedOn: 'maya-mbp', firstMachine: null, firstDecisionAt: null, joined: 0, slackConnected: false },
        decisions: 0, denied: 0, held: 0, waiting: 0, machines: 0, machinesReportedToday: 0, p95Ms: null,
        days: [], attention: { deniedToday: 0, held: 0, offPolicy: 0, silent: 0 },
        top: { rules: [], agents: [], machines: [], tools: [] }, latest: [], agents: [],
      };
    }
    if (personal) {
      const latest: Decision[] = (
        [
          ['14:09', 'deny', 'Bash', 'cat ~/.ssh/id_rsa', 'secrets-paths'],
          ['14:06', 'review', 'Bash', 'pip install reqeusts', 'package-near-miss'],
          ['14:04', 'allow', 'Bash', 'cargo test', 'dev-shell'],
        ] as const
      ).map(([hm, verdict, tool, text, rule], i) => ({
        id: `ev_personal_${i}`,
        at: dayAt(t, 0, hm),
        machine: 'maya-mbp',
        agent: 'Claude Code',
        toolKind: TOOL_KINDS[tool] ?? 'tool.unknown',
        tool,
        call: { shown: 'text', text },
        verdict,
        rules: [rule],
        session: '4f2a91c0-5d1b-4c8e-a7f3-0b6e2d9c7c1e',
        checkMs: 1.2,
      }));
      return {
        workspace: 'personal',
        range,
        setup: { machines: 1, installedOn: 'maya-mbp', firstMachine: { name: 'maya-mbp', at: dayAt(t, 0, '14:02') }, firstDecisionAt: dayAt(t, 0, '14:04'), joined: null, slackConnected: false },
        decisions: 412, denied: 2, held: 1, waiting: 0, machines: 1, machinesReportedToday: 1, p95Ms: 2.8,
        days: [], attention: { deniedToday: 2, held: 0, offPolicy: 0, silent: 0 },
        top: { rules: [], agents: [], machines: [], tools: [] },
        latest,
        agents: [
          { name: 'Claude Code', protection: 'hook-and-os-sandbox' },
          { name: 'Codex', protection: 'hook-and-os-sandbox' },
          { name: 'Cursor', protection: 'hook-and-os-sandbox' },
        ],
      };
    }
    return {
      workspace: 'team',
      range,
      setup: { machines: 16, installedOn: 'maya-mbp', firstMachine: { name: 'maya-mbp', at: dayAt(start, 1, '13:58') }, firstDecisionAt: dayAt(start, 1, '14:04'), joined: 13, slackConnected: false },
      decisions: 48210, denied: 61, held: 37, waiting: approvals.length, machines: 16, machinesReportedToday: 15, p95Ms: 3.1,
      days,
      attention: { deniedToday: 9, held: approvals.length, offPolicy: 3, silent: 1 },
      top: {
        rules: [
          { name: 'secrets-paths', count: 24, verdict: 'deny' },
          { name: 'package-near-miss', count: 14, verdict: 'review' },
          { name: 'injected-input', count: 11, verdict: 'review' },
          { name: 'pipe-to-shell', count: 9, verdict: 'deny' },
        ],
        agents: [{ name: 'Claude Code', count: 29804 }, { name: 'Codex', count: 9112 }, { name: 'Cursor', count: 6450 }, { name: 'Gemini CLI', count: 2844 }],
        machines: [{ name: 'maya-mbp', count: 8920 }, { name: 'ci-runner-2', count: 7511 }, { name: 'dev-linux-04', count: 6032 }, { name: 'lena-air', count: 4870 }],
        tools: [{ name: 'Bash', count: 21406 }, { name: 'Edit', count: 12113 }, { name: 'Read', count: 9870 }, { name: 'mcp__github__*', count: 1204 }],
      },
      latest: decisions.slice(0, 3),
      agents: [],
    };
  }

  function analytics(): Analytics {
    if (empty) {
      return { range: '7d', byAgent: [], attention: { denied: 0, held: 0, decoys: 0, hookNotLoaded: 0 }, top: { agents: [], rules: [], repositories: [], tools: [] }, fullTextMachines: 0 };
    }
    const byAgent = [
      { name: 'Claude Code', count: 29804 }, { name: 'Codex', count: 9112 }, { name: 'Cursor', count: 6450 },
      { name: 'Gemini CLI', count: 2844 }, { name: 'Copilot CLI', count: 1630 }, { name: 'OpenClaw', count: 412 },
    ];
    return {
      range: '7d',
      byAgent,
      attention: { denied: 61, held: 37, decoys: 1, hookNotLoaded: 2 },
      top: {
        agents: byAgent.slice(0, 5),
        rules: [
          { name: 'dev-shell', count: 18220, verdict: 'allow' },
          { name: 'project-fs', count: 14905, verdict: 'allow' },
          { name: 'secrets-paths', count: 24, verdict: 'deny' },
          { name: 'package-near-miss', count: 14, verdict: 'review' },
          { name: 'injected-input', count: 11, verdict: 'review' },
        ],
        repositories: [
          { name: 'acme/shop-web', count: 5984 }, { name: 'acme/payments-api', count: 2045 }, { name: 'acme/infra', count: 811 },
          { name: 'acme/docs', count: 402 }, { name: 'acme/mobile', count: 198 },
        ],
        tools: [
          { name: 'Bash', count: 21406 }, { name: 'Edit', count: 12113 }, { name: 'Read', count: 9870 },
          { name: 'WebFetch', count: 1591 }, { name: 'mcp__github__*', count: 1204 },
        ],
      },
      fullTextMachines: machines.filter((m) => m.fullText).length,
    };
  }

  function findingsPage(view: string, type: string): FindingsPage {
    const status = (id: string, s: string): string => (reviewed.has(id) ? 'reviewed' : s);
    const needs = (id: string, s: string): boolean => ['open', 'waiting'].includes(status(id, s));
    const all = findings.map((f) => ({ ...f, status: status(f.id, f.status) as typeof f.status, version: findingVersion(f.id) }));
    const items = all.filter(
      (f) => (type === 'all' || f.type === type) && (view === 'all' || (view === 'needs-review') === needs(f.id, f.status)),
    );
    const needsReview = all.filter((f) => needs(f.id, f.status)).length;
    const extra = personal ? 0 : 14;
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

  function machinesPage(search: string, protection: string): MachinesPage {
    const q = search.trim().toLowerCase();
    const items = machines.map(withRevoked).filter(
      (m) =>
        (protection === 'all' || m.protection === protection) &&
        (q === '' || m.name.includes(q) || m.person.toLowerCase().includes(q)),
    );
    const team = scenario === 'team';
    return {
      items,
      counts: {
        total: team ? 18 : machines.length,
        reporting: (team ? 15 : machines.filter((m) => m.status !== 'silent').length) - revoked.size,
        silent: machines.filter((m) => m.status === 'silent').length,
        offPolicy: machines.filter((m) => m.team === null || m.team.behind > 0).length,
        revoked: (team ? 2 : 0) + revoked.size,
      },
    };
  }

  function agentsPage(view: string): AgentsPage {
    const items = agents.filter((a) => {
      if (view === 'needs-fix') return a.fix !== null;
      if (view === 'advisories') return a.fix?.includes('advisories') ?? false;
      if (view === 'foreign-hooks') return false;
      return true;
    });
    const team = scenario === 'team';
    return {
      items,
      counts: {
        agents: team ? 31 : agents.length,
        needsFix: agents.filter((a) => a.fix !== null).length,
        foreignHooks: team ? 3 : 0,
        advisories: agents.filter((a) => a.fix?.includes('advisories')).length,
      },
      machines: team ? 16 : machines.length,
      latestInventoryAt: empty ? null : start - 5 * 60_000,
    };
  }

  function sessionsPage(view: string): SessionsPage {
    const items = sessions.filter((s) => {
      if (view === 'active') return s.live;
      if (view === 'stopped') return s.denied + s.held > 0;
      if (view === 'tainted') return s.taint !== 'clean';
      return true;
    });
    const team = scenario === 'team';
    return {
      items,
      counts: {
        active: team ? 9 : sessions.filter((s) => s.live).length,
        untrusted: sessions.filter((s) => s.taint === 'untrusted').length,
        private: sessions.filter((s) => s.taint.startsWith('private')).length,
        week: team ? 212 : sessions.length,
        machines: team ? 16 : machines.length,
      },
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
    for (const r of [...fx.policies.deny, ...fx.policies.review]) if (!empty && (r.id.includes(q) || r.title.toLowerCase().includes(q))) hits.push({ kind: 'rule', title: r.title, detail: r.id, to: 'policies' });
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
      command: 'openmoat cloud enrol acme-labs && openmoat doctor --accept',
      waitingFor: 'maya-mbp',
      connected: connected ? { machine: 'maya-mbp', agents: ['Claude Code', 'Codex', 'Cursor'] } : null,
      first,
    };
  }

  let timer: ReturnType<typeof setInterval> | null = null;
  function ensureStream(): void {
    if (timer !== null || streamEvery <= 0 || machines.length === 0) return;
    timer = setInterval(() => {
      const live = machines.filter((m) => m.status !== 'silent');
      const m = live[rnd.int(0, live.length - 1)];
      if (!m) return;
      const agent = m.agents[rnd.int(0, m.agents.length - 1)]?.name ?? 'Claude Code';
      const tpl = rnd.pick(STREAM_TEMPLATES);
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
      failure = kind;
    },
    shell: (o) =>
      answer('shell', () => ({ enrolCommand: personal ? null : 'openmoat cloud enrol acme-labs', approvalsWaiting: approvals.length }), o),
    overview: (q, o) => answer('overview', () => overview(q.range), o),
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
    analytics: (_q, o) => answer('analytics', analytics, o),
    machines: (q, o) => answer('machines', () => machinesPage(q.search, q.protection), o),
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
            lastEventAt: silent ? dayAt(start, 1, '11:58') : m.lastReportAt,
            lastInventoryAt: silent ? dayAt(start, 1, '09:00') : start - 5 * 60_000,
            token: { hint: `om_mach_…${m.name.length.toString(16)}f1`, valid: !revoked.has(m.id) },
          };
        },
        o,
      ),
    revokeMachine: (id) =>
      answer('revokeMachine', () => {
        if (!machines.some((x) => x.id === id)) throw new ConsoleDataError('not-found', `machine ${id}`);
        revoked.add(id);
      }),
    agents: (q, o) => answer('agents', () => agentsPage(q.view), o),
    sessions: (q, o) => answer('sessions', () => sessionsPage(q.view), o),
    session: (id, o) =>
      answer(
        'session',
        () => {
          const s = sessions.find((x) => x.id === id);
          if (!s) throw new ConsoleDataError('not-found', `session ${id}`);
          const events = fx.sessionEvents.get(id) ?? decisions.filter((d) => d.machine === s.machine && d.agent === s.agent);
          const seen = counts(events.map((e) => e.verdict));
          // Calls not in the sample's event list were allowed; the stopped ones are all listed.
          const verdicts = { ...seen, allow: Math.max(0, s.calls - seen.defer - seen.review - seen.deny) };
          return {
            session: s,
            agentVersion: agents.find((a) => a.machine === s.machine && a.agent === s.agent)?.version ?? '',
            protection: machines.find((m) => m.name === s.machine)?.protection ?? 'none',
            policy: 'default v1 + acme v14',
            counts: { files: 23, network: 6, mcp: 12, approvals: s.held },
            verdicts,
            events,
            taint: fx.sessionTaint.get(id) ?? [],
          };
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
    subscribeDecisions(filter, onDecision): Unsubscribe {
      const listener = (d: Decision): void => {
        if (matches(d, filter)) onDecision(d);
      };
      listeners.add(listener);
      ensureStream();
      return () => {
        listeners.delete(listener);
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
        const first = opts ? answersByKey.get(opts.idempotencyKey) : undefined;
        if (first) {
          if (first.request !== request) throw new ConsoleDataError('server', 'idempotency key reused for a different answer');
          return first.outcome;
        }
        const outcome = answerOnce(ans);
        if (opts) answersByKey.set(opts.idempotencyKey, { request, outcome });
        return outcome;
      }),
    policies: (o) =>
      answer('policies', () => (empty ? { bundle: null, draft: null, deny: [], review: [] } : personal ? { ...fx.policies, bundle: null, draft: null } : fx.policies), o),
    mcpServers: (o) =>
      answer(
        'mcpServers',
        () => {
          const items = empty ? [] : personal ? fx.mcp.slice(0, 2) : fx.mcp;
          return {
            items,
            counts:
              scenario === 'team'
                ? { servers: 9, machines: 14, gateway: 6, held: 2, outside: 3 }
                : {
                    servers: items.length,
                    machines: machines.length,
                    gateway: items.filter((s) => s.gateway !== 'none').length,
                    held: items.filter((s) => s.status.kind === 'held' || s.status.kind === 'changed').length,
                    outside: items.filter((s) => s.gateway === 'none').length,
                  },
          };
        },
        o,
      ),
    secrets: (o) =>
      answer(
        'secrets',
        () =>
          empty
            ? { items: [], machinesUsing: 0, machines: 0, denied: { placeholderEgress: 0, tokenEgress: 0 } }
            : {
                items: personal ? fx.secrets.map((s) => ({ ...s, machines: 1 })) : fx.secrets,
                machinesUsing: personal ? 1 : 11,
                machines: personal ? 1 : 16,
                denied: personal ? { placeholderEgress: 0, tokenEgress: 0 } : { placeholderEgress: 2, tokenEgress: 1 },
              },
        o,
      ),
    search: (q, o) => answer('search', () => searchHits(q), o),
    enrolment: (o) => answer('enrolment', enrolment, o),
  };
}
