// The toolbar parts of a list page (Sessions, Machines, Cases, the activity log, the
// policy library): the search box and the "Owner: anyone ⌄" filters. The
// segmented filters and underlined tabs are in Parts.tsx.

import { useId } from 'react';
import { cx } from '../lib/cx';
import { Select } from './Parts';

/** The search box of a table toolbar. */
export function SearchBox({ label, placeholder, value, onChange, wide = false }: { readonly label: string; readonly placeholder: string; readonly value: string; readonly onChange: (v: string) => void; readonly wide?: boolean }) {
  return (
    <label className={cx('search', wide && 'wide')}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="M20 20l-3.5-3.5" />
      </svg>
      <span className="sr-only">{label}</span>
      <input type="search" placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

/** The search field under the product standard's name: the same SearchBox. */
export const SearchField = SearchBox;

export interface FilterOption {
  readonly value: string;
  readonly label: string;
}

/**
 * One filter ("Owner: anyone ⌄"): a native select whose first
 * choice is `all` with the "nothing filtered" label, then `options`. A value that is no
 * longer offered (a filter from an old link) still shows, so the person can clear it.
 */
export function FilterSelect({ label, allLabel, value, options, onChange }: { readonly label: string; readonly allLabel: string; readonly value: string; readonly options: readonly FilterOption[]; readonly onChange: (v: string) => void }) {
  const id = useId();
  const shown = value === 'all' || options.some((o) => o.value === value) ? options : [...options, { value, label: value }];
  return (
    <>
      <label className="sr-only" htmlFor={id}>
        {label}
      </label>
      <Select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="all">{allLabel}</option>
        {shown.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </Select>
    </>
  );
}

/** Options whose label is the value itself (names, rule ids, OSes). */
export function plainOptions(values: Iterable<string>): FilterOption[] {
  return [...values].map((v) => ({ value: v, label: v }));
}
