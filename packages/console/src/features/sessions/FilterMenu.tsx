// A toolbar filter of the Sessions pages (boards 87, 89): its name opens the choices, each
// with how many rows have it where that is known; the chosen one is ticked and the button
// names it. Choosing it again takes the filter off (`all`).

import { Menu } from '../../components/Menu';
import { cx } from '../../lib/cx';
import { formatCount } from '../../lib/format';
import { Icon } from '../../shell/icons';
import { m } from './messages';

/**
 * One toolbar filter (board 87): its icon and name open the choices, each with how many
 * sessions have it; the chosen one is ticked and the button names it. Choosing it again
 * takes the filter off.
 */
export function FilterMenu({ name, icon, value, options, onChange }: { readonly name: string; readonly icon?: string; readonly value: string; readonly options: readonly { readonly value: string; readonly label: string; readonly n?: number }[]; readonly onChange: (v: string) => void }) {
  const chosen = options.find((o) => o.value === value);
  return (
    <Menu
      label={m.filters.menu(name)}
      buttonClassName={cx('ss-fb', chosen !== undefined && 'on')}
      button={
        <>
          {icon !== undefined && <Icon d={icon} size={16} strokeWidth={1.75} />}
          {chosen === undefined ? name : m.filters.set(name, chosen.label)}
        </>
      }
      items={options.map((o) => ({
        key: o.value,
        checked: o.value === value,
        label: (
          <span className="ss-opt">
            {o.label}
            {o.n !== undefined && <em>{formatCount(o.n)}</em>}
          </span>
        ),
        onSelect: () => onChange(o.value === value ? 'all' : o.value),
      }))}
    />
  );
}
