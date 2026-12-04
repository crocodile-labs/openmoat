// Small horizontal bars whose widths are computed: a session's verdict mix
// (Sessions-List), a protection score (Agent-Inventory, Fleet-Health), a share
// (Analytics-Activity's "By severity", Analytics-Usage's token split). Each is one image
// with its numbers in its name, so a screen reader reads the numbers, not the bar.

import { cx } from '../../lib/cx';
import { percent } from '../../lib/format';

export interface MeterPart {
  readonly key: string;
  readonly value: number;
  readonly tone: 'ok' | 'warn' | 'bad' | 'info' | 'grey';
}

/** Parts side by side in one bar, each as wide as its share. */
export function StackMeter({ parts, label, className }: { readonly parts: readonly MeterPart[]; readonly label: string; readonly className?: string }) {
  const total = parts.reduce((n, p) => n + p.value, 0);
  return (
    <span className={cx('stack-meter', className)} role="img" aria-label={label}>
      {parts.map((p) =>
        p.value > 0 ? <span key={p.key} className={cx('seg', `seg-${p.tone}`)} style={{ width: `${Math.max(2, percent(p.value, total))}%` }} /> : null,
      )}
    </span>
  );
}

/** A score out of `max`, coloured by how good it is: 85 and above green, 60 and above amber, red below. */
export function ScoreMeter({ value, max = 100, label }: { readonly value: number; readonly max?: number; readonly label: string }) {
  const share = percent(value, max);
  const tone = share >= 85 ? 'ok' : share >= 60 ? 'warn' : 'bad';
  return (
    <span className="score-meter" role="img" aria-label={label}>
      <span className={cx('seg', `seg-${tone}`)} style={{ width: `${share}%` }} />
    </span>
  );
}
