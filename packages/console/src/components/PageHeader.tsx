import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { useBrand } from '../brand';
import { docsHref } from '../lib/href';
import { common } from '../messages';

export interface PageHeaderProps {
  readonly title: ReactNode;
  readonly sub?: ReactNode;
  /**
   * The "?" link beside the title: its topic ("verdicts and rules") and the page under
   * the brand's documentation (`solutions/mcp-servers/`; its start page when left out).
   * No link when the brand has no documentation.
   */
  readonly help?: { readonly topic: string; readonly page?: string };
  readonly actions?: ReactNode;
}

/**
 * The title row of every screen. The title takes focus when the screen opens, so a
 * screen reader announces the new page; `.h1` shows no ring for focus a script moved.
 */
export function PageHeader({ title, sub, help, actions }: PageHeaderProps) {
  const ref = useRef<HTMLHeadingElement>(null);
  const href = docsHref(useBrand().docsUrl, help?.page);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, []);
  return (
    <div className="page-top">
      <div className="col">
        <h1 className="h1" ref={ref} tabIndex={-1}>
          {title}
          {help && href !== null && (
            <a className="help-link" href={href} aria-label={common.learnMore(help.topic)} target="_blank" rel="noreferrer">
              ?
            </a>
          )}
        </h1>
        {sub !== undefined && <p className="sub">{sub}</p>}
      </div>
      {actions !== undefined && <div className="row push">{actions}</div>}
    </div>
  );
}
