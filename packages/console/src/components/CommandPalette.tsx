// The "Find…" palette (Console-CommandPalette): a modal dialog with one combobox. Up and
// Down move through the options, Enter opens one, ⌘/Ctrl+Enter copies an option's
// command, Escape closes. Focus stays in the input while it is open and returns to where
// it was when it closes.

import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface PaletteItem {
  readonly key: string;
  readonly title: string;
  readonly detail: string;
  /** The short text in the coloured square ("▣", "?", "LW"). */
  readonly icon: string;
  /** `.palette-icon`'s colour; `grey` is its default, `prompt` a command on dark. */
  readonly tone: 'info' | 'warn' | 'ok' | 'grey' | 'person' | 'prompt';
  readonly onOpen: () => void;
  /** When set, ⌘/Ctrl+Enter copies this command instead of opening. */
  readonly copy?: string;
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
  readonly onCopy: (text: string) => void;
  readonly labels: {
    readonly dialog: string;
    readonly input: string;
    readonly esc: string;
    readonly hintEnterShort: string;
    readonly hintCopyShort: string;
    readonly footer: readonly ReactNode[];
    readonly footerAside: ReactNode;
    readonly empty: string;
  };
}

export function CommandPalette({ open, onClose, query, onQueryChange, groups, onCopy, labels }: CommandPaletteProps) {
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const returnTo = useRef<HTMLElement | null>(null);
  const listId = useId();
  const flat = groups.flatMap((g) => g.items);
  const count = flat.length;

  useEffect(() => {
    if (!open) return;
    returnTo.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    inputRef.current?.focus();
    return () => returnTo.current?.focus();
  }, [open]);

  if (!open) return null;

  // Each group's first index in the flat list, so an option knows its own place.
  const starts = groups.reduce<number[]>((acc, _g, i) => [...acc, i === 0 ? 0 : (acc[i - 1] ?? 0) + (groups[i - 1]?.items.length ?? 0)], []);

  const current = flat[Math.min(active, count - 1)];
  const onKey = (e: KeyboardEvent): void => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (count > 0) setActive((i) => (i + (e.key === 'ArrowDown' ? 1 : -1) + count) % count);
    } else if (e.key === 'Enter' && current) {
      e.preventDefault();
      if ((e.metaKey || e.ctrlKey) && current.copy !== undefined) {
        onCopy(current.copy);
        return;
      }
      current.onOpen();
      onClose();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'Tab') {
      e.preventDefault();
    }
  };

  return (
    <div className="palette-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()} role="presentation">
      <div role="dialog" aria-modal="true" aria-label={labels.dialog} className="palette">
        <div className="palette-input">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="M20 20l-3.5-3.5" />
          </svg>
          <input
            ref={inputRef}
            role="combobox"
            aria-label={labels.input}
            aria-expanded="true"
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
        <div className="palette-list" id={listId} role="listbox" aria-label={labels.dialog}>
          {count === 0 && <p className="sm">{labels.empty}</p>}
          {groups.map((g, gi) =>
            g.items.length === 0 ? null : (
              <div role="group" aria-label={g.name} key={g.name}>
                <p className="lbl palette-group" aria-hidden="true">
                  {g.name}
                </p>
                {g.items.map((item, ii) => {
                  const i = (starts[gi] ?? 0) + ii;
                  const selected = i === active;
                  return (
                    <div
                      key={item.key}
                      id={`${listId}-${item.key}`}
                      role="option"
                      aria-selected={selected}
                      tabIndex={-1}
                      className={cx('palette-item', selected && 'palette-item-active')}
                      onMouseEnter={() => setActive(i)}
                      onClick={() => {
                        item.onOpen();
                        onClose();
                      }}
                      onKeyDown={onKey}
                    >
                      <span className={cx('palette-icon', item.tone !== 'grey' && item.tone)} aria-hidden="true">
                        {item.icon}
                      </span>
                      <span className="col">
                        <span>{item.title}</span>
                        <span className="sm">{item.detail}</span>
                      </span>
                      <span className="mono small faint">{selected ? (item.copy !== undefined ? labels.hintCopyShort : labels.hintEnterShort) : ''}</span>
                    </div>
                  );
                })}
              </div>
            ),
          )}
        </div>
        <div className="palette-foot">
          {labels.footer.map((f, i) => (
            <span key={i}>{f}</span>
          ))}
          <span className="push">{labels.footerAside}</span>
        </div>
      </div>
    </div>
  );
}
