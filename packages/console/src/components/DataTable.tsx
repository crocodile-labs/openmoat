import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface Column<T> {
  readonly key: string;
  readonly header: ReactNode;
  readonly cell: (row: T) => ReactNode;
  /** Classes for this column's cells (`mono`, `faint`, `nowrap`, `clip`). */
  readonly className?: string;
}

export interface DataTableProps<T> {
  readonly columns: readonly Column<T>[];
  readonly rows: readonly T[] | undefined;
  readonly rowKey: (row: T) => string;
  /** Read by screen readers as the table's name. */
  readonly caption: string;
  readonly loading?: boolean;
  /** How many skeleton rows to show while loading: about the page's usual row count. */
  readonly skeletonRows?: number;
  /** Shown in one row when there are no rows. */
  readonly empty?: ReactNode;
  readonly selectedKey?: string | null;
  readonly rowClassName?: (row: T) => string | undefined;
  /** `normal`: 52px rows; `compact`: the 44px rows of the live tables; `tall`: the 64px rows of two lines. */
  readonly density?: 'compact' | 'normal' | 'tall';
  readonly showHeader?: boolean;
  readonly className?: string;
}

/** A `.tbl` table with a header band, skeleton rows while loading, and an empty row. */
export function DataTable<T>({
  columns,
  rows,
  rowKey,
  caption,
  loading = false,
  skeletonRows = 6,
  empty,
  selectedKey,
  rowClassName,
  density = 'normal',
  showHeader = true,
  className,
}: DataTableProps<T>) {
  const body = (() => {
    if (loading || rows === undefined) {
      return Array.from({ length: skeletonRows }, (_, i) => (
        <tr key={`skel-${i}`} aria-hidden="true">
          {columns.map((c) => (
            <td key={c.key}>
              <span className="skel" />
            </td>
          ))}
        </tr>
      ));
    }
    if (rows.length === 0) {
      return (
        <tr>
          <td colSpan={columns.length} className="empty-row">
            {empty}
          </td>
        </tr>
      );
    }
    return rows.map((row) => {
      const key = rowKey(row);
      const selected = selectedKey === key;
      return (
        <tr key={key} className={cx(selected && 'sel', rowClassName?.(row))} aria-selected={selected || undefined}>
          {columns.map((c) => (
            <td key={c.key} className={c.className}>
              {c.cell(row)}
            </td>
          ))}
        </tr>
      );
    });
  })();
  return (
    <table className={cx('tbl', density === 'tall' && 'tall', density === 'compact' && 'compact', className)} aria-busy={loading || undefined}>
      <caption className="sr-only">{caption}</caption>
      {showHeader && (
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c.key} scope="col">
                {c.header}
              </th>
            ))}
          </tr>
        </thead>
      )}
      <tbody>{body}</tbody>
    </table>
  );
}
