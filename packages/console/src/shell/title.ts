// The browser tab's title, one rule for every page in both modes:
//   Cloud: "<Item> · <Page> · <Workspace> · OpenMoat Cloud" ("maya-macbook · Machines · Acme Labs · OpenMoat Cloud")
//   local: "<Item> · <Page> · OpenMoat"                      ("Machines · OpenMoat")
// <Page> is the sidebar row's label; a page with a trail (a machine, a session, a page
// under another) reads it from the trail, the deepest crumb first. Pages never write
// their own title: the shell sets it from here.

import facts from '@openmoat/facts/brand.json';
import type { ConsoleMode } from '../lib/config';
import { shell } from './messages';
import { NAV, PAGES, sectionEntries } from './nav';

/** What follows the page in the tab: OpenMoat Cloud in Cloud, the product locally. */
export function titleProduct(mode: ConsoleMode, productName: string = facts.product): string {
  return mode === 'cloud' ? facts.cloud_product : productName;
}

/** Console routes that have no row in the sidebar or the hidden pages, with the name the tab shows. */
const OFF_NAV: readonly { readonly path: string; readonly label: string }[] = [{ path: 'connect', label: shell.offNav.connect }];

const NAMED: readonly { readonly path: string; readonly label: string }[] = [...NAV.flatMap(sectionEntries), ...PAGES, ...OFF_NAV];

/**
 * `path` without its leading and trailing slashes. A loop, not `/^\/+|\/+$/`: the address
 * bar is untrusted, and that pattern backtracks quadratically on a long run of slashes.
 */
export function trimSlashes(path: string): string {
  let start = 0;
  let end = path.length;
  while (start < end && path[start] === '/') start += 1;
  while (end > start && path[end - 1] === '/') end -= 1;
  return path.slice(start, end);
}

/**
 * The sidebar label of the page `path` (under the console's mount, no leading slash:
 * `''`, `machines/m-1`) is in: the entry with the longest path that `path` is, or is
 * under. Null when it is in none (a host's own page names itself through its trail).
 */
export function pageLabel(path: string): string | null {
  const clean = trimSlashes(path);
  let best: { readonly path: string; readonly label: string } | null = null;
  for (const entry of NAMED) {
    const inside = entry.path === '' ? clean === '' : clean === entry.path || clean.startsWith(`${entry.path}/`);
    if (inside && (best === null || entry.path.length > best.path.length)) best = entry;
  }
  return best?.label ?? null;
}

export interface TitleParts {
  /** The page's names, the deepest first ("maya-macbook", "Machines"); empty leaves the tab alone. */
  readonly names: readonly string[];
  /** The workspace's name in Cloud; `null` locally and on pages outside a workspace. */
  readonly workspace: string | null;
  /** "OpenMoat Cloud" or "OpenMoat" (`titleProduct`). */
  readonly product: string;
}

/** The tab's title: the names, the workspace, the product, joined by " · ". Null with no names. */
export function documentTitle({ names, workspace, product }: TitleParts): string | null {
  const shown = names.map((n) => n.trim()).filter((n) => n !== '');
  if (shown.length === 0) return null;
  return [...shown, ...(workspace === null || workspace.trim() === '' ? [] : [workspace.trim()]), product].join(' · ');
}

/**
 * The names for a page: its trail read from the deepest crumb ("Machines / maya-macbook"
 * gives "maya-macbook", "Machines"), or else the sidebar label of the page it is in.
 */
export function titleNames(path: string, trail: readonly { readonly text: string }[] | null): readonly string[] {
  if (trail !== null && trail.length > 0) return trail.map((c) => c.text).reverse();
  const label = pageLabel(path);
  return label === null ? [] : [label];
}
