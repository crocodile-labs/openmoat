// How urgent an inbox item is. The host gives each item a priority; a pending change
// that lowers security is P1 whatever it was given, by the change's type, not its
// wording: turning off SSO or two-factor, widening a rule, removing a safeguard. Such a
// change waits on a second Admin, and every hour it waits is an hour someone may approve
// it unread; a join request can wait behind it.

import type { FourEyesChange, InboxItem, InboxPriority } from '../data/types';

/** The change types that make the workspace less safe. */
export const LOWERS_SECURITY: ReadonlySet<FourEyesChange> = new Set<FourEyesChange>(['sso-off', 'two-factor-off', 'rule-widen', 'safeguard-off']);

const ORDER: Readonly<Record<InboxPriority, number>> = { p1: 0, p2: 1, p3: 2 };

/** Whether `item` is a pending change that lowers security. */
export function lowersSecurity(item: InboxItem): boolean {
  return item.kind === 'four-eyes' && item.changeType !== undefined && LOWERS_SECURITY.has(item.changeType);
}

/** The item's priority: P1 for a change that lowers security, otherwise what the host gave. */
export function inboxPriority(item: InboxItem): InboxPriority {
  return lowersSecurity(item) ? 'p1' : item.priority;
}

/**
 * Within a priority: held calls first (an agent is paused on each), then changes that
 * lower security, then the rest in the host's order.
 */
function urgency(item: InboxItem): number {
  if (item.kind === 'approvals') return 0;
  return lowersSecurity(item) ? 1 : 2;
}

/** Highest priority first, by [`inboxPriority`]; a stable sort, so the host's order holds within a rank. */
export function rankInbox<T extends InboxItem>(items: readonly T[]): T[] {
  return [...items].sort((a, b) => ORDER[inboxPriority(a)] - ORDER[inboxPriority(b)] || urgency(a) - urgency(b));
}
