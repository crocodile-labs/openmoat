import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface BannerProps {
  readonly tone: 'ok' | 'warn' | 'bad' | 'info';
  /** `alert` for a result the person must notice now; `status` for a quiet update. */
  readonly role?: 'alert' | 'status';
  readonly className?: string;
  readonly children: ReactNode;
}

/** A `.bn` banner. */
export function Banner({ tone, role, className, children }: BannerProps) {
  return (
    <div className={cx('bn', tone, className)} role={role}>
      {children}
    </div>
  );
}
