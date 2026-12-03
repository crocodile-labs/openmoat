import { useId } from 'react';
import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface CardProps {
  readonly title?: ReactNode;
  readonly sub?: ReactNode;
  /** Shown at the right of the title. */
  readonly aside?: ReactNode;
  /** `flush`: no padding, for a table that runs to the card's edges. */
  readonly flush?: boolean;
  readonly className?: string;
  readonly children?: ReactNode;
}

/** A `.card` section (`.card-flush` for a table), labelled by its `.card-head` title. */
export function Card({ title, sub, aside, flush = false, className, children }: CardProps) {
  const id = useId();
  return (
    <section className={cx('card', flush && 'card-flush', className)} aria-labelledby={title !== undefined ? id : undefined}>
      {title !== undefined && (
        <div className="card-head">
          <div>
            <h2 className="h2" id={id}>
              {title}
            </h2>
            {sub !== undefined && <p className="sm">{sub}</p>}
          </div>
          {aside !== undefined && <div className="push">{aside}</div>}
        </div>
      )}
      {children}
    </section>
  );
}
