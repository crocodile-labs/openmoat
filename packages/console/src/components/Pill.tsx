import type { ReactNode } from 'react';
import type { Verdict } from '../data/types';
import { VERDICT_TONE } from '../lib/calls';
import { cx } from '../lib/cx';
import { common } from '../messages';

export type Tone = 'ok' | 'warn' | 'bad' | 'info' | 'grey';

export function Pill({ tone, className, children }: { readonly tone: Tone; readonly className?: string; readonly children: ReactNode }) {
  return <span className={cx('pill', tone, className)}>{children}</span>;
}

/** A verdict with its mark: "✕ deny". `fixed` gives every verdict the same width, as in the timelines. */
export function VerdictPill({ verdict, fixed = false }: { readonly verdict: Verdict; readonly fixed?: boolean }) {
  return (
    <Pill tone={VERDICT_TONE[verdict]} className={cx('verdict-pill', fixed && 'verdict-fixed')}>
      {common.verdict[verdict]}
    </Pill>
  );
}

/** A rule id in a grey mono tag. */
export function RuleTag({ children }: { readonly children: ReactNode }) {
  return <span className="rule-tag mono">{children}</span>;
}

/** The boards' dashed "to build" tag, for something this console cannot do yet. */
export function ToBuild({ children = common.toBuild }: { readonly children?: ReactNode }) {
  return <span className="tb">{children}</span>;
}
