import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { copyText } from '../lib/clipboard';
import { cx } from '../lib/cx';
import { common } from '../messages';

export interface CommandLine {
  readonly command: string;
  /** Shown dimmed after the command, as a shell comment. Not copied. */
  readonly comment?: string;
}

export interface CommandBoxProps {
  readonly lines: readonly CommandLine[];
  /** `primary`: a green Copy button, as on the enrol and connect boards. */
  readonly copy?: 'dark' | 'primary';
  /** `compact`: the 40px bar in a page header. `large`: the connect panel. */
  readonly size?: 'compact' | 'normal' | 'large';
  /** Something between the command and the Copy button (a "to build" tag). */
  readonly extra?: ReactNode;
  readonly label?: string;
  readonly className?: string;
}

/** A dark command block with a `$` prompt per line and a Copy button that copies the commands only. */
export function CommandBox({ lines, copy = 'dark', size = 'normal', extra, label, className }: CommandBoxProps) {
  const [state, setState] = useState<'idle' | 'done' | 'failed'>('idle');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);
  const onCopy = async (): Promise<void> => {
    const ok = await copyText(lines.map((l) => l.command).join('\n'));
    setState(ok ? 'done' : 'failed');
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setState('idle'), 1600);
  };
  const word = state === 'done' ? common.copied : state === 'failed' ? common.copyFailed : common.copy;
  return (
    <div className={cx('code', size === 'large' && 'lg', size === 'compact' && 'compact', className)} role="group" aria-label={label}>
      <pre className="code-text">
        {lines.map((l, i) => (
          <span key={i} className="code-line">
            <span className="p" aria-hidden="true">
              ${' '}
            </span>
            {l.command}
            {l.comment !== undefined && <span className="d">{`  # ${l.comment}`}</span>}
          </span>
        ))}
      </pre>
      {extra}
      <button type="button" className={cx('cp', copy === 'primary' && 'primary')} data-done={state === 'done' ? '' : undefined} onClick={() => void onCopy()} aria-live="polite">
        {word}
      </button>
    </div>
  );
}
