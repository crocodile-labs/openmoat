// What each list filter means, written once: the sample data applies these, and each
// page applies them again to whatever an implementation returns, so a `ConsoleData`
// that does not know a newer, optional filter still shows the right rows.

import type { ActivityDay, ActivityEntry, ActivityFilter, CaseFilter, CaseRow, Machine, MachineFilter, Millis, SessionRow, Verdict } from './types';

const DAY = 24 * 60 * 60 * 1000;

/** Whether a free-text search matches any of the fields (case-insensitive; empty matches all). */
function matches(search: string, fields: readonly string[]): boolean {
  const n = search.trim().toLowerCase();
  return n === '' || fields.some((f) => f.toLowerCase().includes(n));
}

/** The distinct values, sorted, for a filter's choices. */
export function distinct(values: Iterable<string>): string[] {
  return [...new Set(values)].sort((a, b) => a.localeCompare(b));
}

export function filterMachines(items: readonly Machine[], q: MachineFilter): Machine[] {
  return items.filter(
    (m) =>
      matches(q.search, [m.name, m.person, m.os]) &&
      (q.protection === 'all' || m.protection === q.protection) &&
      (q.status === undefined || q.status === 'all' || m.status === q.status) &&
      (q.kind === undefined || q.kind === 'all' || (m.kind ?? 'workstation') === q.kind) &&
      (q.os === undefined || q.os === 'all' || m.os === q.os),
  );
}

export function filterCases(items: readonly CaseRow[], q: CaseFilter): CaseRow[] {
  return items.filter(
    (c) =>
      (q.status === 'all' || (q.status === 'open' ? c.status !== 'resolved' : c.status === q.status)) &&
      (q.owner === undefined || q.owner === 'all' || c.owner === q.owner) &&
      (q.severity === undefined || q.severity === 'all' || c.severity === q.severity) &&
      (q.rule === undefined || q.rule === 'all' || c.rule === q.rule),
  );
}

/** Who an entry names in the Person filter: the person, or `system` or `break-glass`. */
export function actorKey(e: ActivityEntry): string {
  return e.actor.kind === 'person' ? e.actor.name : e.actor.kind;
}

/** The earliest time a day filter keeps, read against `now`'s local day. */
export function dayStart(day: ActivityDay, now: Millis): Millis {
  if (day === 'all') return -Infinity;
  const d = new Date(now);
  d.setHours(0, 0, 0, 0);
  const back = day === 'today' ? 0 : day === '7d' ? 6 : 29;
  return d.getTime() - back * DAY;
}

export function filterActivity(items: readonly ActivityEntry[], q: ActivityFilter, now: Millis): ActivityEntry[] {
  const from = dayStart(q.day ?? 'all', now);
  return items.filter(
    (e) =>
      matches(q.search, [e.action, e.target, actorKey(e)]) &&
      (q.person === undefined || q.person === 'all' || actorKey(e) === q.person) &&
      (q.action === undefined || q.action === 'all' || e.action === q.action) &&
      e.at >= from,
  );
}

// ---- sessions: the list is one range's sessions, filtered on the page ----

export type SessionRisk = 'high' | 'medium' | 'low';

/** A deny makes a session High, a review Medium, everything allowed Low. */
export function riskOf(s: SessionRow): SessionRisk {
  return s.verdicts.deny > 0 ? 'high' : s.verdicts.review > 0 ? 'medium' : 'low';
}

/** A saved view of the Sessions page: a built-in one or the filters a person saved. */
export type SessionView = 'all' | 'deny' | 'ci' | 'team' | 'long';

export interface SessionFilter {
  readonly view: SessionView;
  readonly search: string;
  readonly person: string;
  readonly machine: string;
  readonly agent: string;
  /** A model id, or `none` for sessions whose machine does not report one. */
  readonly model: string;
  /** Sessions with at least one call of this verdict. */
  readonly verdict: Verdict | 'all';
  readonly rule: string;
  readonly risk: SessionRisk | 'all';
}

const TWO_HOURS = 2 * 60 * 60 * 1000;

export function filterSessions(items: readonly SessionRow[], q: SessionFilter, myTeam: readonly string[] | null | undefined): SessionRow[] {
  const all = (v: string): boolean => v === 'all';
  return items.filter(
    (s) =>
      (q.view !== 'deny' || s.verdicts.deny > 0) &&
      (q.view !== 'ci' || s.person === 'CI') &&
      (q.view !== 'long' || s.lastCallAt - s.startedAt > TWO_HOURS) &&
      (q.view !== 'team' || (myTeam ?? []).includes(s.person)) &&
      matches(q.search, [s.agent, s.person, s.machine, s.model ?? '', ...(s.rules ?? [])]) &&
      (all(q.person) || s.person === q.person) &&
      (all(q.machine) || s.machine === q.machine) &&
      (all(q.agent) || s.agent === q.agent) &&
      (all(q.model) || (q.model === 'none' ? s.model === null : s.model === q.model)) &&
      (q.verdict === 'all' || s.verdicts[q.verdict] > 0) &&
      (all(q.rule) || (s.rules ?? []).includes(q.rule)) &&
      (q.risk === 'all' || riskOf(s) === q.risk),
  );
}
