// A control that is drawn but off: a capability the host has not turned on, a feature
// above the plan, a read-only workspace (F-9-7: "change controls stay visible but off,
// with the reason on hover and focus"). Every such control in the console goes through
// this one helper, so each one:
// - stays in the focus order: `aria-disabled="true"`, never the native `disabled`, which
//   takes a control out of the keyboard's reach and hides its reason;
// - is described by its reason (`aria-describedby`): helper text beside the control that
//   shows while it is hovered or focused;
// - refuses activation in its handler (a click, Enter or Space does nothing, and a submit
//   button submits nothing).
// The helper text sits beside the control, not inside it: an off control is drawn at
// 45% opacity, and its reason must stay readable.

import { useId } from 'react';
import type { ReactNode } from 'react';
import { cx } from '../lib/cx';

/** What an off control needs: its ARIA and the helper text to draw beside it. */
export interface OffControl {
  /** `true` while the control is off; set it as the control's `aria-disabled`. */
  readonly 'aria-disabled': true | undefined;
  /** The helper text's id (and any id the control already had), or nothing. */
  readonly 'aria-describedby': string | undefined;
  /** The helper text; `null` when the control is on or has no reason. */
  readonly helper: ReactNode;
}

/**
 * The parts of an off control. `off` says whether it is off now; `reason` is the sentence
 * that says why (shown on hover and focus, read as the control's description).
 * `describedBy` keeps a description the control already had. `shown` draws the text
 * whatever the pointer does (a group that tracks its own hover and focus).
 */
export function useOffControl(off: boolean, reason: ReactNode | undefined, describedBy?: string, shown?: boolean): OffControl {
  return offControl(useId(), off, reason, describedBy, shown);
}

/** `useOffControl` with an id of the caller's: for a group that draws several controls. */
export function offControl(id: string, off: boolean, reason: ReactNode | undefined, describedBy?: string, shown?: boolean): OffControl {
  const why = off && reason !== undefined && reason !== null && reason !== '';
  return {
    'aria-disabled': off || undefined,
    'aria-describedby': cx(describedBy, why && id) || undefined,
    helper: why ? (
      <span id={id} className={cx('off-why', shown && 'shown')} role="tooltip">
        {reason}
      </span>
    ) : null,
  };
}

/** Blocks a click on an off control: no handler runs and a submit button submits nothing. */
export function refuse(e: { preventDefault(): void; stopPropagation(): void }): void {
  e.preventDefault();
  e.stopPropagation();
}

/** Wraps an off control and its helper text, which shows while the control is hovered or focused. */
export function OffWrap({ helper, children }: { readonly helper: ReactNode; readonly children: ReactNode }) {
  if (helper === null) return <>{children}</>;
  return (
    <span className="off-wrap">
      {children}
      {helper}
    </span>
  );
}
