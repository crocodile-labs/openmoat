// A menu row that opens a sub-menu beside it ("Theme  System ›" → Light, Dark, System):
// the row shows its label, the current value in grey and a chevron. ArrowRight, Enter or
// Space opens it on its checked item (else its first); the arrows, Home and End move;
// Enter or Space chooses; ArrowLeft or Escape closes it and gives focus back to the row,
// leaving the menu around it open; Tab closes it and lets the menu move on. Hovering the
// row opens it too. Used by Menu and by the shell's menus.

import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';
import { usePresence } from '../lib/presence';
import { Icon } from '../shell/icons';
import type { IconName } from '../shell/icons';

export interface SubMenuItem {
  readonly key: string;
  readonly label: ReactNode;
  /** Set for a choice among several (`menuitemradio`): the chosen one is ticked. */
  readonly checked?: boolean;
  readonly onSelect: () => void;
}

export interface SubMenuProps {
  /** The row's label ("Theme"); also the sub-menu's name. */
  readonly label: string;
  /** The current value, in grey after the label ("System"). */
  readonly value?: ReactNode;
  readonly icon?: IconName;
  readonly items: readonly SubMenuItem[];
  /** Which side the sub-menu opens on: after the row (`end`, the default) or before it (`start`, for a menu at the window's right edge). */
  readonly side?: 'start' | 'end';
  /** The row's class: `shell-menu-item` in the shell's menus, `menu-item` in a Menu. */
  readonly rowClassName?: string;
  readonly rowRef?: (el: HTMLButtonElement | null) => void;
  readonly rowTabIndex?: number;
  readonly onRowHover?: () => void;
  /** After a choice: left out, the sub-menu closes and the row keeps focus; given, it runs instead (a Menu closes itself). */
  readonly onDone?: () => void;
}

export function SubMenu({ label, value, icon, items, side = 'end', rowClassName = 'shell-menu-item', rowRef, rowTabIndex, onRowHover, onDone }: SubMenuProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const wrap = useRef<HTMLDivElement>(null);
  const row = useRef<HTMLButtonElement | null>(null);
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  // Opened from the keyboard: focus moves into it. Opened by hovering: it does not.
  const focusIn = useRef(false);
  const presence = usePresence(open);

  const start = (): number => Math.max(0, items.findIndex((i) => i.checked === true));
  const show = (withFocus: boolean): void => {
    focusIn.current = withFocus;
    setActive(start());
    setOpen(true);
  };
  const hide = (refocus: boolean): void => {
    setOpen(false);
    if (refocus) row.current?.focus();
  };

  useEffect(() => {
    if (open && focusIn.current) refs.current[active]?.focus();
  }, [open, active]);

  const choose = (item: SubMenuItem): void => {
    item.onSelect();
    if (onDone) {
      setOpen(false);
      onDone();
    } else hide(true);
  };

  const onRowKey = (e: KeyboardEvent<HTMLButtonElement>): void => {
    if (e.key === 'ArrowRight' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      e.stopPropagation();
      show(true);
    }
  };

  const onListKey = (e: KeyboardEvent<HTMLDivElement>): void => {
    const n = items.length;
    const move = (i: number): void => {
      focusIn.current = true;
      setActive((i + n) % n);
    };
    if (e.key === 'ArrowDown') move(active + 1);
    else if (e.key === 'ArrowUp') move(active - 1);
    else if (e.key === 'Home') move(0);
    else if (e.key === 'End') move(n - 1);
    else if (e.key === 'ArrowLeft' || e.key === 'Escape') hide(true);
    else if (e.key === 'Enter' || e.key === ' ') {
      const item = items[active];
      if (item) choose(item);
    } else if (e.key === 'Tab') {
      setOpen(false);
      return;
    } else return;
    e.preventDefault();
    // The keys stay here: the menu around it neither moves nor closes.
    e.stopPropagation();
  };

  return (
    <div
      ref={wrap}
      role="none"
      className="menu-sub-wrap"
      onMouseEnter={() => {
        onRowHover?.();
        if (!open) show(false);
      }}
      onMouseLeave={() => {
        if (!wrap.current?.contains(document.activeElement) || document.activeElement === row.current) setOpen(false);
      }}
    >
      <button
        ref={(el) => {
          row.current = el;
          rowRef?.(el);
        }}
        type="button"
        role="menuitem"
        className={rowClassName}
        tabIndex={rowTabIndex}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => {
          if (!open) show(true);
          else {
            // opened by hovering: the click moves focus into it
            focusIn.current = true;
            refs.current[active]?.focus();
          }
        }}
        onKeyDown={onRowKey}
      >
        {icon !== undefined && <Icon name={icon} size={16} />}
        <span>{label}</span>
        {value !== undefined && <span className="menu-value">{value}</span>}
        <span className="menu-chev" aria-hidden="true">
          <Icon name="chevr" size={14} />
        </span>
      </button>
      {presence.mounted && (
        <div id={id} role="menu" tabIndex={-1} aria-label={label} className={cx('menu-list', 'menu-sub', side === 'start' && 'start')} {...presence.props} onKeyDown={onListKey}>
          {items.map((item, i) => (
            <button
              key={item.key}
              ref={(el) => {
                refs.current[i] = el;
              }}
              type="button"
              role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
              aria-checked={item.checked}
              tabIndex={-1}
              className={cx('menu-item', i === active && 'menu-item-active')}
              onClick={() => choose(item)}
              onMouseEnter={() => setActive(i)}
            >
              <span className="menu-check" aria-hidden="true">
                {item.checked ? '✓' : ''}
              </span>
              <span>{item.label}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
