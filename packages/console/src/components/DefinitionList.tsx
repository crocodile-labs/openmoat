import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import { DetailRows } from './Parts';

export interface Definition {
  readonly term: string;
  readonly detail: ReactNode;
  readonly mono?: boolean;
}

/**
 * Terms and their details. `rows` (the default) is DetailRows: a record's `label | value`
 * rows, the label column 200px, "Not set" for a missing value. `columns` lays the pairs
 * out across, as on a session's detail.
 */
export function DefinitionList({ items, layout = 'rows', className }: { readonly items: readonly Definition[]; readonly layout?: 'rows' | 'columns'; readonly className?: string }) {
  if (layout === 'rows') {
    return <DetailRows rows={items.map((d) => ({ label: d.term, value: d.detail, mono: d.mono ?? false, key: d.term }))} {...(className !== undefined ? { className } : {})} />;
  }
  return (
    <dl className={cx('kv-columns', className)}>
      {items.map((d) => (
        <div key={d.term}>
          <dt>{d.term}</dt>
          <dd className={cx(d.mono && 'mono')}>{d.detail}</dd>
        </div>
      ))}
    </dl>
  );
}
