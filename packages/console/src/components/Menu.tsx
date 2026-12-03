// A menu button (WAI-ARIA menu button pattern): Enter, Space or Down opens it on the
// first item, Up on the last; arrows, Home and End move; Enter or Space chooses; Escape
// closes and gives focus back to the button; Tab or a click outside closes it.

import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface MenuItem {
  readonly key: string;
  readonly label: ReactNode;
  readonly detail?: ReactNode;
  /** Set for a choice among several (`menuitemradio`). */
  readonly checked?: boolean;
  readonly disabled?: boolean;
  readonly onSelect: () => void;
}

export interface MenuProps {
  /** The button's content. */
  readonly button: ReactNode;
  readonly label: string;
  readonly items: readonly MenuItem[];
  readonly buttonClassName?: string;
  readonly align?: 'start' | 'end';
}

export function Menu({ button, label, items, buttonClassName, align = 'start' }: MenuProps) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const id = useId();

  const show = (index: number): void => {
    setActive(index);
    setOpen(true);
  };
  const close = (refocus: boolean): void => {
    setOpen(false);
    if (refocus) buttonRef.current?.focus();
  };

  useEffect(() => {
    if (open) itemRefs.current[active]?.focus();
  }, [open, active]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent): void => {
      const t = e.target as Node;
      if (!listRef.current?.contains(t) && !buttonRef.current?.contains(t)) setOpen(false);
    };
    document.addEventListener('mousedown', onDown);
    return () => document.removeEventListener('mousedown', onDown);
  }, [open]);

  const onButtonKey = (e: KeyboardEvent): void => {
    if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      show(0);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      show(items.length - 1);
    }
  };

  const onListKey = (e: KeyboardEvent): void => {
    const n = items.length;
    const move = (i: number): void => {
      e.preventDefault();
      setActive((i + n) % n);
    };
    if (e.key === 'ArrowDown') move(active + 1);
    else if (e.key === 'ArrowUp') move(active - 1);
    else if (e.key === 'Home') move(0);
    else if (e.key === 'End') move(n - 1);
    else if (e.key === 'Escape') {
      e.preventDefault();
      close(true);
    } else if (e.key === 'Tab') close(false);
  };

  const choose = (item: MenuItem): void => {
    if (item.disabled) return;
    item.onSelect();
    close(true);
  };

  return (
    <span className="menu">
      <button
        ref={buttonRef}
        type="button"
        className={buttonClassName}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => (open ? close(false) : show(0))}
        onKeyDown={onButtonKey}
      >
        {button}
      </button>
      {open && (
        <div ref={listRef} id={id} role="menu" tabIndex={-1} aria-label={label} className={cx('menu-list', align === 'end' && 'menu-end')} onKeyDown={onListKey}>
          {items.map((item, i) => (
            <button
              key={item.key}
              ref={(el) => {
                itemRefs.current[i] = el;
              }}
              type="button"
              role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
              aria-checked={item.checked}
              aria-disabled={item.disabled || undefined}
              tabIndex={i === active ? 0 : -1}
              className={cx('menu-item', i === active && 'menu-item-active')}
              onClick={() => choose(item)}
              onMouseEnter={() => setActive(i)}
            >
              <span className="menu-check" aria-hidden="true">
                {item.checked ? '✓' : ''}
              </span>
              <span className="col menu-text">
                <span>{item.label}</span>
                {item.detail !== undefined && <span className="sm">{item.detail}</span>}
              </span>
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
