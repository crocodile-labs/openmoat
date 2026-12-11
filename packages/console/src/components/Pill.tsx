import type { ReactNode } from 'react';
import type { Verdict } from '../data/types';
import { VERDICT_TONE } from '../lib/calls';
import { cx } from '../lib/cx';
import { common } from '../messages';

export type Tone = 'ok' | 'warn' | 'bad' | 'info' | 'grey';

/** A badge ("Verified", "Owner"): a 20px pill, 12/16 600, on its tone's tint. */
export function Pill({ tone, className, children }: { readonly tone: Tone; readonly className?: string; readonly children: ReactNode }) {
  return <span className={cx('pill', tone, className)}>{children}</span>;
}

/** The badge under the product standard's name: the same Pill. */
export const Badge = Pill;

/** A verdict with its mark: "✕ deny". `fixed` gives every verdict the same width, as in the timelines. */
export function VerdictPill({ verdict, fixed = false }: { readonly verdict: Verdict; readonly fixed?: boolean }) {
  return (
    <Pill tone={VERDICT_TONE[verdict]} {...(fixed ? { className: 'fixed' } : {})}>
      {common.verdict[verdict]}
    </Pill>
  );
}

/** A rule id in a grey mono tag. */
export function RuleTag({ children }: { readonly children: ReactNode }) {
  return <span className="rule-tag">{children}</span>;
}

/** The dashed "to build" tag, for something this console cannot do yet. */
export function ToBuild({ children = common.toBuild }: { readonly children?: ReactNode }) {
  return <span className="tb">{children}</span>;
}
