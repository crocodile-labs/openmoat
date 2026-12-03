// One bar per name with its value above it, as Console-Analytics' "Decisions by agent":
// @openmoat/ui's `.bar-chart`, taller (`.tall`), the largest bar in the strong colour.
// One image for screen readers, with a table.

import { cx } from '../../lib/cx';
import { formatCompact, formatCount } from '../../lib/format';

export interface CountBarsProps {
  readonly items: readonly { readonly name: string; readonly count: number }[];
  readonly label: string;
  readonly nameHeader: string;
  readonly countHeader: string;
}

/** The height of a bar at the axis top (Console-Analytics: 186px). */
const HEIGHT = 186;

/** The axis top: the next "round" number above the largest value (29,804 → 30,000). */
export function axisTop(max: number): number {
  if (!Number.isFinite(max) || max <= 0) return 1;
  const magnitude = 10 ** Math.floor(Math.log10(max));
  return Math.ceil(max / magnitude) * magnitude;
}

export function CountBars({ items, label, nameHeader, countHeader }: CountBarsProps) {
  const max = Math.max(0, ...items.map((i) => i.count));
  const top = axisTop(max);
  return (
    <figure className="chart">
      <div className="bar-chart tall" role="img" aria-label={label}>
        <span className="axis" style={{ top: 18 }}>
          {formatCompact(top)}
        </span>
        <span className="axis" style={{ top: 80 }}>
          {formatCompact((top * 2) / 3)}
        </span>
        <span className="axis" style={{ top: 142 }}>
          {formatCompact(top / 3)}
        </span>
        {items.map((i) => (
          <div className="bar" key={i.name}>
            <span className="bar-value mono">{formatCount(i.count)}</span>
            <span className={cx('bar-ok', i.count !== max && 'soft')} style={{ height: Math.max(4, Math.round((i.count / top) * HEIGHT)) }} />
          </div>
        ))}
      </div>
      <div className="bar-labels tall" aria-hidden="true">
        {items.map((i) => (
          <span key={i.name}>{i.name}</span>
        ))}
      </div>
      <table className="sr-only">
        <caption>{label}</caption>
        <thead>
          <tr>
            <th scope="col">{nameHeader}</th>
            <th scope="col">{countHeader}</th>
          </tr>
        </thead>
        <tbody>
          {items.map((i) => (
            <tr key={i.name}>
              <th scope="row">{i.name}</th>
              <td>{formatCount(i.count)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
