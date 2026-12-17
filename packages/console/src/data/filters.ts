// What each list filter means, written once: the sample data applies these, and each
// page applies them again to whatever an implementation returns, so a `ConsoleData`
// that does not know a newer, optional filter still shows the right rows.

import type { ActivityDay, ActivityEntry, ActivityFilter, CaseFilter, CaseRow, Decision, Machine, MachineFilter, Millis, SessionCallFilter, SessionRisk, SessionRow, ShadowMatch, ToolKind } from './types';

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

/**
 * A deny makes a session High, a review Medium, everything allowed Low: the host's own
 * risk when it sends one (Cloud's comes from the same verdicts until machines send what a
 * session read).
 */
export function riskOf(s: SessionRow): SessionRisk {
  return s.risk ?? (s.verdicts.deny > 0 ? 'high' : s.verdicts.review > 0 ? 'medium' : 'low');
}

/** The Sessions page's views (its tabs, each with its count). */
export type SessionView = 'all' | 'deny' | 'ci' | 'long';
export const SESSION_VIEWS: readonly SessionView[] = ['all', 'deny', 'ci', 'long'];

/** The Sessions page's quick filters (the chips over the table). */
export type SessionChip = 'all' | 'stopped' | 'live' | 'files' | 'mcp';
export const SESSION_CHIPS: readonly SessionChip[] = ['all', 'stopped', 'live', 'files', 'mcp'];

/** The Activity bar's groups of tool kinds, in the board's order. */
export type ActivityGroup = 'shell' | 'read' | 'write' | 'fetch' | 'mcp' | 'other';
export const ACTIVITY_GROUPS: readonly ActivityGroup[] = ['shell', 'read', 'write', 'fetch', 'mcp', 'other'];

const GROUP_OF: Readonly<Record<ToolKind, ActivityGroup>> = {
  shell: 'shell',
  'fs.read': 'read',
  'fs.write': 'write',
  fetch: 'fetch',
  net: 'fetch',
  'web.search': 'fetch',
  mcp: 'mcp',
  'tool.unknown': 'other',
  'env.read': 'other',
  'env.set': 'other',
};

/**
 * A session's calls by Activity group; `null` where the host does not count kinds. Calls
 * with no tool kind (a tool OpenMoat does not govern) are Other.
 */
export function activityOf(s: SessionRow): Readonly<Record<ActivityGroup, number>> | null {
  if (s.kinds === undefined) return null;
  const out: Record<ActivityGroup, number> = { shell: 0, read: 0, write: 0, fetch: 0, mcp: 0, other: 0 };
  let counted = 0;
  for (const [kind, n] of Object.entries(s.kinds) as [ToolKind, number][]) {
    const group = Object.hasOwn(GROUP_OF, kind) ? GROUP_OF[kind] : 'other';
    out[group] += n;
    counted += n;
  }
  out.other += Math.max(0, s.calls - counted);
  return out;
}

export interface SessionFilter {
  readonly view: SessionView;
  readonly chip: SessionChip;
  readonly search: string;
  readonly person: string;
  readonly machine: string;
  readonly agent: string;
  /** A model id, or `none` for sessions whose machine does not report one. */
  readonly model: string;
  readonly risk: SessionRisk | 'all';
}

/** A long session runs over two hours. */
export const LONG_SESSION_MS = 2 * 60 * 60 * 1000;

/** Whether `s` is in `view` (each view's count on its tab). */
export function inView(s: SessionRow, view: SessionView): boolean {
  switch (view) {
    case 'all':
      return true;
    case 'deny':
      return s.verdicts.deny > 0;
    case 'ci':
      return s.ci === true;
    case 'long':
      return s.lastCallAt - s.startedAt > LONG_SESSION_MS;
  }
}

function inChip(s: SessionRow, chip: SessionChip): boolean {
  switch (chip) {
    case 'all':
      return true;
    case 'stopped':
      return s.verdicts.review + s.verdicts.deny > 0;
    case 'live':
      return s.live;
    case 'files':
      return (s.kinds?.['fs.write'] ?? 0) > 0;
    case 'mcp':
      return (s.kinds?.mcp ?? 0) > 0;
  }
}

export function filterSessions(items: readonly SessionRow[], q: SessionFilter): SessionRow[] {
  const all = (v: string): boolean => v === 'all';
  return items.filter(
    (s) =>
      inView(s, q.view) &&
      inChip(s, q.chip) &&
      matches(q.search, [s.agent, s.person ?? '', s.machine, s.model ?? '', ...(s.rules ?? [])]) &&
      (all(q.person) || s.person === q.person) &&
      (all(q.machine) || s.machine === q.machine) &&
      (all(q.agent) || s.agent === q.agent) &&
      (all(q.model) || (q.model === 'none' ? s.model === null : s.model === q.model)) &&
      (q.risk === 'all' || riskOf(s) === q.risk),
  );
}

/**
 * The strongest shadow match on a call that would have held or denied it (a deny before a
 * hold); `null` when no shadow rule would have stopped it.
 */
export function watchedBy(e: Decision): ShadowMatch | null {
  const stopping = (e.shadow ?? []).filter((m) => m.would === 'deny' || m.would === 'review');
  return stopping.find((m) => m.would === 'deny') ?? stopping[0] ?? null;
}

/** Whether a session's call is one `f` picks (`ConsoleData.sessionCalls`). */
export function matchesCall(e: Decision, f: SessionCallFilter): boolean {
  return (
    (f.verdicts === undefined || f.verdicts.includes(e.verdict)) &&
    (f.kind === undefined || e.toolKind === f.kind) &&
    (f.rule === undefined || e.rules.includes(f.rule)) &&
    (f.watching !== true || watchedBy(e) !== null)
  );
}
