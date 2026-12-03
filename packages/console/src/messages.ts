// The words the shared components and more than one screen use. A screen's own words
// are in its features/<screen>/messages.ts, the shell's in shell/messages.ts.

import type { Protection, Taint, Verdict } from './data/types';

export const common = {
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
  taint: {
    clean: 'clean',
    untrusted: 'untrusted content',
    private: 'private data',
    'private-untrusted': 'private data + untrusted',
  } satisfies Record<Taint, string>,
  pathNotSent: 'path not sent',
  none: '—',
  copy: 'Copy',
  copied: 'Copied',
  copyFailed: 'Copy failed',
  toBuild: 'to build',
  learnMore: (topic: string) => `Learn more: ${topic}`,
  loading: 'Loading',
  live: '● live',
  retry: 'Try again',
  chartTable: 'Show as a table',
  chartChart: 'Show as a chart',
  events: (n: string) => `${n} events`,
  ruleCount: (n: string, verdict: string) => `${n} ${verdict}`,
  emptyTable: 'Nothing to show.',
} as const;

/** What a failed request means for the person, and the one next step (Console-States). */
export const errors = {
  label: 'Could not load this page',
  offline: {
    title: 'This console cannot reach its data',
    body: 'Your machines are not affected. OpenMoat keeps checking every call on each machine, with or without this console.',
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
  server: {
    title: 'Something went wrong on our side',
    body: 'Your machines are not affected. OpenMoat keeps checking every call on each machine.',
  },
  crashed: {
    title: 'This screen stopped working',
    body: 'The rest of the console still works. Your machines are not affected.',
  },
  reload: 'Reload the screen',
} as const;
