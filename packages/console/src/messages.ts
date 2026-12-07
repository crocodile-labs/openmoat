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
    drift: 'Files drifted from the lock',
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
  chartTable: 'Show as a table',
  chartChart: 'Show as a chart',
} as const;

/** What a failed request means for the person, and the one next step (Console-States). */
export const errors = {
  label: 'Could not load this page',
  offline: {
    title: 'This console cannot reach its data',
    body: 'Your machines are not affected: each keeps checking every call, with or without this console.',
  },
  unauthorised: {
    title: 'You are signed out',
    body: 'Sign in again to see this page. Your machines keep enforcing their policy meanwhile.',
  },
  forbidden: {
    title: 'You do not have access to this page',
    body: 'Ask an administrator of this workspace for access. Your machines are not affected.',
  },
  'not-found': {
    title: 'This page does not exist',
    body: 'It may have been removed, or the link is wrong.',
  },
  conflict: {
    title: 'Someone else changed this',
    body: 'Your change was not saved. Reload the screen to see the latest, then make your change again if it is still needed.',
  },
  server: {
    title: 'Something went wrong on our side',
    body: 'Your machines are not affected: each keeps checking every call.',
  },
  crashed: {
    title: 'This screen stopped working',
    body: 'The rest of the console still works. Your machines are not affected.',
  },
  reload: 'Reload the screen',
} as const;

/** Answering one held call (`AnswerControls`), on Approvals and in the inbox. */
export const answering = {
  approve: 'Approve once',
  decline: 'Decline',
  approveShort: 'Approve',
  confirm: {
    question: (machine: string, time: string) => `Let this exact call run once on ${machine}? The approval works once, within ${time}.`,
    approve: 'Yes, approve once',
    cancel: 'Cancel',
    declineQuestion: (machine: string) => `Decline this call on ${machine}? The agent is told it was declined.`,
    decline: 'Yes, decline',
  },
  result: {
    approved: (machine: string) => `Approved once. ${machine} checked the approval; the call runs once and the agent continues.`,
    partial: (given: number, required: number) => `Your approval is recorded: ${given} of ${required}. The call runs when the last approver answers.`,
    declined: (machine: string) => `Declined. ${machine} tells the agent the call was declined. Nothing ran.`,
    notAccepted: 'Approval not accepted by the machine.',
    ruleNotRemote: (machine: string, remote: string, heldBy: string, person: string) =>
      ` ${machine} lets only ${remote} be approved remotely, and this call was held by ${heldBy}. It stays held for ${person}. Nothing ran.`,
    expired: (person: string) => ` The request expired before the answer arrived. It stays held for ${person}. Nothing ran.`,
    used: ' This request was already answered. Nothing else ran.',
    approverNotAllowed: (machine: string, person: string) => ` ${machine} does not take approvals from you. It stays held for ${person}. Nothing ran.`,
    digestMismatch: (person: string) => ` The call changed since it was held, so the machine refused the answer. It stays held for ${person}. Nothing ran.`,
    failed: 'The answer did not reach the machine. Nothing ran; the call is still held. Try again, or answer on the machine.',
  },
} as const;

/** The words of the Final parts (`components/Parts.tsx`). */
export const parts = {
  command: 'Command to copy',
  commands: 'Commands to copy',
  copyCommand: (command: string) => `Copy ${command}`,
  close: 'Close',
  verdictShare: (allowed: number, held: number, denied: number) => `${allowed} allowed, ${held} held, ${denied} denied`,
  noAccess: {
    title: (page: string) => `You don’t have access to ${page}`,
    ask: (who: string | null, workspace: string | null) => `Ask ${who ?? 'an administrator'}${workspace !== null ? ` of ${workspace}` : ''}`,
    safe: '. Your machines are not affected.',
    back: 'Back to Inbox',
  },
  plan: {
    title: (feature: string, plan: string) => `${feature} is on ${plan}`,
    compare: 'Compare plans',
  },
  notInLocal: {
    title: 'This page is in Cloud only',
    body: 'The local console shows this machine, read-only. Team pages are in the Cloud console.',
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
    before: 'You accept on the machine: ',
    command: 'openmoat doctor --accept',
    after: ' starts sending, and only a person at the terminal can run it.',
  },
} as const;

/** An edit refused because someone else changed the same thing first (`ConflictNotice`). */
export const conflict = {
  changed: (who: string, ago: string) => `${who} changed this ${ago}.`,
  notSaved: 'Your change was not saved.',
  review: 'Review',
  keepMine: 'Keep mine',
} as const;
