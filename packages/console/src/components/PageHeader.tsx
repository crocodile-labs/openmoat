import { useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { useLocation } from 'react-router';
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

/** The navigation whose heading took focus, while that heading is still on the page: another heading of the same navigation does not take it again. */
let focusedFor: { readonly key: string; readonly heading: HTMLElement } | null = null;

/**
 * Whether a heading may take focus now: never while a modal dialog is open or holds the
 * focus, and never when the person is already working inside the page (a field, a
 * button): only where a navigation left the focus (the page, the nav, the top bar).
 */
export function mayTakeFocus(heading: HTMLElement): boolean {
  if (document.querySelector('[role="dialog"][aria-modal="true"], dialog[open]') !== null) return false;
  const active = document.activeElement;
  if (active === null || active === document.body || active === heading) return true;
  if (active.closest('[role="dialog"], dialog') !== null) return false;
  const main = heading.closest('main');
  return main === null || !main.contains(active);
}

/**
 * The title row of every screen. The title takes focus when a navigation brings the
 * screen in, so a screen reader announces the new page; `.h1` shows no ring for focus a
 * script moved. It never pulls focus out of an open dialog or away from a control the
 * person is using, for instance when the page finishes loading after a dialog opened.
 */
export function PageHeader({ title, sub, help, actions }: PageHeaderProps) {
  const ref = useRef<HTMLHeadingElement>(null);
  const { key } = useLocation();
  const href = docsHref(useBrand().docsUrl, help?.page);
  useEffect(() => {
    const heading = ref.current;
    if (heading === null || (focusedFor?.key === key && focusedFor.heading.isConnected) || !mayTakeFocus(heading)) return;
    focusedFor = { key, heading };
    heading.focus({ preventScroll: true });
  }, [key]);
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
