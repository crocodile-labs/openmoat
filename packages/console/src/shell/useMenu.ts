// One popup menu of the shell (the workspace menu, the local menu, New): open and closed,
// its focus kept inside while open (Tab and Shift+Tab cycle, the arrows move, Home and End
// jump), Escape or a click outside closes it, and focus goes back to the button that
// opened it. The opener and the menu are found by their ids, so the sidebar and the rail
// can each draw the opener.

import { useCallback, useEffect, useId, useState } from 'react';
import type { KeyboardEvent } from 'react';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled])';

export interface MenuState {
  readonly open: boolean;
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

function focusables(root: HTMLElement | null): HTMLElement[] {
  return root === null ? [] : [...root.querySelectorAll<HTMLElement>(FOCUSABLE)];
}

export function useMenu(): MenuState {
  const [open, setOpen] = useState(false);
  const buttonId = useId();
  const menuId = useId();

  const close = useCallback(
    (returnFocus = true) => {
      setOpen(false);
      if (returnFocus) document.getElementById(buttonId)?.focus();
    },
    [buttonId],
  );
  const show = useCallback(() => setOpen(true), []);
  const toggle = useCallback(() => setOpen((o) => !o), []);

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

  return { open, toggle, show, close, buttonId, menuId, onKeyDown };
}
