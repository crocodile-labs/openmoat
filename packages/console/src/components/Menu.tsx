// A menu button (WAI-ARIA menu button pattern): Enter, Space or Down opens it on the
// first item, Up on the last; arrows, Home and End move (over separators); Enter or Space
// chooses; Escape closes and gives focus back to the button; Tab or a click outside closes
// it. An item with `items` opens a sub-menu beside it (SubMenu: ArrowRight or Enter opens,
// ArrowLeft or Escape closes it). The list opens with a short drop and closes with a fade.
//
// The list floats over the page (position: fixed), as the Picker's does, so a table that
// scrolls sideways or a card that clips its contents never cuts it off: below the button,
// or above it near the window's bottom, its edge on the button's (`align`), `--menu-gap`
// away (4px unless a page sets it). A scroll or resize outside it closes it.

import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';
import { usePresence } from '../lib/presence';
import { placeList } from './Picker';
import { SubMenu } from './SubMenu';
import type { SubMenuItem } from './SubMenu';

export interface MenuItem {
  readonly key: string;
  readonly label: ReactNode;
  readonly detail?: ReactNode;
  /** Set for a choice among several (`menuitemradio`). */
  readonly checked?: boolean;
  readonly disabled?: boolean;
  readonly onSelect: () => void;
}

/** A line between groups of items. */
export interface MenuSeparator {
  readonly key: string;
  readonly separator: true;
}

/** An item that opens a sub-menu ("Theme  System ›"): its label, the current value in grey, its items. */
export interface MenuSubmenu {
  readonly key: string;
  readonly label: string;
  readonly value?: ReactNode;
  readonly items: readonly SubMenuItem[];
}

export type MenuEntry = MenuItem | MenuSeparator | MenuSubmenu;

export interface MenuProps {
  /** The button's content. */
  readonly button: ReactNode;
  readonly label: string;
  readonly items: readonly MenuEntry[];
  readonly buttonClassName?: string;
  readonly align?: 'start' | 'end';
  /** Another look for the list (a toolbar filter's: `filter-list`). */
  readonly listClassName?: string;
  /** A small heading over the items (a filter's name). */
  readonly heading?: string;
  /** How a chosen item shows: a tick (the default) or a filled box. */
  readonly check?: 'tick' | 'box';
}

function isSeparator(e: MenuEntry): e is MenuSeparator {
  return 'separator' in e;
}
function isSubmenu(e: MenuEntry): e is MenuSubmenu {
  return 'items' in e;
}

export function Menu({ button, label, items, buttonClassName, align = 'start', listClassName, heading, check = 'tick' }: MenuProps) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const id = useId();
  const presence = usePresence(open);
  // The entries the arrows stop on: every one but a separator.
  const stops = items.flatMap((e, i) => (isSeparator(e) ? [] : [i]));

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

  // Placed from the button before the first paint; written on the node itself, as the
  // Picker does: the console writes no inline style in its markup.
  useLayoutEffect(() => {
    const b = buttonRef.current;
    const l = listRef.current;
    if (!open || b === null || l === null) return;
    const box = l.getBoundingClientRect();
    const gap = Number.parseFloat(getComputedStyle(l).getPropertyValue('--menu-gap'));
    const at = placeList(
      b.getBoundingClientRect(),
      { width: box.width, height: l.scrollHeight || box.height },
      { width: window.innerWidth, height: window.innerHeight },
      align,
      Number.isFinite(gap) ? gap : undefined,
    );
    // No height cap: a sub-menu opens outside the list's box, and a cap would clip it.
    l.style.top = `${String(at.top)}px`;
    l.style.left = `${String(at.left)}px`;
    l.dataset['side'] = at.side;
  }, [open, align]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent): void => {
      const t = e.target as Node;
      if (!listRef.current?.contains(t) && !buttonRef.current?.contains(t)) setOpen(false);
    };
    // A fixed list would stay behind while the page scrolls under it: close instead.
    const onMove = (e: Event): void => {
      if (e.target instanceof Node && listRef.current?.contains(e.target) === true) return;
      setOpen(false);
    };
    document.addEventListener('mousedown', onDown);
    window.addEventListener('scroll', onMove, true);
    window.addEventListener('resize', onMove);
    return () => {
      document.removeEventListener('mousedown', onDown);
      window.removeEventListener('scroll', onMove, true);
      window.removeEventListener('resize', onMove);
    };
  }, [open]);

  const onButtonKey = (e: KeyboardEvent): void => {
    if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      show(stops[0] ?? 0);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      show(stops.at(-1) ?? 0);
    }
  };

  const onListKey = (e: KeyboardEvent): void => {
    const at = stops.indexOf(active);
    const move = (i: number): void => {
      e.preventDefault();
      const n = stops.length;
      setActive(stops[(i + n) % n] ?? 0);
    };
    if (e.key === 'ArrowDown') move(at + 1);
    else if (e.key === 'ArrowUp') move(at - 1);
    else if (e.key === 'Home') move(0);
    else if (e.key === 'End') move(stops.length - 1);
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
        onClick={() => (open ? close(false) : show(stops[0] ?? 0))}
        onKeyDown={onButtonKey}
      >
        {button}
      </button>
      {presence.mounted && (
        <div ref={listRef} id={id} role="menu" tabIndex={-1} aria-label={label} className={cx('menu-list', listClassName)} onKeyDown={onListKey} {...presence.props}>
          {heading !== undefined && (
            <div className="menu-head" aria-hidden="true">
              {heading}
            </div>
          )}
          {items.map((item, i) => {
            if (isSeparator(item)) return <div key={item.key} className="menu-sep" role="separator" />;
            if (isSubmenu(item)) {
              return (
                <SubMenu
                  key={item.key}
                  label={item.label}
                  value={item.value}
                  items={item.items}
                  side={align === 'end' ? 'start' : 'end'}
                  rowClassName={cx('menu-item', i === active && 'menu-item-active')}
                  rowTabIndex={i === active ? 0 : -1}
                  rowRef={(el) => {
                    itemRefs.current[i] = el;
                  }}
                  onRowHover={() => setActive(i)}
                  onDone={() => close(true)}
                />
              );
            }
            return (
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
                {check === 'box' ? (
                  <span className={cx('menu-box', item.checked === true && 'on')} aria-hidden="true" />
                ) : (
                  <span className="menu-check" aria-hidden="true">
                    {item.checked ? '✓' : ''}
                  </span>
                )}
                <span className="col">
                  <span>{item.label}</span>
                  {item.detail !== undefined && <span className="sm">{item.detail}</span>}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </span>
  );
}
