import { useId } from 'react';
import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import { OffWrap, refuse, useOffControl } from './OffReason';

export interface ToggleProps {
  readonly label: string;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
  readonly disabled?: boolean;
  /** Why a disabled switch is off: shown on hover and focus, and read as its description. */
  readonly reason?: ReactNode;
}

/**
 * An on/off switch: a `.tg` button with role `switch`, labelled by the text beside it. A
 * disabled one stays focusable (`aria-disabled`) and refuses to change.
 */
export function Toggle({ label, checked, onChange, disabled = false, reason }: ToggleProps) {
  const id = useId();
  const off = useOffControl(disabled, reason);
  return (
    <span className="row">
      <OffWrap helper={off.helper}>
        <button
          type="button"
          role="switch"
          aria-checked={checked}
          aria-labelledby={id}
          aria-disabled={off['aria-disabled']}
          aria-describedby={off['aria-describedby']}
          className={cx('tg', !checked && 'off', disabled && 'dis')}
          onClick={disabled ? refuse : () => onChange(!checked)}
        />
      </OffWrap>
      <span id={id}>{label}</span>
    </span>
  );
}
