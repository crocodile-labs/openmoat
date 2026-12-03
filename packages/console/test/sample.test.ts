// The sample data generator's invariants, for any seed and start time: metadata only
// unless a machine sends full text, well-formed ids and digests, counts that add up.
import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import { createSampleData } from '../src';
import type { Decision, SampleScenario } from '../src';

const HEX64 = /^[0-9a-f]{64}$/;
const HEX32 = /^[0-9a-f]{32}$/;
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

describe('createSampleData', () => {
  it('holds its invariants for every seed, start time and scenario', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.integer({ min: 0, max: 2 ** 31 - 1 }),
        fc.integer({ min: Date.UTC(2024, 0, 1), max: Date.UTC(2030, 0, 1) }),
        fc.constantFrom(...scenarios),
        async (seed, start, scenario) => {
          const data = createSampleData({ seed, start, scenario, latency: 0, clock: 'fixed', streamEvery: 0 });
          const overview = await data.overview({ range: '7d' });
          if (overview.days.length > 0) {
            expect(overview.days.reduce((n, d) => n + d.deny, 0)).toBe(overview.denied);
            expect(overview.days.reduce((n, d) => n + d.review, 0)).toBe(overview.held);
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
          const sessions = await data.sessions({ view: 'all' });
          for (const s of sessions.items) {
            expect(s.lastCallAt).toBeGreaterThanOrEqual(s.startedAt);
            const detail = await data.session(s.id);
            const v = detail.verdicts;
            expect(v.allow + v.defer + v.review + v.deny).toBe(s.calls);
            detail.events.forEach(checkDecision);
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
  });

  it('fails every request while told to, with the kind it was given', async () => {
    const data = createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 });
    data.failWith('offline');
    await expect(data.overview({ range: '7d' })).rejects.toMatchObject({ kind: 'offline' });
    data.failWith(null);
    await expect(data.overview({ range: '7d' })).resolves.toBeTruthy();
  });

  it('refuses an answer whose digest is not the held call’s', async () => {
    const data = createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 });
    const [first] = (await data.approvals()).waiting;
    if (!first) throw new Error('the team sample has held calls');
    const outcome = await data.answerApproval({ id: first.id, digest: '0'.repeat(64), answer: 'approve' });
    expect(outcome).toMatchObject({ status: 'refused', reason: 'digest-mismatch' });
  });
});
