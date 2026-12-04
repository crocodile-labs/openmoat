// An edit refused because someone changed the same thing first (a `conflict` from
// ConsoleData): who, when, that nothing was saved, and the two ways on. "Review" shows
// the current state; "Keep mine" sends the change again, on purpose, against the version
// that is there now. Nothing is overwritten without the person choosing it.

import type { ConflictDetails } from '../data/ConsoleData';
import { formatAgo } from '../lib/format';
import { conflict as m } from '../messages';
import { Banner } from './Banner';
import { Button } from './Button';

export interface ConflictNoticeProps {
  readonly conflict: ConflictDetails;
  /** The console's clock now, for "2 min ago". */
  readonly now: number;
  /** Shows the current state; the person's change is dropped. */
  readonly onReview: () => void;
  /** Sends the person's change again against the current version. */
  readonly onKeepMine: () => void;
  /** Set while "Keep mine" is being sent. */
  readonly pending?: boolean;
}

export function ConflictNotice({ conflict, now, onReview, onKeepMine, pending = false }: ConflictNoticeProps) {
  return (
    <Banner tone="warn" role="alert">
      <span className="grow">
        <b>{m.changed(conflict.changedBy, formatAgo(conflict.changedAt, now))}</b> {m.notSaved}
      </span>
      <Button variant="secondary" className="btn-sm" onClick={onReview} disabled={pending}>
        {m.review}
      </Button>
      <Button className="btn-sm" onClick={onKeepMine} pending={pending}>
        {m.keepMine}
      </Button>
    </Banner>
  );
}
