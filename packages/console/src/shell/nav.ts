// The sidebar: five sections and their rows, in the Final design's order (F-0-1, Inbox
// first), and the rules that decide which rows show and which sections start open.
//
// Which rows show is never written per workspace. It follows from where the console runs
// and what the host says about the workspace:
// - `availability`: `everywhere` rows show in the local console too; `cloud` rows only
//   in Cloud; `team` rows only in a Cloud team workspace (a Personal workspace hides
//   them, it does not grey them out);
// - `capability`: the row shows only while that capability is on (Cases, Policy rollout);
// - `plan`: a row above the workspace's plan keeps its place with a small plan tag, and
//   its page shows the upgrade state;
// - the host's `hidden` ids: rows the person's role cannot use.
// A host adds its own rows with `extraNav`.

import type { ConsoleCapabilities, ConsoleMode } from '../lib/config';
import { ICON } from './icons';
import { shell } from './messages';

export type NavSectionId = 'home' | 'observe' | 'control' | 'identity' | 'settings';

/** Where a row shows: the local console too, Cloud only, or Cloud team workspaces only. */
export type NavAvailability = 'everywhere' | 'cloud' | 'team';

/** OpenMoat Cloud's plans, lowest first. */
export const PLANS = ['Personal', 'Teams', 'Business', 'Enterprise'] as const;
export type PlanName = (typeof PLANS)[number];

export interface NavEntry {
  readonly id: string;
  readonly label: string;
  /** The console path, relative to where the console is mounted ("" is the Inbox). */
  readonly path: string;
  /** An SVG path in a 24×24 box, drawn with the current colour. */
  readonly icon: string;
  readonly availability?: NavAvailability;
  /** Drawn indented under the entry before it (Usage under Analytics), and only while either is the page. */
  readonly sub?: boolean;
  /** The lowest plan the page works on. */
  readonly plan?: PlanName;
  /** Shown only while this capability is on. */
  readonly capability?: keyof ConsoleCapabilities;
  /** Set by `navFor`: the plan to show as a tag, when the workspace's plan is below `plan`. */
  readonly planTag?: PlanName;
  /** The host's permission the page needs, named in its "no access" state. */
  readonly permission?: string;
}

/**
 * The pages that have no nav row of their own, with what they need: Approval settings
 * (under Approvals) and CI runs (from Analytics). A host hides one with `hiddenNav`, as
 * it hides a row; a deep link then shows "no access".
 */
export const PAGES: readonly NavEntry[] = [
  { id: 'approval-settings', label: shell.nav.approvalSettings, path: 'approvals/settings', icon: '', availability: 'team', capability: 'approvalSettings', permission: 'org.settings.manage' },
  { id: 'ci-runs', label: shell.nav.ciRuns, path: 'ci', icon: '', availability: 'team', capability: 'ciRuns' },
];

/** A row or a page by its id, from the whole list (before any filter). */
export function entryById(id: string): NavEntry | null {
  for (const s of NAV) for (const e of s.entries) if (e.id === id) return e;
  return PAGES.find((p) => p.id === id) ?? null;
}

export interface NavSection {
  readonly id: NavSectionId;
  readonly name: string;
  readonly entries: readonly NavEntry[];
}

const n = shell.nav;
const I = {
  inbox: 'M3 13h5l2 3h4l2-3h5M5 5h14l2 8v6H3v-6z',
  findings: 'M12 4l9 16H3zM12 10v4M12 17v.5',
  cases: 'M4 7h16v13H4zM9 7V4h6v3M4 12h16',
  analytics: 'M4 20V11M10 20V5M16 20v-6M21 20H3',
  usage: 'M4 19h16M7 15l4-4 3 3 5-6',
  machines: 'M3 4h18v12H3zM8 20h8M12 16v4',
  machineApprovals: 'M3 4h18v12H3zM9 10l2 2 4-4M8 20h8',
  fleet: 'M3 12h4l3-8 4 16 3-8h4',
  agents: 'M4 5h16v14H4zM8 10l2 2-2 2M12 14h4',
  sessions: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z',
  live: 'M3 12h3l2-5 3 10 2-5h8',
  policies: 'M6 3h9l4 4v14H6zM9 12h7M9 16h5',
  rollout: 'M4 12h12M12 6l6 6-6 6M20 4v16',
  library: 'M4 4h4v16H4zM10 4h4v16h-4zM16 5l4 1-3 15-4-1z',
  prompt: 'M4 5h16v11H8l-4 4zM8 10h8',
  mcp: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4',
  roles: 'M12 3l8 4v5c0 4.4-3.4 8-8 9-4.6-1-8-4.6-8-9V7zM12 8v5M12 16v.5',
  groups: 'M8 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM16 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM2 20v-1a5 5 0 0 1 10 0v1M12 20v-1a5 5 0 0 1 10 0v1',
  service: 'M4 6h16v12H4zM8 10h3M8 14h6M16 10v4',
  apiKeys: 'M10.5 13.5a4 4 0 1 1 1.2-1.2L20 20.5M16.5 17l2-2',
  agentAccess: 'M4 6h16v12H4zM8 10l2 2-2 2M13 14h3',
  sso: 'M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3',
  reviews: 'M9 11l2 2 4-4M4 4h16v16H4z',
  evidence: 'M6 3h9l4 4v14H6zM9 13l2 2 4-4',
  audit: 'M4 4h16v16H4zM8 9h8M8 13h8M8 17h5',
  billing: 'M3 6h18v12H3zM3 10h18M7 15h3',
  org: 'M3 21h18M5 21V7l7-4 7 4v14M9 21v-6h6v6',
  activity: 'M12 7v5l3 2M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5',
} as const;

export const NAV: readonly NavSection[] = [
  {
    id: 'home',
    name: shell.sections.home,
    entries: [
      { id: 'inbox', label: n.inbox, path: '', icon: I.inbox, availability: 'everywhere' },
      { id: 'findings', label: n.findings, path: 'findings', icon: I.findings, availability: 'everywhere' },
      { id: 'cases', label: n.cases, path: 'cases', icon: I.cases, availability: 'team', capability: 'cases', permission: 'cases.view' },
      { id: 'analytics', label: n.analytics, path: 'analytics', icon: I.analytics, availability: 'everywhere' },
      { id: 'usage', label: n.usage, path: 'analytics/usage', icon: I.usage, availability: 'team', sub: true },
    ],
  },
  {
    id: 'observe',
    name: shell.sections.observe,
    entries: [
      { id: 'machines', label: n.machines, path: 'machines', icon: I.machines, availability: 'everywhere' },
      { id: 'machine-approvals', label: n.machineApprovals, path: 'machine-approvals', icon: I.machineApprovals, availability: 'team', capability: 'machineApprovals', permission: 'machines.manage' },
      { id: 'fleet', label: n.fleet, path: 'fleet', icon: I.fleet, availability: 'everywhere' },
      { id: 'agents', label: n.agents, path: 'agents', icon: I.agents, availability: 'everywhere' },
      { id: 'sessions', label: n.sessions, path: 'sessions', icon: I.sessions, availability: 'everywhere' },
      { id: 'live', label: n.live, path: 'live', icon: I.live, availability: 'everywhere' },
    ],
  },
  {
    id: 'control',
    name: shell.sections.control,
    entries: [
      { id: 'approvals', label: n.approvals, path: 'approvals', icon: ICON.approvals, availability: 'everywhere', permission: 'approvals.answer' },
      { id: 'policies', label: n.policies, path: 'policies', icon: I.policies, availability: 'everywhere' },
      { id: 'policy-rollout', label: n.policyRollout, path: 'policy-rollout', icon: I.rollout, availability: 'team', capability: 'rolloutLinks', permission: 'policies.publish' },
      { id: 'policy-library', label: n.policyLibrary, path: 'policy-library', icon: I.library, availability: 'team', capability: 'policyLibrary' },
      { id: 'prompt-checks', label: n.promptChecks, path: 'prompt-checks', icon: I.prompt, availability: 'everywhere' },
      { id: 'mcp', label: n.mcp, path: 'mcp', icon: I.mcp, availability: 'everywhere' },
      { id: 'secrets', label: n.secrets, path: 'secrets', icon: ICON.lock, availability: 'everywhere' },
    ],
  },
  {
    id: 'identity',
    name: shell.sections.identity,
    entries: [
      { id: 'members', label: n.members, path: 'members', icon: ICON.members, availability: 'cloud' },
      { id: 'roles', label: n.roles, path: 'roles', icon: I.roles, availability: 'team' },
      { id: 'groups', label: n.groups, path: 'groups', icon: I.groups, availability: 'team', plan: 'Business' },
      { id: 'service-accounts', label: n.serviceAccounts, path: 'service-accounts', icon: I.service, availability: 'team', plan: 'Enterprise' },
      { id: 'api-keys', label: n.apiKeys, path: 'api-keys', icon: I.apiKeys, availability: 'cloud' },
      { id: 'agent-access', label: n.agentAccess, path: 'agent-access', icon: I.agentAccess, availability: 'cloud' },
      { id: 'sso', label: n.sso, path: 'sso', icon: I.sso, availability: 'team', plan: 'Business' },
      { id: 'access-reviews', label: n.accessReviews, path: 'access-reviews', icon: I.reviews, availability: 'team', plan: 'Enterprise' },
    ],
  },
  {
    id: 'settings',
    name: shell.sections.settings,
    entries: [
      { id: 'evidence', label: n.evidence, path: 'evidence', icon: I.evidence, availability: 'cloud', capability: 'evidence', permission: 'evidence.export' },
      { id: 'audit', label: n.audit, path: 'audit', icon: I.audit, availability: 'cloud', capability: 'auditExport', permission: 'audit.export' },
      { id: 'billing', label: n.billing, path: 'billing', icon: I.billing, availability: 'cloud' },
      { id: 'organisation', label: n.organisation, path: 'organisation', icon: I.org, availability: 'cloud' },
      { id: 'activity', label: n.activity, path: 'activity', icon: I.activity, availability: 'cloud', capability: 'activityLog', permission: 'audit.read' },
    ],
  },
];

/** The sections open by default (the rest start folded). */
export const DEFAULT_OPEN: readonly NavSectionId[] = ['home', 'observe', 'control'];

/**
 * The default sections that never fold for height: Home and Observe. The boards draw
 * them open on every workspace page (F-0-1, F-5-1, F-6-1, F-7-1); only Control gives its
 * room to the page's own section.
 */
export const ALWAYS_OPEN: readonly NavSectionId[] = ['home', 'observe'];

/** An entry a host app adds to the sidebar, for one of its own `extraRoutes`. */
export interface ExtraNavItem {
  readonly section: NavSectionId;
  readonly id: string;
  readonly label: string;
  readonly path: string;
  readonly icon: string;
  /** Put it after the entry with this id; at the end of the section otherwise. */
  readonly after?: string;
  /** Hidden in a Personal workspace when `team`; Cloud rows never show locally. */
  readonly availability?: Exclude<NavAvailability, 'everywhere'>;
  readonly plan?: PlanName;
}

export interface NavOptions {
  /** The workspace's kind; a Personal workspace hides the `team` rows. Default `team`. */
  readonly kind?: 'personal' | 'team';
  /** The workspace's plan ("Teams"); rows above it carry a plan tag. A plan outside `PLANS` tags nothing. */
  readonly plan?: string;
  readonly capabilities?: ConsoleCapabilities;
  /** Row ids the person's role cannot use: hidden, not greyed out. */
  readonly hidden?: readonly string[];
}

/** The rank of a plan, or -1 when it is not one of `PLANS`. */
export function planRank(plan: string | undefined): number {
  return plan === undefined ? -1 : (PLANS as readonly string[]).indexOf(plan);
}

function shows(e: NavEntry, mode: ConsoleMode, o: NavOptions): boolean {
  const where = e.availability ?? 'everywhere';
  if (mode === 'local' && where !== 'everywhere') return false;
  if (mode === 'cloud' && where === 'team' && o.kind === 'personal') return false;
  if (e.capability !== undefined && o.capabilities !== undefined && !o.capabilities[e.capability]) return false;
  return !(o.hidden ?? []).includes(e.id);
}

/** The sidebar for a mode and workspace: rows filtered and tagged, extra rows placed, empty sections dropped. */
export function navFor(mode: ConsoleMode, extra: readonly ExtraNavItem[] = [], options: NavOptions = {}): NavSection[] {
  const rank = planRank(options.plan);
  const tag = (e: NavEntry): NavEntry =>
    e.plan !== undefined && rank >= 0 && options.kind !== 'personal' && planRank(e.plan) > rank ? { ...e, planTag: e.plan } : e;
  return NAV.map((section) => {
    const entries: NavEntry[] = [...section.entries];
    for (const x of extra.filter((x) => x.section === section.id)) {
      const entry: NavEntry = { id: x.id, label: x.label, path: x.path, icon: x.icon, availability: x.availability ?? 'cloud', ...(x.plan ? { plan: x.plan } : {}) };
      const at = x.after === undefined ? -1 : entries.findIndex((e) => e.id === x.after);
      if (at < 0) entries.push(entry);
      else entries.splice(at + 1, 0, entry);
    }
    return { ...section, entries: entries.filter((e) => shows(e, mode, options)).map(tag) };
  }).filter((s) => s.entries.length > 0);
}

/** The entry for a console path: the longest entry path that is the path or a parent of it. */
export function activeEntry(sections: readonly NavSection[], path: string): { readonly section: NavSectionId; readonly entry: NavEntry } | null {
  let best: { section: NavSectionId; entry: NavEntry } | null = null;
  for (const s of sections) {
    for (const e of s.entries) {
      const hit = e.path === '' ? path === '' : path === e.path || path.startsWith(`${e.path}/`);
      if (hit && (best === null || e.path.length > best.entry.path.length)) best = { section: s.id, entry: e };
    }
  }
  return best;
}

/** A section's rows on screen: a child row only while it or its parent is the page. */
export function visibleEntries(section: NavSection, activeId: string | null): NavEntry[] {
  const out: NavEntry[] = [];
  let parent: string | null = null;
  for (const e of section.entries) {
    if (!e.sub) {
      parent = e.id;
      out.push(e);
    } else if (activeId !== null && (activeId === e.id || activeId === parent)) {
      out.push(e);
    }
  }
  return out;
}

/** A nav row's height with its 1px gap, and a section label's with its 20px margin. */
export const NAV_ROW_H = 31;
export const NAV_SECTION_H = 44;
/** The sidebar's padding, top row, search and bottom control; the elevation line adds 30. */
export const SIDEBAR_CHROME_H = 16 + 30 + 34 + 48;
export const ELEVATION_H = 30;

/**
 * The sections that start open (F-0-1): Home, Observe and Control, and the page's own
 * section. While they do not fit `budget` pixels, Control folds; Home, Observe and the
 * page's section always stay open (the nav scrolls when even they do not fit).
 *
 * At a 900px window this is the boards' own rule (fin_common `_open_sections`): there
 * the boards never need to fold Observe, the tallest case (Identity & access on Teams)
 * fitting once Control folds. A browser window on a 900px screen is shorter than the
 * boards' frame, though, and folding Observe there drew Members and Billing unlike
 * F-6-1 and F-7-1; so Observe holds at every height.
 */
export function openSectionsFor(sections: readonly NavSection[], activeId: string | null, activeSection: NavSectionId | null, budget: number): Set<NavSectionId> {
  const open = sections.filter((s) => DEFAULT_OPEN.includes(s.id) || s.id === activeSection).map((s) => s.id);
  const height = (ids: readonly NavSectionId[]): number =>
    sections.reduce((h, s) => h + NAV_SECTION_H + (ids.includes(s.id) ? visibleEntries(s, activeId).length * NAV_ROW_H : 0), 0) - 8;
  for (const id of [...open].reverse()) {
    if (height(open) <= budget) break;
    if (!ALWAYS_OPEN.includes(id) && id !== activeSection) open.splice(open.indexOf(id), 1);
  }
  return new Set(open);
}
