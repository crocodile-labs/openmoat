// A list page's toolbar filter (Sessions, a session's calls, Machines, Agents): a 36px
// outlined button, its icon and name; it opens a 260px list under its name, each choice
// with a box and how many rows have it where that is known. The chosen one's box is
// filled and the button is shaded; the button's accessible name says the value. Choosing
// it again takes the filter off (`all`).

import { cx } from '../lib/cx';
import { formatCount } from '../lib/format';
import { parts } from '../messages';
import { Icon } from '../shell/icons';
import { Menu } from './Menu';

/** The filters' icons, 16px at a 1.75 stroke; a status's circle is dashed. */
const FILTER_ICONS = {
  machine: { d: 'M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM2 20h20' },
  agent: { d: 'M4 17l6-6-6-6M12 19h8' },
  model: { d: 'M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4' },
  person: { d: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6.5 18.5a6 6 0 0 1 11 0' },
  risk: { d: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z' },
  protection: { d: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4' },
  status: { d: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z', dash: '3 3.5' },
  /** A verdict: a ticked circle. */
  verdict: { d: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8.5 12.5l2.5 2.5 4.5-5' },
  /** A tool: a wrench. */
  tool: { d: 'M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.5-.5-.5-2.5z' },
} as const satisfies Record<string, { readonly d: string; readonly dash?: string }>;

export type FilterIcon = keyof typeof FILTER_ICONS;

export interface FilterMenuOption {
  readonly value: string;
  readonly label: string;
  /** How many rows have it, where known. */
  readonly n?: number;
}

/**
 * One filter. A value no longer offered (a filter from an old link) is still listed, so
 * the person can take it off.
 */
export function FilterMenu({ name, icon, value, options, onChange }: { readonly name: string; readonly icon?: FilterIcon; readonly value: string; readonly options: readonly FilterMenuOption[]; readonly onChange: (v: string) => void }) {
  const stale = value !== 'all' && !options.some((o) => o.value === value);
  const shown = stale ? [...options, { value, label: value }] : options;
  const chosen = shown.find((o) => o.value === value);
  const glyph: { readonly d: string; readonly dash?: string } | undefined = icon === undefined ? undefined : FILTER_ICONS[icon];
  return (
    <Menu
      label={parts.filterMenu(name)}
      heading={name}
      check="box"
      listClassName="filter-list"
      buttonClassName={cx('filter-btn', chosen !== undefined && 'on')}
      button={
        <>
          {glyph !== undefined && <Icon d={glyph.d} dash={glyph.dash} size={16} strokeWidth={1.75} />}
          {name}
          {chosen !== undefined && <span className="sr-only">{parts.filterSet('', chosen.label)}</span>}
        </>
      }
      items={shown.map((o) => ({
        key: o.value,
        checked: o.value === value,
        label: (
          <span className="filter-opt">
            {o.label}
            {o.n !== undefined && <em>{formatCount(o.n)}</em>}
          </span>
        ),
        onSelect: () => onChange(o.value === value ? 'all' : o.value),
      }))}
    />
  );
}
