import { cx } from '../../lib/cx';

/** A small trend line under a KPI value. Its numbers are in the label, for screen readers. */
export function Sparkline({ values, label, tone }: { readonly values: readonly number[]; readonly label: string; readonly tone?: 'bad' | 'warn' }) {
  const max = Math.max(...values, 1);
  const min = Math.min(...values, 0);
  const span = max - min || 1;
  const step = 100 / Math.max(values.length - 1, 1);
  const points = values.map((v, i) => `${(i * step).toFixed(2)},${(28 - ((v - min) / span) * 26).toFixed(2)}`).join(' ');
  return (
    <span className={cx('spark', tone)} role="img" aria-label={label}>
      <svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true">
        <polyline className="spark-line" points={points} />
      </svg>
    </span>
  );
}
