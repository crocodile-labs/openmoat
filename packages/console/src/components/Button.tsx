import type { ComponentPropsWithRef, ReactNode } from 'react';
import { cx } from '../lib/cx';
import { OffWrap, refuse, useOffControl } from './OffReason';

export type ButtonVariant = 'primary' | 'secondary' | 'danger' | 'danger-outline' | 'ghost';

/**
 * `md` is the 32px button every page uses; `action` the 36px one of a page's main action
 * ("Invite team members"); `lg` the 44px green one of the sign-in and set-up pages.
 */
export type ButtonSize = 'md' | 'action' | 'lg';

const CLASS: Record<ButtonVariant, string> = {
  primary: 'btn',
  secondary: 'btn2',
  danger: 'btnd',
  'danger-outline': 'btnd2',
  ghost: 'btn2 quiet',
};

export interface ButtonProps extends Omit<ComponentPropsWithRef<'button'>, 'type'> {
  /** Primary (dark grey; green at `lg`), secondary (white, a 1px ring), danger (pale red), danger-outline, or ghost (no ring, no fill). */
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  /** Full width. */
  readonly block?: boolean;
  /** Shows a spinner and refuses clicks until the action finishes. */
  readonly pending?: boolean;
  /**
   * Why a disabled button is off ("Revoke: planned, not available in this workspace
   * yet"): helper text shown on hover and focus, and the button's description.
   */
  readonly reason?: ReactNode;
  readonly type?: 'button' | 'submit';
  readonly children: ReactNode;
}

/**
 * A button in one of the five styles, 32px (36px `action`, 44px `lg`). Its label is a verb and a noun in
 * sentence case ("Edit details"). Pending sets `aria-busy`, which
 * `@openmoat/ui` draws as a spinner before the label. Disabled and pending buttons stay
 * in the focus order (`aria-disabled`, never the native `disabled`) and refuse clicks;
 * a disabled one with a `reason` says why on hover and focus.
 */
export function Button({ variant = 'primary', size = 'md', block = false, pending = false, disabled, reason, className, children, type = 'button', onClick, 'aria-describedby': describedBy, ...rest }: ButtonProps) {
  const inert = Boolean(disabled) || pending;
  const off = useOffControl(inert, disabled ? reason : undefined, describedBy);
  return (
    <OffWrap helper={off.helper}>
      <button
        {...rest}
        type={type}
        className={cx(CLASS[variant], size !== 'md' && size, block && 'btn-block', inert && 'dis', className)}
        aria-disabled={off['aria-disabled']}
        aria-describedby={off['aria-describedby']}
        aria-busy={pending || undefined}
        onClick={inert ? refuse : onClick}
      >
        {children}
      </button>
    </OffWrap>
  );
}
