// One popup menu of the shell (the workspace menu, the local menu, New): open and closed,
// its focus kept inside while open (Tab and Shift+Tab cycle, the arrows move, Home and End
// jump), Escape or a click outside closes it, and focus goes back to the button that
// opened it. The opener and the menu are found by their ids, so the sidebar and the rail
// can each draw the opener. Opened from elsewhere (a page's button, a shortcut typed in a
// field), focus goes back to what had it when the menu opened.

import { useCallback, useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { usePresence } from '../lib/presence';
import type { Presence } from '../lib/presence';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled])';

export interface MenuState {
  readonly open: boolean;
  /** Whether to draw the menu: while open, and while its close fade plays. */
  readonly mounted: boolean;
  /** Spread on the menu's root: its open or closed state, for the fade. */
  readonly presence: Presence['props'];
  readonly toggle: () => void;
  readonly show: () => void;
  /** Closes it; focus returns to the opener unless `returnFocus` is false (a navigation). */
  readonly close: (returnFocus?: boolean) => void;
  /** The opener's id: the button that opens the menu carries it. */
  readonly buttonId: string;
  /** The menu's id: the menu's root carries it. */
  readonly menuId: string;
  readonly onKeyDown: (e: KeyboardEvent<HTMLElement>) => void;
}

/** The menu's own items; a sub-menu's items, inside it while open, move by its own keys. */
function focusables(root: HTMLElement | null): HTMLElement[] {
  return root === null ? [] : [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.closest('.menu-sub') === null);
}

export function useMenu(): MenuState {
  const [open, setOpen] = useState(false);
  const buttonId = useId();
  const menuId = useId();
  // What had focus when `show` opened the menu, when that was not the opener itself.
  const from = useRef<HTMLElement | null>(null);

  const close = useCallback(
    (returnFocus = true) => {
      setOpen(false);
      const back = from.current?.isConnected ? from.current : document.getElementById(buttonId);
      from.current = null;
      if (returnFocus) back?.focus();
    },
    [buttonId],
  );
  const show = useCallback(() => {
    const had = document.activeElement;
    from.current = had instanceof HTMLElement && had !== document.body && had.id !== buttonId ? had : null;
    setOpen(true);
  }, [buttonId]);
  const toggle = useCallback(() => {
    from.current = null;
    setOpen((o) => !o);
  }, []);

  useEffect(() => {
    if (!open) return;
    focusables(document.getElementById(menuId))[0]?.focus();
    const onDown = (e: MouseEvent): void => {
      const t = e.target as Node;
      if (!document.getElementById(menuId)?.contains(t) && !document.getElementById(buttonId)?.contains(t)) setOpen(false);
    };
    document.addEventListener('mousedown', onDown);
    return () => document.removeEventListener('mousedown', onDown);
  }, [open, menuId, buttonId]);

  const onKeyDown = useCallback(
    (e: KeyboardEvent<HTMLElement>) => {
      const items = focusables(document.getElementById(menuId));
      const at = items.indexOf(document.activeElement as HTMLElement);
      const go = (i: number): void => {
        e.preventDefault();
        items[(i + items.length) % items.length]?.focus();
      };
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        close();
      } else if (e.key === 'Tab') {
        go(at + (e.shiftKey ? -1 : 1));
      } else if (e.key === 'ArrowDown') {
        go(at + 1);
      } else if (e.key === 'ArrowUp') {
        go(at - 1);
      } else if ((e.target as HTMLElement).tagName === 'INPUT') {
        // Home and End move the caret in the filter field.
      } else if (e.key === 'Home') {
        go(0);
      } else if (e.key === 'End') {
        go(items.length - 1);
      }
    },
    [close, menuId],
  );

  const presence = usePresence(open);
  return { open, mounted: presence.mounted, presence: presence.props, toggle, show, close, buttonId, menuId, onKeyDown };
}
