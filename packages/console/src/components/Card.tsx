import { useId } from 'react';
import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface CardProps {
  /** The card's 16/22 700 title; the card is named by it. */
  readonly title?: ReactNode;
  /** One grey line under the title. */
  readonly sub?: ReactNode;
  /** Shown at the right of the title. */
  readonly aside?: ReactNode;
  /** `flush`: no padding, for a table or rows that run to the card's edges (the title then sits over a line). */
  readonly flush?: boolean;
  /** The card's name when it has no title. */
  readonly label?: string;
  /** The card's last row: its one button (Edit) at the bottom left. */
  readonly foot?: ReactNode;
  readonly className?: string;
  readonly children?: ReactNode;
}

/**
 * The card: a hairline border, 12px corners, 24px inside (`.card`, `.card.flush` for a
 * table), labelled by its `.card-head` title. A record or settings page is a column of
 * them, each a title, its read-only rows (DetailRows) and one Edit button in `foot`.
 */
export function Card({ title, sub, aside, flush = false, label, foot, className, children }: CardProps) {
  const id = useId();
  const head = title !== undefined;
  return (
    <section className={cx('card', flush && 'flush', className)} aria-labelledby={head ? id : undefined} aria-label={head ? undefined : label}>
      {head && (
        <div className="card-head">
          <div className="grow">
            <h2 className="h2" id={id}>
              {title}
            </h2>
            {sub !== undefined && <p className="sub">{sub}</p>}
          </div>
          {aside}
        </div>
      )}
      {children}
      {foot !== undefined && <div className="card-foot">{foot}</div>}
    </section>
  );
}
