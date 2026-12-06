// A control the boards draw that this host has not turned on (its capability is off):
// shown in place, disabled, with the boards' dashed "Planned" tag, so the page keeps its
// shape and says plainly that the action is not available yet. It never acts.

import type { ReactNode } from 'react';
import { common } from '../messages';
import { Button } from './Button';
import type { ButtonVariant } from './Button';
import { ToBuild } from './Pill';

/** The dashed "Planned" tag. */
export function PlannedTag({ children = common.planned }: { readonly children?: ReactNode }) {
  return <ToBuild>{children}</ToBuild>;
}

/** A disabled button and its "Planned" tag. `label` is the button's text, as the boards write it. */
export function PlannedButton({ label, variant = 'secondary', tag }: { readonly label: string; readonly variant?: ButtonVariant; readonly tag?: ReactNode }) {
  return (
    <span className="row g6 planned-control" data-planned="true">
      <Button variant={variant} disabled title={common.plannedWhy(label)}>
        {label}
      </Button>
      <PlannedTag>{tag ?? common.planned}</PlannedTag>
    </span>
  );
}
