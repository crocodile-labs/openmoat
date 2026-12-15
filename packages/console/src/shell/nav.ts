// The sidebar: four flat groups and their rows, in order: the daily pages (no label,
// Overview first: the workspace's home),
// You, Policy and Team. Team's Governance and Audit are rows that open to show their
// pages. The list scrolls between the sidebar's fixed top row and its fixed footer.
//
// Which rows show is never written per workspace. It follows from where the console runs
// and what the host says about the workspace:
// - `availability`: `everywhere` rows show in the local console too; `cloud` rows only
//   in Cloud; `team` rows only in a Cloud team workspace (a Personal workspace hides
//   them, it does not grey them out);
// - `capability`: the row shows only while that capability is on (Activity log, Evidence);
// - the host's `hidden` ids: rows the person's role or plan cannot use.
// A folder with no row left is not drawn.

import type { ConsoleCapabilities, ConsoleMode } from '../lib/config';
import { shell } from './messages';

export type NavSectionId = 'home' | 'you' | 'policy' | 'team';

/** Where a row shows: the local console too, Cloud only, or Cloud team workspaces only. */
export type NavAvailability = 'everywhere' | 'cloud' | 'team';

export interface NavEntry {
  readonly kind: 'page';
  readonly id: string;
  readonly label: string;
  /** The console path, relative to where the console is mounted ("" is the Overview). */
  readonly path: string;
  /** An SVG path in a 24×24 box, drawn with the current colour; inside a folder, only on the rail. */
  readonly icon: string;
  readonly availability?: NavAvailability;
  /** Shown only while this capability is on. */
  readonly capability?: keyof ConsoleCapabilities;
  /** The host's permission the page needs, named in its "no access" state. */
  readonly permission?: string;
}

/** A row that opens to show its pages (Governance, Audit): open while one of them is the page. */
export interface NavFolder {
  readonly kind: 'folder';
  readonly id: string;
  readonly label: string;
  readonly icon: string;
  readonly entries: readonly NavEntry[];
}

export type NavItem = NavEntry | NavFolder;

/** An item's pages: itself, or a folder's rows. */
export function entriesOf(item: NavItem): readonly NavEntry[] {
  switch (item.kind) {
    case 'page':
      return [item];
    case 'folder':
      return item.entries;
  }
}

/** The Inbox's path; the console's home ("") is the Overview. */
export const INBOX_PATH = 'inbox';

const page = (entry: Omit<NavEntry, 'kind'>): NavEntry => ({ kind: 'page', ...entry });

/**
 * The pages that have no nav row of their own, with what they need: Approval settings
 * (under Approvals), CI runs (from Analytics), and the pages the sidebar no longer lists.
 * A host hides one with `hiddenNav`, as it hides a row; a deep link then shows "no access".
 */
export const PAGES: readonly NavEntry[] = [
  page({ id: 'approval-settings', label: shell.nav.approvalSettings, path: 'approvals/settings', icon: '', availability: 'team', capability: 'approvalSettings', permission: 'org.settings.manage' }),
  page({ id: 'ci-runs', label: shell.nav.ciRuns, path: 'ci', icon: '', availability: 'team', capability: 'ciRuns' }),
  page({ id: 'cases', label: shell.nav.cases, path: 'cases', icon: '', availability: 'team', capability: 'cases', permission: 'cases.view' }),
  page({ id: 'usage', label: shell.nav.usage, path: 'analytics/usage', icon: '', availability: 'team' }),
  page({ id: 'machine-approvals', label: shell.nav.machineApprovals, path: 'machine-approvals', icon: '', availability: 'team', capability: 'machineApprovals', permission: 'machines.manage' }),
  page({ id: 'fleet', label: shell.nav.fleet, path: 'fleet', icon: '' }),
  page({ id: 'policy-rollout', label: shell.nav.policyRollout, path: 'policy-rollout', icon: '', availability: 'team', capability: 'rolloutLinks', permission: 'policies.publish' }),
  page({ id: 'policy-library', label: shell.nav.policyLibrary, path: 'policy-library', icon: '', availability: 'team', capability: 'policyLibrary' }),
];

export interface NavSection {
  readonly id: NavSectionId;
  /** The group's name: its 12px label in the sidebar, its group in the palette. */
  readonly name: string;
  /** The first group (the daily pages) is drawn without a label. */
  readonly unlabelled?: boolean;
  readonly items: readonly NavItem[];
}

/** A section's pages, folders opened. */
export function sectionEntries(section: NavSection): NavEntry[] {
  return section.items.flatMap(entriesOf);
}

const n = shell.nav;
const I = {
  overview: 'M4.5 3h4A1.5 1.5 0 0 1 10 4.5v6A1.5 1.5 0 0 1 8.5 12h-4A1.5 1.5 0 0 1 3 10.5v-6A1.5 1.5 0 0 1 4.5 3zM15.5 3h4A1.5 1.5 0 0 1 21 4.5v2A1.5 1.5 0 0 1 19.5 8h-4A1.5 1.5 0 0 1 14 6.5v-2A1.5 1.5 0 0 1 15.5 3zM15.5 12h4a1.5 1.5 0 0 1 1.5 1.5v6a1.5 1.5 0 0 1-1.5 1.5h-4a1.5 1.5 0 0 1-1.5-1.5v-6a1.5 1.5 0 0 1 1.5-1.5zM4.5 16h4A1.5 1.5 0 0 1 10 17.5v2A1.5 1.5 0 0 1 8.5 21h-4A1.5 1.5 0 0 1 3 19.5v-2A1.5 1.5 0 0 1 4.5 16z',
  inbox: 'M22 12h-6l-2 3h-4l-2-3H2M5.5 5h13L22 12v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-6z',
  findings: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM12 8v4M12 16h.01',
  analytics: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
  machines: 'M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM2 20h20',
  agents: 'M4 17l6-6-6-6M12 19h8',
  sessions: 'M4 6h16M4 12h16M4 18h10',
  live: 'M3 12h4l3-7 4 14 3-7h4',
  approvals: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8.5 12.5l2.5 2.5 4.5-5',
  policies: 'M6 3h9l4 4v14H6zM15 3v4h4',
  prompt: 'M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z',
  mcp: 'M9 7V3M15 7V3M6 7h12v4a6 6 0 0 1-12 0zM12 17v4',
  secrets: 'M6 11h12a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM8 11V7a4 4 0 0 1 8 0v4',
  members: 'M12.5 8a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0zM2.5 20a6.5 6.5 0 0 1 13 0M17 8.5a3 3 0 0 1 0 6M19 20a5 5 0 0 0-2-4',
  governance: 'M12 3v18M5 8l7-5 7 5M3 14l2-6 2 6a2 2 0 0 1-4 0zM17 14l2-6 2 6a2 2 0 0 1-4 0z',
  roles: 'M12 3l8 4v5c0 4.4-3.4 8-8 9-4.6-1-8-4.6-8-9V7zM12 8v5M12 16v.5',
  sso: 'M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3',
  reviews: 'M9 11l2 2 4-4M4 4h16v16H4z',
  apiKeys: 'M10.5 13.5a4 4 0 1 1 1.2-1.2L20 20.5M16.5 17l2-2',
  audit: 'M5 4h14v16H5zM9 9h6M9 13h6M9 17h3',
  activity: 'M12 7v5l3 2M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5',
  exports: 'M12 4v11M8 11l4 4 4-4M4 20h16',
  evidence: 'M6 3h9l4 4v14H6zM9 13l2 2 4-4',
} as const;

export const NAV: readonly NavSection[] = [
  {
    id: 'home',
    name: shell.sections.home,
    unlabelled: true,
    items: [
      page({ id: 'overview', label: n.overview, path: '', icon: I.overview }),
      page({ id: 'inbox', label: n.inbox, path: INBOX_PATH, icon: I.inbox }),
      page({ id: 'findings', label: n.findings, path: 'findings', icon: I.findings }),
      page({ id: 'analytics', label: n.analytics, path: 'analytics', icon: I.analytics }),
    ],
  },
  {
    id: 'you',
    name: shell.sections.you,
    items: [
      page({ id: 'machines', label: n.machines, path: 'machines', icon: I.machines }),
      page({ id: 'agents', label: n.agents, path: 'agents', icon: I.agents }),
      page({ id: 'sessions', label: n.sessions, path: 'sessions', icon: I.sessions }),
      page({ id: 'live', label: n.live, path: 'live', icon: I.live }),
    ],
  },
  {
    id: 'policy',
    name: shell.sections.policy,
    items: [
      page({ id: 'approvals', label: n.approvals, path: 'approvals', icon: I.approvals, permission: 'approvals.answer' }),
      page({ id: 'policies', label: n.policies, path: 'policies', icon: I.policies }),
      page({ id: 'prompt-checks', label: n.promptChecks, path: 'prompt-checks', icon: I.prompt }),
      page({ id: 'mcp', label: n.mcp, path: 'mcp', icon: I.mcp }),
      page({ id: 'secrets', label: n.secrets, path: 'secrets', icon: I.secrets }),
    ],
  },
  {
    id: 'team',
    name: shell.sections.team,
    items: [
      page({ id: 'members', label: n.members, path: 'members', icon: I.members, availability: 'cloud' }),
      {
        kind: 'folder',
        id: 'governance',
        label: n.governance,
        icon: I.governance,
        entries: [
          page({ id: 'roles', label: n.roles, path: 'roles', icon: I.roles, availability: 'team' }),
          page({ id: 'sso', label: n.sso, path: 'sso', icon: I.sso, availability: 'team' }),
          page({ id: 'access-reviews', label: n.accessReviews, path: 'access-reviews', icon: I.reviews, availability: 'team' }),
          page({ id: 'api-keys', label: n.apiKeys, path: 'api-keys', icon: I.apiKeys, availability: 'cloud' }),
        ],
      },
      {
        kind: 'folder',
        id: 'audit-group',
        label: n.auditGroup,
        icon: I.audit,
        entries: [
          page({ id: 'activity', label: n.activity, path: 'activity', icon: I.activity, availability: 'cloud', capability: 'activityLog', permission: 'audit.read' }),
          page({ id: 'audit', label: n.audit, path: 'audit', icon: I.exports, availability: 'cloud', capability: 'auditExport', permission: 'audit.export' }),
          page({ id: 'evidence', label: n.evidence, path: 'evidence', icon: I.evidence, availability: 'cloud', capability: 'evidence', permission: 'evidence.export' }),
        ],
      },
    ],
  },
];

/** A row or a page by its id, from the whole list (before any filter). */
export function entryById(id: string): NavEntry | null {
  return [...NAV.flatMap(sectionEntries), ...PAGES].find((e) => e.id === id) ?? null;
}

export interface NavOptions {
  /** The workspace's kind; a Personal workspace hides the `team` rows. Default `team`. */
  readonly kind?: 'personal' | 'team';
  readonly capabilities?: ConsoleCapabilities;
  /** Row ids the person's role or plan cannot use: hidden, not greyed out. */
  readonly hidden?: readonly string[];
}

function shows(e: NavEntry, mode: ConsoleMode, o: NavOptions): boolean {
  const where = e.availability ?? 'everywhere';
  if (mode === 'local' && where !== 'everywhere') return false;
  if (mode === 'cloud' && where === 'team' && o.kind === 'personal') return false;
  if (e.capability !== undefined && o.capabilities !== undefined && !o.capabilities[e.capability]) return false;
  return !(o.hidden ?? []).includes(e.id);
}

/** The sidebar for a mode and workspace: rows filtered, empty folders and sections dropped. */
export function navFor(mode: ConsoleMode, options: NavOptions = {}): NavSection[] {
  const keep = (item: NavItem): NavItem[] => {
    switch (item.kind) {
      case 'page':
        return shows(item, mode, options) ? [item] : [];
      case 'folder': {
        const entries = item.entries.filter((e) => shows(e, mode, options));
        return entries.length === 0 ? [] : [{ ...item, entries }];
      }
    }
  };
  return NAV.map((section) => ({ ...section, items: section.items.flatMap(keep) })).filter((s) => s.items.length > 0);
}

/** The entry for a console path: the longest entry path that is the path or a parent of it. */
export function activeEntry(sections: readonly NavSection[], path: string): { readonly section: NavSectionId; readonly entry: NavEntry } | null {
  let best: { section: NavSectionId; entry: NavEntry } | null = null;
  for (const s of sections) {
    for (const e of sectionEntries(s)) {
      const hit = e.path === '' ? path === '' : path === e.path || path.startsWith(`${e.path}/`);
      if (hit && (best === null || e.path.length > best.entry.path.length)) best = { section: s.id, entry: e };
    }
  }
  return best;
}
