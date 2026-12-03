import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import { Sparkline } from './charts/Sparkline';

export interface KpiTileProps {
  readonly label: ReactNode;
  readonly value: ReactNode;
  readonly foot?: ReactNode;
  /** The value's colour: deny red, review amber, info blue, ok green; `none` greys a "—". */
  readonly tone?: 'bad' | 'warn' | 'info' | 'ok' | 'none';
  readonly spark?: readonly number[];
  readonly sparkLabel?: string;
}

/** A number tile: label, big value, foot line, and an optional sparkline. */
export function KpiTile({ label, value, foot, tone, spark, sparkLabel }: KpiTileProps) {
  return (
    <div className="kpi">
      <span className="kpi-label">{label}</span>
      <span className={cx('kpi-value', tone)}>{value}</span>
      {foot !== undefined && <span className="kpi-foot">{foot}</span>}
      {spark && spark.length > 1 && <Sparkline values={spark} label={sparkLabel ?? ''} {...(tone === 'bad' || tone === 'warn' ? { tone } : {})} />}
    </div>
  );
}

/** A tile-shaped skeleton while the numbers load. */
export function KpiSkeleton() {
  return (
    <div className="skel-tile" aria-hidden="true">
      <span className="skel short" />
      <span className="skel num" />
      <span className="skel" />
    </div>
  );
}
