// A short note after an action ("Role saved"), dark at the top right: its line and an
// optional quieter one, an icon first for a warning, an error or a note (a success is its
// words alone), and × to dismiss it. It drops in over 200ms and is read out as a status
// (an error as an alert). Several stack in a ToastStack, the first on top. The host
// decides how long each stays.

import type { ReactNode } from 'react';
import { cx } from '../lib/cx';
import { parts } from '../messages';
import { Icon } from '../shell/icons';
import type { IconName } from '../shell/icons';

export type ToastTone = 'ok' | 'info' | 'warn' | 'bad';

const TONE_ICON: Record<ToastTone, IconName | null> = { ok: null, info: 'info', warn: 'alert', bad: 'alert' };

export interface ToastProps {
  readonly title: ReactNode;
  readonly sub?: ReactNode;
  readonly tone?: ToastTone;
  /** Shows × and runs on it. */
  readonly onClose?: () => void;
}

export function Toast({ title, sub, tone = 'ok', onClose }: ToastProps) {
  const icon = TONE_ICON[tone];
  return (
    <div className={cx('toast', tone !== 'ok' && tone)} role={tone === 'bad' ? 'alert' : 'status'}>
      {icon !== null && (
        <span className="toast-icon" aria-hidden="true">
          <Icon name={icon} size={16} />
        </span>
      )}
      <span className="toast-text">
        <span className="toast-title">{title}</span>
        {sub !== undefined && <span className="toast-sub">{sub}</span>}
      </span>
      {onClose && (
        <button type="button" className="icon-btn" aria-label={parts.close} onClick={onClose}>
          <Icon name="x" size={14} />
        </button>
      )}
    </div>
  );
}

/** Where toasts stack: the top right of the window, under the top bar. */
export function ToastStack({ children }: { readonly children?: ReactNode }) {
  return <div className="toast-stack">{children}</div>;
}
