// A control the boards draw that this host has not turned on (its capability is off):
// shown in place, off, with the boards' dashed "Planned" tag, so the page keeps its
// shape and says plainly that the action is not available yet. It never acts; it stays
// focusable and says why on hover and focus (OffReason).

import type { ReactNode } from 'react';
import { common } from '../messages';
import { Button } from './Button';
import type { ButtonVariant } from './Button';
import { ToBuild } from './Pill';

/** The dashed "Planned" tag. */
export function PlannedTag({ children = common.planned }: { readonly children?: ReactNode }) {
  return <ToBuild>{children}</ToBuild>;
}

/**
 * A disabled button and its "Planned" tag. `label` is the button's text, as the boards
 * write it; `reason` says why it is planned or what it will do (default: that it is
 * planned).
 */
export function PlannedButton({ label, variant = 'secondary', tag, reason }: { readonly label: string; readonly variant?: ButtonVariant; readonly tag?: ReactNode; readonly reason?: string }) {
  return (
    <span className="row g6 planned-control" data-planned="true">
      <Button variant={variant} disabled reason={reason ?? common.plannedWhy(label)}>
        {label}
      </Button>
      <PlannedTag>{tag ?? common.planned}</PlannedTag>
    </span>
  );
}
