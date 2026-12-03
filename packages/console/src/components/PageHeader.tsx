import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { common } from '../messages';

export interface PageHeaderProps {
  readonly title: ReactNode;
  readonly sub?: ReactNode;
  /** The topic of the "?" link beside the title ("verdicts and rules"). */
  readonly help?: { readonly topic: string; readonly href: string };
  readonly actions?: ReactNode;
}

/**
 * The title row of every screen. The title takes focus when the screen opens, so a
 * screen reader announces the new page; `.h1` shows no ring for focus a script moved.
 */
export function PageHeader({ title, sub, help, actions }: PageHeaderProps) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, []);
  return (
    <div className="row page-top">
      <div className="col page-titles">
        <h1 className="h1" ref={ref} tabIndex={-1}>
          {title}
          {help && (
            <a className="help-link" href={help.href} aria-label={common.learnMore(help.topic)} target="_blank" rel="noreferrer">
              ?
            </a>
          )}
        </h1>
        {sub !== undefined && <p className="sub">{sub}</p>}
      </div>
      {actions !== undefined && <div className="row push page-actions">{actions}</div>}
    </div>
  );
}
