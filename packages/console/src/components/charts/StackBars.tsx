// Stacked bars over time: calls checked per day (Analytics-Activity), verdicts over a
// session (Session-Detail), tokens per day (Analytics-Usage). @openmoat/ui's
// `.bar-chart`; bar heights are the only inline styles. One image for screen readers,
// and the same numbers in a table, which a sighted person can open too.

import { useId, useState } from 'react';
import { cx } from '../../lib/cx';
import { formatCompact, formatCount } from '../../lib/format';
import { common } from '../../messages';

export interface StackSeries {
  readonly key: string;
  readonly label: string;
  /** The bar colour: allow green, review amber, deny red, info blue, grey. */
  readonly tone: 'ok' | 'warn' | 'bad' | 'info' | 'grey';
}

export interface StackBucket {
  readonly key: string;
  /** The label under the bar and in the table's first column. */
  readonly label: string;
  readonly values: Readonly<Record<string, number>>;
}

export interface StackBarsProps {
  /** Bottom to top. */
  readonly series: readonly StackSeries[];
  readonly buckets: readonly StackBucket[];
  /** The chart's name for screen readers, with its total. */
  readonly label: string;
  /** The table's first column header ("Day", "Time"). */
  readonly bucketHeader: string;
  /** How a value is written in the table: counts by default. */
  readonly format?: (n: number) => string;
}

/** The plot's height in pixels (the boards: 150px). */
const HEIGHT = 150;

export function StackBars({ series, buckets, label, bucketHeader, format = formatCount }: StackBarsProps) {
  const [table, setTable] = useState(false);
  const id = useId();
  const totals = buckets.map((b) => series.reduce((n, s) => n + (b.values[s.key] ?? 0), 0));
  const peak = Math.max(1, ...totals);
  return (
    <div className="stack-chart">
      <button type="button" className="link-button small chart-toggle" aria-controls={id} aria-expanded={table} onClick={() => setTable((t) => !t)}>
        {table ? common.chartChart : common.chartTable}
      </button>
      {!table && (
        <>
          <div className="bar-chart" role="img" aria-label={label}>
            <span className="axis" style={{ top: -6 }}>
              {formatCompact(peak)}
            </span>
            <span className="axis" style={{ top: 69 }}>
              {formatCompact(peak / 2)}
            </span>
            {buckets.map((b) => (
              <div className="bar" key={b.key}>
                {[...series].reverse().map((s) => {
                  const v = b.values[s.key] ?? 0;
                  return v > 0 ? <span key={s.key} className={cx('bar-seg', `bar-${s.tone}`)} style={{ height: Math.max(2, Math.round((v / peak) * HEIGHT)) }} /> : null;
                })}
              </div>
            ))}
          </div>
          <div className="bar-labels" aria-hidden="true">
            {buckets.map((b) => (
              <span key={b.key}>{b.label}</span>
            ))}
          </div>
        </>
      )}
      <table id={id} className={table ? 'tbl chart-table' : 'sr-only'}>
        <caption className={table ? 'sr-only' : undefined}>{label}</caption>
        <thead>
          <tr>
            <th scope="col">{bucketHeader}</th>
            {series.map((s) => (
              <th scope="col" key={s.key} className="n">
                {s.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {buckets.map((b) => (
            <tr key={b.key}>
              <th scope="row">{b.label}</th>
              {series.map((s) => (
                <td key={s.key} className="n mono">
                  {format(b.values[s.key] ?? 0)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
