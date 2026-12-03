import type { ComponentPropsWithRef, ReactNode } from 'react';
import { cx } from '../lib/cx';

export type ButtonVariant = 'primary' | 'secondary' | 'danger' | 'danger-outline';

const CLASS: Record<ButtonVariant, string> = {
  primary: 'btn',
  secondary: 'btn2',
  danger: 'btnd',
  'danger-outline': 'btnd2',
};

export interface ButtonProps extends Omit<ComponentPropsWithRef<'button'>, 'type'> {
  readonly variant?: ButtonVariant;
  /** Shows a spinner and refuses clicks until the action finishes. */
  readonly pending?: boolean;
  readonly type?: 'button' | 'submit';
  readonly children: ReactNode;
}

/**
 * A button in one of the boards' four styles. Pending sets `aria-busy`, which
 * `@openmoat/ui` draws as a spinner before the label. Disabled and pending buttons stay
 * in the focus order and ignore clicks.
 */
export function Button({ variant = 'primary', pending = false, disabled, className, children, type = 'button', onClick, ...rest }: ButtonProps) {
  const inert = Boolean(disabled) || pending;
  return (
    <button
      {...rest}
      type={type}
      className={cx(CLASS[variant], inert && 'dis', className)}
      aria-disabled={inert || undefined}
      aria-busy={pending || undefined}
      onClick={inert ? undefined : onClick}
    >
      {children}
    </button>
  );
}
