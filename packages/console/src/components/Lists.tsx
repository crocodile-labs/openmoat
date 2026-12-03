// The small lists of the overview and analytics boards: "Top …" cards and the "What
// needs attention" rows.

import { Link } from 'react-router';
import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface TopRow {
  readonly key: string;
  readonly value: string;
}

/** A "Top rules / agents / machines / tools" card: name on the left, count on the right. */
export function TopList({ title, rows, mono = false, note, loading = false, rowsWhileLoading = 4 }: { readonly title: string; readonly rows: readonly TopRow[]; readonly mono?: boolean; readonly note?: ReactNode; readonly loading?: boolean; readonly rowsWhileLoading?: number }) {
  return (
    <section className="card top-list" aria-label={title}>
      <h2 className="h2">{title}</h2>
      <ul className="plain-list">
        {loading
          ? Array.from({ length: rowsWhileLoading }, (_, i) => (
              <li key={i} aria-hidden="true">
                <span className="skel" />
              </li>
            ))
          : rows.map((r) => (
              <li key={r.key}>
                <span className={cx('top-name', mono && 'mono')}>{r.key}</span>
                <span className="mono top-value">{r.value}</span>
              </li>
            ))}
      </ul>
      {note !== undefined && <p className="top-note">{note}</p>}
    </section>
  );
}

export interface AttentionRow {
  readonly key: string;
  readonly label: string;
  readonly value: string;
  readonly tone: 'bad' | 'warn' | 'info';
  /** A console path; without one the row is not a link. */
  readonly to?: string;
}

const TILE_TONE = { bad: 'deny', warn: 'review', info: 'info' } as const;

/** The coloured "What needs attention" rows (`.tiles.compact`), each a link to where it is handled. */
export function AttentionList({ rows }: { readonly rows: readonly AttentionRow[] }) {
  return (
    <ul className="tiles compact plain-list">
      {rows.map((r) => (
        <li key={r.key}>
          {r.to !== undefined ? (
            <Link className={cx('tile', TILE_TONE[r.tone])} to={r.to}>
              <span>{r.label}</span>
              <b>{r.value}</b>
            </Link>
          ) : (
            <div className={cx('tile', TILE_TONE[r.tone])}>
              <span>{r.label}</span>
              <b>{r.value}</b>
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}
