import { useId } from 'react';
import { cx } from '../lib/cx';

export interface ToggleProps {
  readonly label: string;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
  readonly disabled?: boolean;
}

/** An on/off switch: a `.tg` button with role `switch`, labelled by the text beside it. */
export function Toggle({ label, checked, onChange, disabled = false }: ToggleProps) {
  const id = useId();
  return (
    <span className="row toggle-row">
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-labelledby={id}
        aria-disabled={disabled || undefined}
        className={cx('tg', !checked && 'off', disabled && 'dis')}
        onClick={disabled ? undefined : () => onChange(!checked)}
      />
      <span id={id}>{label}</span>
    </span>
  );
}
