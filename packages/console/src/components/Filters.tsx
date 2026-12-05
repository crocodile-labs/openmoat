// The search box of a page's toolbar (Sessions, Machines, Cases, the activity log, the
// policy library). The segmented filters and underlined tabs are in Parts.tsx.

import { cx } from '../lib/cx';

/** The search box of a table toolbar. */
export function SearchBox({ label, placeholder, value, onChange, wide = false }: { readonly label: string; readonly placeholder: string; readonly value: string; readonly onChange: (v: string) => void; readonly wide?: boolean }) {
  return (
    <label className={cx('search', wide && 'wide')}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="M20 20l-3.5-3.5" />
      </svg>
      <span className="sr-only">{label}</span>
      <input type="search" placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}
