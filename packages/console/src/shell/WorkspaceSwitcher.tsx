// The workspace switcher in the top bar (Console-Overview). Switching is navigation: each
// workspace is a link to its own address, with a second link that opens it in a new tab,
// so two tabs can show two workspaces and a link always names its workspace (Cloud's
// decision 0002, "Workspaces in the URL"). It is a disclosure of links, not an ARIA
// menu: Tab moves through the links, Escape closes it and gives focus back to the button,
// and a click outside or focus leaving it closes it.

import { useEffect, useId, useRef, useState } from 'react';
import { Link } from 'react-router';
import { cx } from '../lib/cx';
import { shell } from './messages';

/** The colour of a team's mark, in the boards' status names; `info` (blue) is the default. */
export type WorkspaceMarkTone = 'info' | 'ok' | 'warn' | 'bad' | 'grey';

export interface Workspace {
  readonly id: string;
  readonly name: string;
  readonly kind: 'personal' | 'team';
  /** The signed-in person's role in it ("Owner", "Admin", "Member"). */
  readonly role: string;
  /** Its plan ("Teams", "Personal"). */
  readonly plan: string;
  /** Its address in the host's router (`/acme-labs`, `/~maya`), or a full URL. */
  readonly href: string;
  /** A team's mark colour; a Personal workspace's mark is always round and neutral. */
  readonly markTone?: WorkspaceMarkTone;
}

export function WorkspaceMark({ workspace }: { readonly workspace: Workspace }) {
  const personal = workspace.kind === 'personal';
  const tone = personal ? undefined : workspace.markTone;
  return (
    <span className={cx('ws-mark', personal && 'personal', tone !== undefined && tone !== 'info' && tone)} aria-hidden="true">
      {workspace.name.slice(0, 1).toUpperCase()}
    </span>
  );
}

export interface WorkspaceSwitcherProps {
  readonly current: Workspace;
  /** Every workspace of the person, the current one included. */
  readonly workspaces: readonly Workspace[];
  /** Called when the person follows a workspace's link in this tab, before the navigation. */
  readonly onSwitch?: (id: string) => void;
}

export function WorkspaceSwitcher({ current, workspaces, onSwitch }: WorkspaceSwitcherProps) {
  const [open, setOpen] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const id = useId();
  const list = workspaces.some((w) => w.id === current.id) ? workspaces : [current, ...workspaces];

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent): void => {
      const t = e.target as Node;
      if (!panelRef.current?.contains(t) && !buttonRef.current?.contains(t)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent): void => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      setOpen(false);
      buttonRef.current?.focus();
    };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  return (
    <span className="menu">
      <button
        ref={buttonRef}
        type="button"
        className="ws-switch"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
      >
        <WorkspaceMark workspace={current} />
        <span className="sr-only">{shell.switchWorkspace(current.name)}</span>
        <span aria-hidden="true">{current.name}</span>
        <span className="pill ok xs" aria-hidden="true">
          {current.plan}
        </span>
        <span aria-hidden="true" className="chev">
          ⌄
        </span>
      </button>
      {open && (
        <div
          ref={panelRef}
          id={id}
          className="menu-list menu-end menu-wide"
          onBlur={(e) => {
            const next = e.relatedTarget as Node | null;
            if (next !== null && !panelRef.current?.contains(next) && !buttonRef.current?.contains(next)) setOpen(false);
          }}
        >
          <p className="lbl menu-head">{shell.workspaces}</p>
          <ul className="plain-list" aria-label={shell.workspaces}>
            {list.map((w) => {
              const here = w.id === current.id;
              return (
                <li key={w.id} className="menu-row">
                  <Link
                    to={w.href}
                    className="menu-item"
                    aria-current={here ? 'page' : undefined}
                    onClick={(e) => {
                      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
                      onSwitch?.(w.id);
                      setOpen(false);
                    }}
                  >
                    <WorkspaceMark workspace={w} />
                    <span className="col">
                      <span className="strong">{w.name}</span>{' '}
                      <span className="sm">{shell.workspaceLine(w.role, w.plan)}</span>
                    </span>
                    <span className="menu-check push" aria-hidden="true">
                      {here ? '✓' : ''}
                    </span>
                  </Link>
                  <Link to={w.href} target="_blank" rel="noopener" className="menu-newtab" aria-label={shell.openInNewTab(w.name)} title={shell.openInNewTab(w.name)}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
                      <path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" />
                    </svg>
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </span>
  );
}
