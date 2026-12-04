// The sidebar: five groups and their entries, with each entry's icon path, in the order
// of the Cloud v2 boards' NAV list (Home first, with the Inbox). Team-only entries are
// pages of OpenMoat Cloud's own app; they show in Cloud mode, where the host app mounts
// them through `extraRoutes`, and never in local mode. A host adds its own entries with
// `extraNav`.

import { shell } from './messages';

export type NavSectionId = 'home' | 'observe' | 'control' | 'identity' | 'settings';

export interface NavEntry {
  readonly id: string;
  readonly label: string;
  /** The console path, relative to where the console is mounted ("" is the Inbox). */
  readonly path: string;
  /** An SVG path in a 24×24 box, drawn with the current colour. */
  readonly icon: string;
  /** Shown only in Cloud mode. */
  readonly teamOnly?: boolean;
  /** Drawn indented under the entry before it (Usage under Analytics). */
  readonly sub?: boolean;
}

export interface NavSection {
  readonly id: NavSectionId;
  readonly name: string;
  readonly entries: readonly NavEntry[];
}

const n = shell.nav;

export const NAV: readonly NavSection[] = [
  {
    id: 'home',
    name: shell.sections.home,
    entries: [
      { id: 'inbox', label: n.inbox, path: '', icon: 'M3 13h5l2 3h4l2-3h5M5 5h14l2 8v6H3v-6z' },
      { id: 'findings', label: n.findings, path: 'findings', icon: 'M12 4l9 16H3zM12 10v4M12 17v.5' },
      { id: 'cases', label: n.cases, path: 'cases', icon: 'M4 7h16v13H4zM9 7V4h6v3M4 12h16', teamOnly: true },
      { id: 'analytics', label: n.analytics, path: 'analytics', icon: 'M4 20V11M10 20V5M16 20v-6M21 20H3' },
      { id: 'usage', label: n.usage, path: 'analytics/usage', icon: 'M0 0', sub: true },
    ],
  },
  {
    id: 'observe',
    name: shell.sections.observe,
    entries: [
      { id: 'machines', label: n.machines, path: 'machines', icon: 'M3 4h18v12H3zM8 20h8M12 16v4' },
      { id: 'machine-approvals', label: n.machineApprovals, path: 'machine-approvals', icon: 'M3 4h18v12H3zM9 10l2 2 4-4M8 20h8', teamOnly: true },
      { id: 'fleet', label: n.fleet, path: 'fleet', icon: 'M3 12h4l3-8 4 16 3-8h4' },
      { id: 'agents', label: n.agents, path: 'agents', icon: 'M4 5h16v14H4zM8 10l2 2-2 2M12 14h4' },
      { id: 'sessions', label: n.sessions, path: 'sessions', icon: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z' },
      { id: 'live', label: n.live, path: 'live', icon: 'M3 12h3l2-5 3 10 2-5h8' },
    ],
  },
  {
    id: 'control',
    name: shell.sections.control,
    entries: [
      { id: 'approvals', label: n.approvals, path: 'approvals', icon: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4' },
      { id: 'policies', label: n.policies, path: 'policies', icon: 'M6 3h9l4 4v14H6zM9 12h7M9 16h5' },
      { id: 'policy-rollout', label: n.policyRollout, path: 'policy-rollout', icon: 'M4 12h12M12 6l6 6-6 6M20 4v16', teamOnly: true },
      { id: 'policy-library', label: n.policyLibrary, path: 'policy-library', icon: 'M4 4h4v16H4zM10 4h4v16h-4zM16 5l4 1-3 15-4-1z', teamOnly: true },
      { id: 'prompt-checks', label: n.promptChecks, path: 'prompt-checks', icon: 'M4 5h16v11H8l-4 4zM8 10h8' },
      { id: 'mcp', label: n.mcp, path: 'mcp', icon: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4' },
      { id: 'secrets', label: n.secrets, path: 'secrets', icon: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z' },
    ],
  },
  {
    id: 'identity',
    name: shell.sections.identity,
    entries: [
      { id: 'members', label: n.members, path: 'members', icon: 'M16 19v-1a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v1M9.5 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM21 19v-1a4 4 0 0 0-3-3.9M15.5 3.1a3.5 3.5 0 0 1 0 6.8', teamOnly: true },
      { id: 'roles', label: n.roles, path: 'roles', icon: 'M12 3l8 4v5c0 4.4-3.4 8-8 9-4.6-1-8-4.6-8-9V7zM12 8v5M12 16v.5', teamOnly: true },
      { id: 'groups', label: n.groups, path: 'groups', icon: 'M8 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM16 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM2 20v-1a5 5 0 0 1 10 0v1M12 20v-1a5 5 0 0 1 10 0v1', teamOnly: true },
      { id: 'service-accounts', label: n.serviceAccounts, path: 'service-accounts', icon: 'M4 6h16v12H4zM8 10h3M8 14h6M16 10v4', teamOnly: true },
      { id: 'api-keys', label: n.apiKeys, path: 'api-keys', icon: 'M10.5 13.5a4 4 0 1 1 1.2-1.2L20 20.5M16.5 17l2-2', teamOnly: true },
      { id: 'agent-access', label: n.agentAccess, path: 'agent-access', icon: 'M4 6h16v12H4zM8 10l2 2-2 2M13 14h3', teamOnly: true },
      { id: 'sso', label: n.sso, path: 'sso', icon: 'M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3', teamOnly: true },
      { id: 'access-reviews', label: n.accessReviews, path: 'access-reviews', icon: 'M9 11l2 2 4-4M4 4h16v16H4z', teamOnly: true },
    ],
  },
  {
    id: 'settings',
    name: shell.sections.settings,
    entries: [
      { id: 'evidence', label: n.evidence, path: 'evidence', icon: 'M6 3h9l4 4v14H6zM9 13l2 2 4-4', teamOnly: true },
      { id: 'audit', label: n.audit, path: 'audit', icon: 'M4 4h16v16H4zM8 9h8M8 13h8M8 17h5', teamOnly: true },
      { id: 'billing', label: n.billing, path: 'billing', icon: 'M3 6h18v12H3zM3 10h18M7 15h3', teamOnly: true },
      { id: 'organisation', label: n.organisation, path: 'organisation', icon: 'M3 21h18M5 21V7l7-4 7 4v14M9 21v-6h6v6', teamOnly: true },
      { id: 'activity', label: n.activity, path: 'activity', icon: 'M12 7v5l3 2M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5', teamOnly: true },
    ],
  },
];

/** An entry a host app adds to the sidebar, for one of its own `extraRoutes`. */
export interface ExtraNavItem {
  readonly section: NavSectionId;
  readonly id: string;
  readonly label: string;
  readonly path: string;
  readonly icon: string;
  /** Put it after the entry with this id; at the end of the section otherwise. */
  readonly after?: string;
}

/** The sidebar for a mode: team-only entries only in Cloud mode, extra entries placed, empty sections dropped. */
export function navFor(mode: 'local' | 'cloud', extra: readonly ExtraNavItem[] = []): NavSection[] {
  return NAV.map((section) => {
    const entries: NavEntry[] = section.entries.filter((e) => mode === 'cloud' || !e.teamOnly);
    for (const x of extra.filter((x) => x.section === section.id)) {
      const entry: NavEntry = { id: x.id, label: x.label, path: x.path, icon: x.icon };
      const at = x.after === undefined ? -1 : entries.findIndex((e) => e.id === x.after);
      if (at < 0) entries.push(entry);
      else entries.splice(at + 1, 0, entry);
    }
    return { ...section, entries };
  }).filter((s) => s.entries.length > 0);
}

/**
 * The section whose entry matches the console path best (the longest path that is the
 * path itself or a parent of it): "sessions/abc" is in Observe, "" in Home.
 */
export function sectionOf(sections: readonly NavSection[], path: string): NavSectionId | null {
  let best: { id: NavSectionId; length: number } | null = null;
  for (const s of sections) {
    for (const e of s.entries) {
      const hit = e.path === '' ? path === '' : path === e.path || path.startsWith(`${e.path}/`);
      if (hit && (best === null || e.path.length > best.length)) best = { id: s.id, length: e.path.length };
    }
  }
  return best?.id ?? null;
}
