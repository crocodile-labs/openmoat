// The command palette (F-0-5): a modal dialog with one combobox over grouped results.
// The first result is selected; Up and Down move, Enter opens, ⌘/Ctrl+Enter opens in a
// new tab, Escape closes. Focus stays in the dialog while it is open (Tab goes nowhere
// else) and returns to where it was when it closes. A query with no results says so.

import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface PaletteItem {
  readonly key: string;
  readonly title: string;
  readonly detail: string;
  /** An SVG path in a 24×24 box, drawn as an outline icon. */
  readonly icon: string;
  /** Where it goes, for ⌘Enter (a new tab). */
  readonly href: string;
  readonly onOpen: () => void;
  /** Its title in the code face (a session's `cmd#5be1c0`). */
  readonly mono?: boolean;
}

export interface PaletteGroup {
  readonly name: string;
  readonly items: readonly PaletteItem[];
}

export interface CommandPaletteProps {
  readonly open: boolean;
  readonly onClose: () => void;
  readonly query: string;
  readonly onQueryChange: (q: string) => void;
  readonly groups: readonly PaletteGroup[];
  /** Opens an item in a new tab (⌘/Ctrl+Enter). */
  readonly onOpenInNewTab: (item: PaletteItem) => void;
  readonly labels: {
    readonly dialog: string;
    readonly input: string;
    readonly results: string;
    readonly esc: string;
    readonly enterKey: string;
    readonly footer: ReactNode;
  };
  /** Shown in place of the results when there are none. */
  readonly empty: ReactNode;
}

export function CommandPalette({ open, onClose, query, onQueryChange, groups, onOpenInNewTab, labels, empty }: CommandPaletteProps) {
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const returnTo = useRef<HTMLElement | null>(null);
  const listId = useId();
  const shown = groups.filter((g) => g.items.length > 0);
  const flat = shown.flatMap((g) => g.items);
  const count = flat.length;

  useEffect(() => {
    if (!open) return;
    returnTo.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    inputRef.current?.focus();
    return () => returnTo.current?.focus();
  }, [open]);

  if (!open) return null;

  const current = count === 0 ? undefined : flat[Math.min(active, count - 1)];
  const onKey = (e: KeyboardEvent): void => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (count > 0) setActive((i) => (i + (e.key === 'ArrowDown' ? 1 : -1) + count) % count);
    } else if (e.key === 'Enter' && current) {
      e.preventDefault();
      if (e.metaKey || e.ctrlKey) {
        onOpenInNewTab(current);
        return;
      }
      current.onOpen();
      onClose();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    } else if (e.key === 'Tab') {
      // The input is the dialog's one stop: focus stays in the palette.
      e.preventDefault();
    }
  };

  return (
    <div className="palette-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()} role="presentation">
      <div role="dialog" aria-modal="true" aria-label={labels.dialog} className="palette">
        <div className="palette-input">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true">
            <path d="M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4" />
          </svg>
          <input
            ref={inputRef}
            type="search"
            role="combobox"
            aria-label={labels.input}
            placeholder={labels.input}
            aria-expanded={count > 0}
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={current ? `${listId}-${current.key}` : undefined}
            value={query}
            onChange={(e) => {
              setActive(0);
              onQueryChange(e.target.value);
            }}
            onKeyDown={onKey}
            autoComplete="off"
            spellCheck={false}
          />
          <kbd className="kbd">{labels.esc}</kbd>
        </div>
        <div className="palette-list" id={listId} role="listbox" aria-label={labels.results}>
          {shown.map((g) => (
            <div role="group" aria-label={g.name} key={g.name}>
              <div className="palette-group" aria-hidden="true">
                {g.name}
              </div>
              {g.items.map((item) => {
                const i = flat.indexOf(item);
                const selected = item === current;
                return (
                  <div
                    key={item.key}
                    id={`${listId}-${item.key}`}
                    role="option"
                    aria-selected={selected}
                    tabIndex={-1}
                    className={cx('palette-item', selected && 'palette-item-active')}
                    onMouseEnter={() => setActive(i)}
                    onClick={(e) => {
                      if (e.metaKey || e.ctrlKey) {
                        onOpenInNewTab(item);
                        return;
                      }
                      item.onOpen();
                      onClose();
                    }}
                    onKeyDown={onKey}
                  >
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                      <path d={item.icon} />
                    </svg>
                    <span className={cx(item.mono && 'mono')}>{item.title}</span>
                    <span className="meta">{item.detail}</span>
                    {selected && (
                      <kbd className="kbd" aria-hidden="true">
                        {labels.enterKey}
                      </kbd>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
        {count === 0 && empty}
        <div className="palette-foot" aria-hidden="true">
          {labels.footer}
        </div>
      </div>
    </div>
  );
}
