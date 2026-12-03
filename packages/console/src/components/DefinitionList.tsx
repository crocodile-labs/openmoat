import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface Definition {
  readonly term: string;
  readonly detail: ReactNode;
  readonly mono?: boolean;
}

/** A `.kv` definition list; `columns` lays the pairs out across, as on Console-SessionDetail. */
export function DefinitionList({ items, layout = 'rows', className }: { readonly items: readonly Definition[]; readonly layout?: 'rows' | 'columns'; readonly className?: string }) {
  return (
    <dl className={cx(layout === 'rows' ? 'kv' : 'kv-columns', className)}>
      {items.map((d) =>
        layout === 'rows' ? (
          <div className="kv-pair" key={d.term}>
            <dt>{d.term}</dt>
            <dd className={cx(d.mono && 'mono')}>{d.detail}</dd>
          </div>
        ) : (
          <div key={d.term}>
            <dt>{d.term}</dt>
            <dd className={cx(d.mono && 'mono')}>{d.detail}</dd>
          </div>
        ),
      )}
    </dl>
  );
}
