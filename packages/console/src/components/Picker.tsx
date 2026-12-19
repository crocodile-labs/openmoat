// A button that opens a list of choices (a member's role in a row, an invite's role, a
// table's filter): each choice its name in bold and one grey line, the chosen one ticked.
// The list is a `listbox`: the arrows, Home and End move, Enter or Space chooses, Escape
// and Tab close it, and focus goes back to the button; a click outside closes it. Escape
// inside a dialog closes only the list, not the dialog.
//
// The list floats over the page (position: fixed), so a dialog or a card that clips its
// contents never cuts it off. It opens below the button, or above it when there is no
// room below (near the window's bottom), and stays inside the window; it scrolls inside
// itself when the side it opens on is shorter than it. A scroll or resize outside it
// closes it rather than leaving it behind.

import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';
import { usePresence } from '../lib/presence';
import { Icon } from '../shell/icons';

/** One choice: its name (bold) and, under it, one grey line of what it means. */
export interface PickerOption<T extends string> {
  readonly value: T;
  readonly label: string;
  readonly description?: string;
}

export interface PickerProps<T extends string> {
  /** The button's accessible name ("Role for Ravi Shah"). */
  readonly label: string;
  /** The list's own name, shown over it ("Role"); left out, `label` names the list and no heading shows. */
  readonly heading?: string;
  readonly value: T;
  readonly options: readonly PickerOption<T>[];
  readonly onChange: (value: T) => void;
  /** The button's class: `select` (a 32px field, the default) or any other. */
  readonly buttonClassName?: string;
  /** What the button shows; left out, the chosen option's name. */
  readonly children?: ReactNode;
  readonly disabled?: boolean;
}

/** Room kept between the list and the window's edge, and between the list and its button. */
const EDGE = 8;
const GAP = 4;

/**
 * Where the list goes: below its button when it fits or there is more room below, else
 * above; its left edge on the button's (`start`), or its right edge on the button's
 * (`end`, a row's menu at the table's right), kept inside the window either way.
 */
export function placeList(
  button: DOMRect,
  list: { readonly width: number; readonly height: number },
  view: { readonly width: number; readonly height: number },
  align: 'start' | 'end' = 'start',
  gap: number = GAP,
): { top: number; left: number; maxHeight: number; side: 'bottom' | 'top' } {
  const below = view.height - button.bottom - gap - EDGE;
  const above = button.top - gap - EDGE;
  const down = list.height <= below || below >= above;
  const maxHeight = Math.max(0, Math.min(list.height, down ? below : above));
  const top = down ? button.bottom + gap : button.top - gap - maxHeight;
  const wanted = align === 'end' ? button.right - list.width : button.left;
  const left = Math.max(EDGE, Math.min(wanted, view.width - list.width - EDGE));
  return { top, left, maxHeight, side: down ? 'bottom' : 'top' };
}

export function Picker<T extends string>({ label, heading, value, options, onChange, buttonClassName = 'select', children, disabled = false }: PickerProps<T>) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLSpanElement>(null);
  const presence = usePresence(open);
  const chosen = options.find((o) => o.value === value);

  const close = (focusButton: boolean): void => {
    setOpen(false);
    if (focusButton) button.current?.focus();
  };
  const show = (): void => {
    setActive(Math.max(0, options.findIndex((o) => o.value === value)));
    setOpen(true);
  };
  const choose = (option: PickerOption<T>): void => {
    close(true);
    if (option.value !== value) onChange(option.value);
  };

  // Placed from the button before the first paint. The position is written on the node
  // itself: the console writes no inline style in its markup.
  useLayoutEffect(() => {
    const b = button.current;
    const l = list.current;
    if (!open || b === null || l === null) return;
    const box = l.getBoundingClientRect();
    const at = placeList(b.getBoundingClientRect(), { width: box.width, height: l.scrollHeight || box.height }, { width: window.innerWidth, height: window.innerHeight });
    l.style.top = `${String(at.top)}px`;
    l.style.left = `${String(at.left)}px`;
    l.style.maxHeight = `${String(at.maxHeight)}px`;
    l.dataset['side'] = at.side;
  }, [open]);

  useEffect(() => {
    if (!open) return;
    list.current?.focus();
    const onDown = (event: MouseEvent): void => {
      if (event.target instanceof Node && wrap.current?.contains(event.target) !== true) setOpen(false);
    };
    const onMove = (event: Event): void => {
      if (event.target instanceof Node && list.current?.contains(event.target) === true) return;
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

  const onKey = (event: KeyboardEvent<HTMLDivElement>): void => {
    const last = options.length - 1;
    if (event.key === 'ArrowDown') setActive((i) => Math.min(last, i + 1));
    else if (event.key === 'ArrowUp') setActive((i) => Math.max(0, i - 1));
    else if (event.key === 'Home') setActive(0);
    else if (event.key === 'End') setActive(last);
    else if (event.key === 'Enter' || event.key === ' ') {
      const option = options[active];
      if (option !== undefined) choose(option);
    } else if (event.key === 'Escape') close(true);
    else if (event.key === 'Tab') {
      setOpen(false);
      return;
    } else return;
    event.preventDefault();
    // Escape stops here: a dialog around the list stays open.
    event.stopPropagation();
  };

  return (
    <span ref={wrap} className="picker">
      <button
        ref={button}
        type="button"
        className={buttonClassName}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? `${id}-list` : undefined}
        disabled={disabled}
        onClick={() => {
          if (open) close(false);
          else show();
        }}
      >
        <span>{children ?? chosen?.label ?? ''}</span>
        <Icon name="chevd" size={14} />
      </button>
      {presence.mounted && (
        <div
          ref={list}
          id={`${id}-list`}
          className="picker-list"
          role="listbox"
          aria-label={heading ?? label}
          tabIndex={-1}
          aria-activedescendant={`${id}-${String(active)}`}
          onKeyDown={onKey}
          {...presence.props}
        >
          {heading !== undefined && (
            <p className="picker-head" aria-hidden="true">
              {heading}
            </p>
          )}
          {options.map((option, index) => (
            // The list holds focus and the keys (aria-activedescendant); a choice is clicked, not focused.
            // eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/interactive-supports-focus
            <div
              key={option.value}
              id={`${id}-${String(index)}`}
              role="option"
              aria-selected={option.value === value}
              className={cx('picker-option', index === active && 'active')}
              onMouseEnter={() => setActive(index)}
              onClick={() => choose(option)}
            >
              <span className="picker-text">
                <b>{option.label}</b>
                {option.description !== undefined && <span>{option.description}</span>}
              </span>
              {option.value === value && <Icon name="check" size={14} strokeWidth={2} />}
            </div>
          ))}
        </div>
      )}
    </span>
  );
}
