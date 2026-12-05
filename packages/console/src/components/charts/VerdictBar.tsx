// Small bars of shares: the verdicts of a session (`bar()` on the boards) and one share of
// a whole (Usage's token split). Their widths are computed, so they are inline here; the
// numbers are said in words for screen readers.

import type { Verdict } from '../../data/types';
import { parts } from '../../messages';

/** A stacked bar of verdict shares. */
export function VerdictBar({ counts }: { readonly counts: Readonly<Record<Verdict, number>> }) {
  const total = counts.allow + counts.defer + counts.review + counts.deny || 1;
  const w = (n: number): string => `${(n / total) * 100}%`;
  return (
    <span className="vbar" role="img" aria-label={parts.verdictShare(counts.allow + counts.defer, counts.review, counts.deny)}>
      <span className="a" style={{ width: w(counts.allow + counts.defer) }} />
      {counts.review > 0 && <span className="r" style={{ width: w(counts.review) }} />}
      {counts.deny > 0 && <span className="d" style={{ width: w(counts.deny) }} />}
    </span>
  );
}

/** One share of a whole as a thin full-width bar; decorative, the number is beside it. */
export function ShareBar({ share }: { readonly share: number }) {
  return (
    <span className="vbar share" aria-hidden="true">
      <span className="a" style={{ width: `${Math.max(0, Math.min(1, share)) * 100}%` }} />
    </span>
  );
}
