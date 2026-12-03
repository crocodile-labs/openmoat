// The boards' filter controls: chips with counts (Findings, Sessions, Live), a range
// group (Overview, Analytics) and underlined tabs (Approvals, SessionDetail).

import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from '../lib/cx';

export interface Choice<V extends string> {
  readonly value: V;
  readonly label: ReactNode;
  readonly count?: ReactNode;
}

/**
 * Toggle chips, one pressed. `strong`: the pressed chip is solid blue (the first group on
 * Findings and Sessions); otherwise it is light blue.
 */
export function Chips<V extends string>({
  label,
  choices,
  value,
  onChange,
  strong = false,
  size = 'normal',
}: {
  readonly label: string;
  readonly choices: readonly Choice<V>[];
  readonly value: V;
  readonly onChange: (v: V) => void;
  readonly strong?: boolean;
  readonly size?: 'normal' | 'small';
}) {
  return (
    <div role="group" aria-label={label} className="row filters">
      {choices.map((c) => (
        <button
          key={c.value}
          type="button"
          aria-pressed={c.value === value}
          className={cx('filter', strong && 'filter-strong', size === 'small' && 'filter-sm')}
          onClick={() => onChange(c.value)}
        >
          {c.label}
          {c.count !== undefined && <span className="mono filter-count">{c.count}</span>}
        </button>
      ))}
    </div>
  );
}

/** The time range group: "24 hours · 7 days · 30 days". */
export function RangeGroup<V extends string>({ label, choices, value, onChange }: { readonly label: string; readonly choices: readonly Choice<V>[]; readonly value: V; readonly onChange: (v: V) => void }) {
  return (
    <div role="group" aria-label={label} className="seg outline">
      {choices.map((c) => (
        <button key={c.value} type="button" aria-pressed={c.value === value} onClick={() => onChange(c.value)}>
          {c.label}
        </button>
      ))}
    </div>
  );
}

/** Underlined tabs that filter the page below them (no separate panels). */
export function Tabs<V extends string>({ label, choices, value, onChange }: { readonly label: string; readonly choices: readonly Choice<V>[]; readonly value: V; readonly onChange: (v: V) => void }) {
  const onKey = (e: KeyboardEvent, i: number): void => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const next = choices[(i + step + choices.length) % choices.length];
    if (next) onChange(next.value);
    const tabs = (e.currentTarget.parentElement?.querySelectorAll('[role="tab"]') ?? []) as NodeListOf<HTMLElement>;
    tabs[(i + step + choices.length) % choices.length]?.focus();
  };
  return (
    <div role="tablist" aria-label={label} className="row tabs">
      {choices.map((c, i) => {
        const on = c.value === value;
        return (
          <button key={c.value} type="button" role="tab" aria-selected={on} tabIndex={on ? 0 : -1} className="tab" onClick={() => onChange(c.value)} onKeyDown={(e) => onKey(e, i)}>
            {c.label}
            {c.count !== undefined && <span className="tab-count">{c.count}</span>}
          </button>
        );
      })}
    </div>
  );
}

/** The search box of a table toolbar. */
export function SearchBox({ label, placeholder, value, onChange, wide = false }: { readonly label: string; readonly placeholder: string; readonly value: string; readonly onChange: (v: string) => void; readonly wide?: boolean }) {
  return (
    <label className={cx('search', wide && 'search-wide')}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="M20 20l-3.5-3.5" />
      </svg>
      <span className="sr-only">{label}</span>
      <input type="search" placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}
