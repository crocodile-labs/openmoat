// "Decisions over time": one stacked bar per day (allow + defer, review, deny), as on
// Console-Overview, in @openmoat/ui's `.bar-chart`. Bar heights and axis positions are
// the console's only inline styles. One image for screen readers, with the numbers in a
// table beside it.

import { formatCompact, formatCount, formatWeekday } from '../../lib/format';

export interface DayBarsLabels {
  readonly chart: string;
  readonly day: string;
  readonly allow: string;
  readonly review: string;
  readonly deny: string;
}

export interface DayBarsProps {
  readonly days: readonly { readonly start: number; readonly allow: number; readonly review: number; readonly deny: number }[];
  readonly labels: DayBarsLabels;
}

/** The plot's height (Console-Overview: 150px, a grid line every 50px). */
const HEIGHT = 150;

export function DayBars({ days, labels }: DayBarsProps) {
  const peak = Math.max(1, ...days.map((d) => d.allow + d.review + d.deny));
  return (
    <figure className="chart">
      <div className="bar-chart" role="img" aria-label={labels.chart}>
        <span className="axis" style={{ top: -6 }}>
          {formatCompact(peak)}
        </span>
        <span className="axis" style={{ top: 44 }}>
          {formatCompact((peak * 2) / 3)}
        </span>
        <span className="axis" style={{ top: 94 }}>
          {formatCompact(peak / 3)}
        </span>
        {days.map((d) => (
          <div className="bar" key={d.start}>
            <span className="bar-bad" style={{ height: d.deny * 2 }} />
            <span className="bar-warn" style={{ height: d.review * 2 }} />
            <span className="bar-ok" style={{ height: Math.round((d.allow / peak) * HEIGHT * 0.92) }} />
          </div>
        ))}
      </div>
      <div className="bar-labels" aria-hidden="true">
        {days.map((d) => (
          <span key={d.start}>{formatWeekday(d.start)}</span>
        ))}
      </div>
      <table className="sr-only">
        <caption>{labels.chart}</caption>
        <thead>
          <tr>
            <th scope="col">{labels.day}</th>
            <th scope="col">{labels.allow}</th>
            <th scope="col">{labels.review}</th>
            <th scope="col">{labels.deny}</th>
          </tr>
        </thead>
        <tbody>
          {days.map((d) => (
            <tr key={d.start}>
              <th scope="row">{formatWeekday(d.start)}</th>
              <td>{formatCount(d.allow)}</td>
              <td>{formatCount(d.review)}</td>
              <td>{formatCount(d.deny)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
