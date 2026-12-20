// The words the shared components and more than one screen use. A screen's own words
// are in its features/<screen>/messages.ts, the shell's in shell/messages.ts.

import type { FleetIssueKind, HookState, InboxPriority, Protection, TaintKind, ToolKind, Verdict } from './data/types';

export const common = {
  /** A tool kind in words, as the taint chain and the approvals' metadata line name it. */
  toolKind: {
    shell: 'shell',
    'fs.read': 'file read',
    'fs.write': 'file write',
    net: 'network',
    fetch: 'fetch',
    'web.search': 'web search',
    'tool.unknown': 'other tool',
    'env.read': 'environment read',
    'env.set': 'environment change',
    mcp: 'MCP call',
  } satisfies Record<ToolKind, string>,
  taintKind: {
    secret_read: 'secret read',
    untrusted_content: 'untrusted content read',
    injected_input: 'input repeated from fetched content',
  } satisfies Record<TaintKind, string>,
  priority: { p1: 'P1', p2: 'P2', p3: 'P3' } satisfies Record<InboxPriority, string>,
  priorityLabel: { p1: 'Priority 1: now', p2: 'Priority 2: today', p3: 'Priority 3: when there is time' } satisfies Record<InboxPriority, string>,
  hook: { pinned: 'pinned ✓', drift: 'drift', 'not-trusted': 'not trusted yet', missing: 'missing' } satisfies Record<HookState, string>,
  fleetIssue: {
    unprotected: 'Unprotected agent',
    'not-trusted': 'Hook not trusted yet',
    drift: 'Lock drift',
    outdated: 'Outdated version',
    silent: 'Silent over 48 h',
  } satisfies Record<FleetIssueKind, string>,
  /** Usage the agent did not report: never shown as zero (ADR-153 §5). */
  notReported: 'not reported',
  ruleHidden: 'rule id not shown',
  verdict: {
    allow: '✓ allow',
    defer: '→ defer',
    review: '? review',
    deny: '✕ deny',
  } satisfies Record<Verdict, string>,
  verdictWord: {
    allow: 'allow',
    defer: 'defer',
    review: 'review',
    deny: 'deny',
  } satisfies Record<Verdict, string>,
  protection: {
    'hook-and-os-sandbox': 'Hook + OS sandbox',
    'openmoat-run': 'openmoat run',
    'hook-only': 'Hook only',
    none: 'Not protected',
  } satisfies Record<Protection, string>,
  pathNotSent: 'path not sent',
  none: '—',
  copy: 'Copy',
  copied: 'Copied',
  copyFailed: 'Copy failed',
  toBuild: 'to build',
  planned: 'Planned',
  plannedWhy: (what: string) => `${what}: planned, not available in this workspace yet`,
  learnMore: (topic: string) => `Learn more: ${topic}`,
  loading: 'Loading',
  chartTable: 'Show table',
  chartChart: 'Show chart',
} as const;

/** What a failed request means for the person, and the one next step. */
export const errors = {
  label: 'Could not load this page',
  offline: {
    title: 'This console cannot reach its data',
    body: 'Check your connection, then reload.',
  },
  unauthorised: {
    title: 'You are signed out',
    body: 'Sign in again to see this page.',
  },
  forbidden: {
    title: 'You do not have access to this page',
    body: 'Ask a workspace admin for access.',
  },
  'not-found': {
    title: 'This page does not exist',
    body: 'The link may be wrong, or the page was removed.',
  },
  conflict: {
    title: 'Someone else changed this',
    body: 'Your change was not saved. Reload to see the latest.',
  },
  server: {
    title: 'Something went wrong on our side',
    body: 'Try again in a moment.',
  },
  crashed: {
    title: 'This screen stopped working',
    body: 'The rest of the console still works.',
  },
  reload: 'Reload page',
} as const;

/** Answering one held call (`AnswerControls`), on Approvals and in the inbox. */
export const answering = {
  approve: 'Approve once',
  decline: 'Decline',
  approveShort: 'Approve',
  confirm: {
    question: (machine: string, time: string) => `Run this call once on ${machine}? ${time} left to answer.`,
    approve: 'Confirm approval',
    cancel: 'Cancel',
    declineQuestion: (machine: string) => `Decline this call on ${machine}? The agent is told no.`,
    decline: 'Confirm decline',
  },
  result: {
    approved: (machine: string) => `Approved once on ${machine}.`,
    partial: (given: number, required: number) => `Approval recorded: ${given} of ${required}.`,
    declined: (machine: string) => `Declined on ${machine}. Nothing ran.`,
    notAccepted: 'The machine did not accept the approval.',
    ruleNotRemote: (machine: string, remote: string, heldBy: string, person: string) =>
      ` ${machine} allows remote approval only for ${remote}; ${heldBy} held this call. Still held for ${person}. Nothing ran.`,
    expired: (person: string) => ` The request expired first. Still held for ${person}. Nothing ran.`,
    used: ' This request was already answered. Nothing else ran.',
    approverNotAllowed: (machine: string, person: string) => ` ${machine} does not take approvals from you. Still held for ${person}. Nothing ran.`,
    digestMismatch: (person: string) => ` The call changed after it was held. Still held for ${person}. Nothing ran.`,
    failed: 'The answer did not reach the machine. Nothing ran; the call is still held.',
  },
} as const;

/** The words of the shared parts (`components/Parts.tsx`). */
export const parts = {
  command: 'Command to copy',
  commands: 'Commands to copy',
  copyCommand: (command: string) => `Copy ${command}`,
  close: 'Close',
  cancel: 'Cancel',
  notSet: 'Not set',
  filterAdd: (name: string) => `+ ${name}`,
  filterSet: (name: string, value: string) => `${name}: ${value}`,
  filterClear: (name: string) => `Clear ${name}`,
  filterMenu: (name: string) => `Filter by ${name.toLowerCase()}`,
  /** Findings' tabs when a host adds its own kinds of finding (FindingsTabs). */
  findingsTabs: { label: 'Findings from', machines: 'Machines' },
  verdictShare: (allowed: number, held: number, denied: number) => `${allowed} allowed, ${held} held, ${denied} denied`,
  noAccess: {
    title: (page: string) => `You don’t have access to ${page}`,
    ask: (who: string | null, workspace: string | null) => `Ask ${who ?? 'an administrator'}${workspace !== null ? ` of ${workspace}` : ''}`,
    safe: '.',
    back: 'Back to Overview',
  },
  plan: {
    title: (feature: string, plan: string) => `${feature} is on ${plan}`,
    compare: 'Compare plans',
  },
  notInLocal: {
    title: 'This page is in Cloud only',
    body: 'The local console shows only this machine.',
  },
  /** A value the machine did not send: never "none" or 0 (ADR-157 §2, finding D10). */
  notReportedMachine: 'not reported by this machine',
  /** The same, in the local console: this machine did not record it. */
  notRecorded: 'not recorded on this machine',
  /**
   * Why set-up lists `openmoat doctor --accept` on its own line (ADR-148 invariant 4):
   * nothing leaves a machine until a person at its terminal accepts.
   */
  acceptNote: {
    before: 'Accept on the machine: ',
    command: 'openmoat doctor --accept',
    after: ' starts sending; only a person at the terminal can run it.',
  },
} as const;

/** An edit refused because someone else changed the same thing first (`ConflictNotice`). */
export const conflict = {
  changed: (who: string, ago: string) => `${who} changed this ${ago}.`,
  notSaved: 'Your change was not saved.',
  review: 'Review changes',
  keepMine: 'Keep my change',
} as const;
