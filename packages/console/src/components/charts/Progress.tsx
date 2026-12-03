import { percent } from '../../lib/format';

/** A thin progress bar; `label` names it for screen readers ("4 of 5 done"). */
export function Progress({ value, max, label }: { readonly value: number; readonly max: number; readonly label: string }) {
  return (
    <span className="progress" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}>
      <span style={{ width: `${percent(value, max)}%` }} />
    </span>
  );
}
