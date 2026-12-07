// The sample data generator's invariants, for any seed and start time: metadata only
// unless a machine sends full text, well-formed ids and digests, counts that add up, and
// protocol v1.1's rules: taint steps are rule ids and kinds, usage not reported is
// `null`, never zero.
import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import { createSampleData } from '../src';
import type { Decision, SampleScenario, TokenCounts } from '../src';
import { inboxPriority } from '../src/lib/priority';

const HEX64 = /^[0-9a-f]{64}$/;
const HEX32 = /^[0-9a-f]{32}$/;
const RULE_ID = /^[a-z0-9][a-z0-9_.:-]{0,199}$/;
const scenarios: readonly SampleScenario[] = ['team', 'personal', 'empty'];

function checkDecision(d: Decision): void {
  expect(d.rules.length).toBeGreaterThan(0);
  expect(['allow', 'defer', 'review', 'deny']).toContain(d.verdict);
  if (d.call.shown === 'hash') {
    expect(d.call.hash).toMatch(HEX64);
    // metadata only: no tool name, which comes with full text
    expect(d.tool).toBeUndefined();
  } else {
    expect(d.call.text.length).toBeGreaterThan(0);
  }
}

function checkTokens(t: TokenCounts): void {
  for (const n of [t.input, t.output, t.cached, t.reasoning]) if (n !== null) expect(n).toBeGreaterThan(0);
}

describe('createSampleData', () => {
  it('holds its invariants for every seed, start time and scenario', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.integer({ min: 0, max: 2 ** 31 - 1 }),
        fc.integer({ min: Date.UTC(2024, 0, 1), max: Date.UTC(2030, 0, 1) }),
        fc.constantFrom(...scenarios),
        async (seed, start, scenario) => {
          const data = createSampleData({ seed, start, scenario, latency: 0, clock: 'fixed', streamEvery: 0 });
          const analytics = await data.analytics({ range: '7d' });
          expect(analytics.days.reduce((n, d) => n + d.deny, 0)).toBe(analytics.denied);
          expect(analytics.days.reduce((n, d) => n + d.review, 0)).toBe(analytics.held);
          for (const r of analytics.rules) {
            for (const by of ['agent', 'person', 'model', 'repository'] as const) {
              expect(Object.values(r.by[by]).reduce((n, x) => n + x, 0)).toBe(r.hits);
            }
          }
          const page = await data.decisions({ filter: {}, cursor: null, limit: 1000 });
          page.items.forEach(checkDecision);
          for (let i = 1; i < page.items.length; i += 1) {
            expect(page.items[i - 1]?.at ?? 0).toBeGreaterThanOrEqual(page.items[i]?.at ?? 0);
          }
          const approvals = await data.approvals();
          for (const a of approvals.waiting) {
            expect(a.id).toMatch(HEX32);
            expect(a.digest).toMatch(HEX64);
            expect(a.expiresAt).toBeGreaterThan(a.createdAt);
            expect(a.approvers.given.length).toBeLessThan(a.approvers.required);
          }
          const inbox = await data.inbox();
          // Highest priority first, as the console ranks it (a change that lowers security is P1).
          const order = { p1: 0, p2: 1, p3: 2 };
          const rank = (i: number): number => {
            const item = inbox.items[i];
            return item === undefined ? 0 : order[inboxPriority(item)];
          };
          for (let i = 1; i < inbox.items.length; i += 1) {
            expect(rank(i - 1)).toBeLessThanOrEqual(rank(i));
          }
          const calls = inbox.items.flatMap((i) => (i.kind === 'approvals' ? i.calls : []));
          expect(calls.map((c) => c.id).sort()).toEqual(approvals.waiting.map((a) => a.id).sort());
          const sessions = await data.sessions({ range: '30d' });
          for (const s of sessions.items) {
            expect(s.id).toMatch(HEX64);
            expect(s.lastCallAt).toBeGreaterThanOrEqual(s.startedAt);
            const v = s.verdicts;
            expect(v.allow + v.defer + v.review + v.deny).toBe(s.calls);
            const detail = await data.session(s.id);
            detail.events.forEach(checkDecision);
            expect(detail.timeline.reduce((n, b) => n + b.allow + b.review + b.deny, 0)).toBe(s.calls);
            for (const l of detail.taint ?? []) {
              expect(l.rule).toMatch(RULE_ID);
              if (l.link === 'source') expect(['secret_read', 'untrusted_content', 'injected_input']).toContain(l.taint);
            }
            for (const h of detail.files.hashes) expect(h).toMatch(HEX64);
            if (detail.usage) checkTokens(detail.usage);
            // Usage comes only with the usage group, which also names the model.
            if (s.model === null) expect(detail.usage).toBeNull();
          }
          const usage = await data.usage({ range: '7d' });
          checkTokens(usage.totals);
          for (const rows of Object.values(usage.by)) for (const r of rows) checkTokens(r);
          for (const a of usage.agents) {
            const row = usage.by.agent.find((r) => r.name === a.agent);
            if (row && !a.tokens) expect([row.input, row.output, row.cached, row.reasoning]).toEqual([null, null, null, null]);
          }
          const mcp = await data.mcpServers();
          for (const s of mcp.items) {
            expect(s.server.id).toMatch(HEX64);
            if (s.pin) expect(s.pin.definition).toMatch(HEX64);
          }
          const findings = await data.findings({ view: 'all', type: 'all' });
          expect(findings.counts.all).toBeGreaterThanOrEqual(findings.items.length);
          for (const f of findings.items) {
            checkDecision(f.decision);
            // a finding is a call that was stopped: never an allow
            expect(['review', 'deny']).toContain(f.decision.verdict);
          }
          const secrets = await data.secrets();
          for (const s of secrets.items) expect(s.placeholder).toContain('placeholder');
          expect(await data.promptChecks()).toEqual({ status: 'planned' });
        },
      ),
      { numRuns: 25 },
    );
  });

  it('is deterministic: one seed, one data set', async () => {
    const a = createSampleData({ seed: 7, latency: 0, clock: 'fixed', streamEvery: 0 });
    const b = createSampleData({ seed: 7, latency: 0, clock: 'fixed', streamEvery: 0 });
    expect(await a.approvals()).toEqual(await b.approvals());
    expect(await a.decisions({ filter: {}, cursor: null, limit: 50 })).toEqual(await b.decisions({ filter: {}, cursor: null, limit: 50 }));
    expect(await a.inbox()).toEqual(await b.inbox());
  });

  it('fails every request while told to, with the kind it was given', async () => {
    const data = createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 });
    data.failWith('offline');
    await expect(data.inbox()).rejects.toMatchObject({ kind: 'offline' });
    data.failWith(null);
    await expect(data.inbox()).resolves.toBeTruthy();
  });

  it('refuses an answer whose digest is not the held call’s', async () => {
    const data = createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 });
    const [first] = (await data.approvals()).waiting;
    if (!first) throw new Error('the team sample has held calls');
    const outcome = await data.answerApproval({ id: first.id, digest: '0'.repeat(64), answer: 'approve' });
    expect(outcome).toMatchObject({ status: 'refused', reason: 'digest-mismatch' });
  });

  it('refuses a draft rule or an MCP decision sent against an old version, and answers a repeated key once', async () => {
    const data = createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 });
    const draft = (await data.policies()).draft;
    if (!draft) throw new Error('the team sample has a draft');
    const rule = { name: 'No paste sites', category: 'data-leaving', match: { kind: 'host', patterns: ['*.paste.example'] }, effect: 'deny', why: 'Code stays private.', shadow: true } as const;
    await expect(data.addDraftRule(rule, { ifVersion: draft.version - 1, idempotencyKey: 'k0' })).rejects.toMatchObject({ kind: 'conflict' });
    const first = await data.addDraftRule(rule, { ifVersion: draft.version, idempotencyKey: 'k1' });
    expect(await data.addDraftRule(rule, { ifVersion: draft.version, idempotencyKey: 'k1' })).toEqual(first);
    const after = await data.policies();
    expect(after.deny.filter((r) => r.title === 'No paste sites')).toHaveLength(1);
    expect(after.deny.find((r) => r.title === 'No paste sites')?.shadow).toBe(true);

    const server = (await data.mcpServers()).items.find((s) => s.team?.decision === 'pending');
    if (!server?.team) throw new Error('the team sample has a pending server');
    await expect(data.decideMcpServer({ server: server.server.id, decision: 'block' }, { ifVersion: server.team.version + 5, idempotencyKey: 'm0' })).rejects.toMatchObject({ kind: 'conflict' });
  });
});
