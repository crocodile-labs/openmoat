// The top bar's "New" icon and its small menu: Protect a machine for everyone, Invite people
// with `members.manage`, New rule with `policies.edit` (and policy drafts on), New case
// with `cases.manage` (and cases on). Items the role cannot use are hidden; a Developer
// sees one.

import { Link } from 'react-router';
import { cx } from '../lib/cx';
import { useConsoleConfig, usePath } from '../lib/config';
import { sameOriginHref } from '../lib/href';
import { Icon } from './icons';
import type { IconName } from './icons';
import { shell } from './messages';
import type { ShellLinks, ShellPermission } from './types';
import type { MenuState } from './useMenu';

export interface NewItem {
  readonly id: 'protect' | 'invite' | 'rule' | 'case';
  readonly label: string;
  readonly to: string;
  readonly icon: IconName;
}

/** The New menu's items for this person: the console's own pages and the host's, by capability and role. */
export function useNewItems(links: ShellLinks, permissions: readonly ShellPermission[] | undefined): NewItem[] {
  const { capabilities } = useConsoleConfig();
  const to = usePath();
  const can = (p: ShellPermission): boolean => permissions === undefined || permissions.includes(p);
  const t = shell.newItems;
  const items: NewItem[] = [{ id: 'protect', label: t.protect, to: to('connect'), icon: 'shield' }];
  const invite = sameOriginHref(links.invite);
  if (invite !== null && can('members.manage')) items.push({ id: 'invite', label: t.invite, to: invite, icon: 'userplus' });
  if (capabilities.policyDrafts && can('policies.edit')) items.push({ id: 'rule', label: t.rule, to: to('policies/new'), icon: 'rule' });
  const newCase = sameOriginHref(links.newCase);
  if (newCase !== null && capabilities.cases && can('cases.manage')) items.push({ id: 'case', label: t.case, to: newCase, icon: 'case' });
  return items;
}

export function NewMenu({ items, menu, placement }: { readonly items: readonly NewItem[]; readonly menu: MenuState; readonly placement: 'below' | 'beside-top' }) {
  return (
    <div id={menu.menuId} className={cx('shell-menu', placement)} role="menu" tabIndex={-1} aria-label={shell.newMenu} onKeyDown={menu.onKeyDown} {...menu.presence}>
      <ul role="none">
        {items.map((item) => (
          <li key={item.id} role="none">
            <Link role="menuitem" className="shell-menu-item" to={item.to} onClick={() => menu.close(false)}>
              <Icon name={item.icon} size={16} />
              <span className="grow">{item.label}</span>
            </Link>
          </li>
        ))}
      </ul>
    </div>
  );
}
