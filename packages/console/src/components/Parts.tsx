// The parts the Final boards draw every page with (SPEC §4, gen_ch5's helpers): the
// segmented control, the KPI strip, callouts, rows in a card, commands to copy, page
// tabs, the key-and-value grid, the page states (loading, empty, no access, plan) and the
// drawer and dialog over a page, a select and a person. Their styles are @openmoat/ui's,
// and console.css for the parts only the console draws.

import { Fragment, createContext, useContext, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import type { KeyboardEvent, ReactNode, SelectHTMLAttributes } from 'react';
import { createPortal } from 'react-dom';
import { Link } from 'react-router';
import { copyText } from '../lib/clipboard';
import { useConsoleConfig, usePath } from '../lib/config';
import { cx } from '../lib/cx';
import { common, parts } from '../messages';
import { Icon } from '../shell/icons';
import type { IconName } from '../shell/icons';
import { offControl, refuse } from './OffReason';

export type PartTone = 'grey' | 'info' | 'review' | 'allow' | 'deny';

// ---- the segmented control: one pressed, the boards' 2px group ----

export interface SegChoice<V extends string> {
  readonly value: V;
  readonly label: ReactNode;
  readonly count?: ReactNode;
  /**
   * Why this choice cannot be chosen now (a planned feature, a plan, a read-only
   * workspace): it stays drawn and focusable, says so on hover and focus, and does nothing.
   */
  readonly off?: ReactNode;
}

/**
 * A segmented group of buttons, one pressed (`seg()`). Without `onChange` it is read-only:
 * every choice but the pressed one is off. A choice with `off` is off with its reason,
 * which shows after the group while that choice is hovered or focused (an off choice is
 * dimmed, so its reason sits outside it).
 */
export function Seg<V extends string>({ label, choices, value, onChange }: { readonly label: string; readonly choices: readonly SegChoice<V>[]; readonly value: V; readonly onChange?: (v: V) => void }) {
  const id = useId();
  const [over, setOver] = useState<V | null>(null);
  const items = choices.map((c, i) => {
    const pressed = c.value === value;
    const isOff = !pressed && (c.off !== undefined || onChange === undefined);
    return { c, pressed, isOff, off: offControl(`${id}-${i}`, isOff, c.off, undefined, over === c.value) };
  });
  const group = (
    <div role="group" aria-label={label} className="seg">
      {items.map(({ c, pressed, isOff, off }) => (
        <button
          key={c.value}
          type="button"
          aria-pressed={pressed}
          aria-disabled={off['aria-disabled']}
          aria-describedby={off['aria-describedby']}
          className={isOff && c.off !== undefined ? 'dis' : undefined}
          onClick={isOff ? refuse : () => onChange?.(c.value)}
          onMouseEnter={() => setOver(c.value)}
          onMouseLeave={() => setOver(null)}
          onFocus={() => setOver(c.value)}
          onBlur={() => setOver(null)}
        >
          {c.label}
          {/* the space keeps "Waiting 3" two words for a screen reader; the flex gap draws it */}
          {c.count !== undefined && (
            <>
              {' '}
              <span className="seg-n">{c.count}</span>
            </>
          )}
        </button>
      ))}
    </div>
  );
  const helpers = items.filter((x) => x.off.helper !== null);
  if (helpers.length === 0) return group;
  return (
    <span className="off-wrap off-group">
      {group}
      {helpers.map((x) => (
        <Fragment key={x.c.value}>{x.off.helper}</Fragment>
      ))}
    </span>
  );
}

// ---- the KPI strip ----

export interface KpiCell {
  readonly value: ReactNode;
  readonly label: ReactNode;
  readonly sub?: ReactNode;
}

/** One card of numbers side by side (`kpis()`); `valueFirst` puts the number above its label (the inbox). */
export function KpiStrip({ label, cells, head, valueFirst = false }: { readonly label: string; readonly cells: readonly KpiCell[]; readonly head?: ReactNode; readonly valueFirst?: boolean }) {
  return (
    <section className="card kpis" aria-label={label}>
      {head !== undefined && <div className="kpis-head">{head}</div>}
      <div className="kpis-cells">
        {cells.map((c, i) => (
          <div key={i} className="kpis-cell">
            {valueFirst ? (
              <>
                <span className="kpis-v">{c.value}</span>
                <span className="meta">{c.label}</span>
              </>
            ) : (
              <>
                <span className="meta">{c.label}</span>
                <span className="kpis-v">{c.value}</span>
              </>
            )}
            {c.sub !== undefined && <span className="meta kpis-s">{c.sub}</span>}
          </div>
        ))}
      </div>
    </section>
  );
}

// ---- callout, icon tile ----

const CALLOUT_ICON: Record<PartTone, IconName> = { grey: 'info', info: 'info', review: 'alert', allow: 'check', deny: 'alert' };

/** An icon and a sentence on a tint (`callout()`). */
export function Callout({ tone = 'grey', icon, role, children }: { readonly tone?: PartTone; readonly icon?: IconName; readonly role?: 'alert' | 'status'; readonly children: ReactNode }) {
  return (
    <div className={cx('callout', tone !== 'grey' && tone)} role={role}>
      <Icon name={icon ?? CALLOUT_ICON[tone]} size={16} />
      <div>{children}</div>
    </div>
  );
}

/** The rounded icon square before a row or in a state (`icon_tile()`). */
export function IconTile({ icon, tone = 'grey', large = false }: { readonly icon: IconName; readonly tone?: PartTone; readonly large?: boolean }) {
  return (
    <span className={cx('icon-tile', large && 'lg', tone !== 'grey' && tone)} aria-hidden="true">
      <Icon name={icon} size={large ? 20 : 17} />
    </span>
  );
}

// ---- rows in a card ----

/** A card holding a list of rows (`card_list()`). */
export function RowsCard({ label, title, aside, children }: { readonly label: string; readonly title?: ReactNode; readonly aside?: ReactNode; readonly children: ReactNode }) {
  const id = useId();
  return (
    <section className="card flush" aria-label={title === undefined ? label : undefined} aria-labelledby={title === undefined ? undefined : id}>
      {title !== undefined && (
        <div className="card-head">
          <h2 className="st grow" id={id}>
            {title}
          </h2>
          {aside}
        </div>
      )}
      <ul className="rows">{children}</ul>
    </section>
  );
}

/** A titled card with the boards' 14px head and a padded or flush body (`card()`). */
export function Panel({ title, aside, flush = false, label, className, children }: { readonly title?: ReactNode; readonly aside?: ReactNode; readonly flush?: boolean; readonly label?: string; readonly className?: string; readonly children: ReactNode }) {
  const id = useId();
  const head = title !== undefined;
  return (
    <section className={cx('card', (flush || head) && 'flush', className)} aria-labelledby={head ? id : undefined} aria-label={head ? undefined : label}>
      {head && (
        <div className="card-head">
          <h2 className="st grow" id={id}>
            {title}
          </h2>
          {aside}
        </div>
      )}
      {flush ? children : head ? <div className="panel-pad">{children}</div> : children}
    </section>
  );
}

// ---- commands ----

function useCopied(): [boolean, (text: string) => void] {
  const [done, setDone] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);
  return [
    done,
    (text) => {
      void copyText(text).then((ok) => {
        setDone(ok);
        if (timer.current) clearTimeout(timer.current);
        timer.current = setTimeout(() => setDone(false), 1600);
      });
    },
  ];
}

/** A command in a small code chip with a copy icon (`cmd_inline()`). */
export function CmdInline({ command }: { readonly command: string }) {
  const [done, copy] = useCopied();
  return (
    <span className="cmd-inline">
      <code>{command}</code>
      <button type="button" aria-label={parts.copyCommand(command)} data-done={done ? '' : undefined} onClick={() => copy(command)}>
        <Icon name={done ? 'check' : 'copy'} size={14} />
      </button>
    </span>
  );
}

/**
 * A command named inside a sentence ("… then run openmoat doctor --accept"): mono, and
 * one unbreakable piece, so a narrow line never splits it inside a word or a flag
 * ("doctor -" / "-accept"). Selecting it copies it as written.
 */
export function CmdText({ children }: { readonly children: string }) {
  return <code className="cmd-text">{children}</code>;
}

/** A button that copies a command (the boards' "Copy" beside a set-up step): its label, then "Copied". */
export function CopyButton({ command, label }: { readonly command: string; readonly label: string }) {
  const [done, copy] = useCopied();
  return (
    <button type="button" className="btn2" aria-label={parts.copyCommand(command)} aria-live="polite" onClick={() => copy(command)}>
      <Icon name={done ? 'check' : 'copy'} size={16} />
      {done ? common.copied : label}
    </button>
  );
}

/** Commands in the light box, a `$` per line, and Copy (`cmd()`): copies the commands only. */
export function CmdBox({ lines, label }: { readonly lines: readonly string[]; readonly label?: string }) {
  const [done, copy] = useCopied();
  return (
    <div className="cmd-box" role="group" aria-label={label ?? (lines.length === 1 ? parts.command : parts.commands)}>
      <pre>
        {lines.map((l, i) => (
          <span key={i} className="code-line">
            <span className="p" aria-hidden="true">
              ${' '}
            </span>
            {l}
            {i < lines.length - 1 ? '\n' : ''}
          </span>
        ))}
      </pre>
      <button type="button" className="cp-light" aria-live="polite" onClick={() => copy(lines.join('\n'))}>
        <Icon name={done ? 'check' : 'copy'} size={14} />
        {done ? common.copied : common.copy}
      </button>
    </div>
  );
}

// ---- identifiers in a table cell ----

/**
 * A machine, host, session or rule id in a table cell: one line, never broken at its
 * hyphens ("maya-/mbp"), cut with an ellipsis when its column is narrow. The whole value
 * stays its text (so its accessible name) and is its `title`, shown on hover.
 */
export function Ident({ value, className }: { readonly value: string; readonly className?: string }) {
  return (
    <span className={cx('ident', className)} title={value}>
      {value}
    </span>
  );
}

/** The `className` and `title` that make a link or a cell an `Ident`. */
export function identProps(value: string, className?: string): { readonly className: string; readonly title: string } {
  return { className: cx('ident', className), title: value };
}

// ---- tabs, key-value, a person, a verdict bar ----

/** Underlined tabs that are links to sibling pages (`tabs_line()`). */
export function TabsLine({ label, items, current }: { readonly label: string; readonly items: readonly { readonly id: string; readonly label: ReactNode; readonly to: string }[]; readonly current: string }) {
  return (
    <nav aria-label={label} className="tabs-line">
      {items.map((t) => (
        <Link key={t.id} to={t.to} aria-current={t.id === current ? 'page' : undefined}>
          {t.label}
        </Link>
      ))}
    </nav>
  );
}

/** Underlined tabs that filter the page (no separate panels): arrow keys move along them. */
export function TabsFilter<V extends string>({ label, choices, value, onChange }: { readonly label: string; readonly choices: readonly SegChoice<V>[]; readonly value: V; readonly onChange: (v: V) => void }) {
  const onKey = (e: KeyboardEvent, i: number): void => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const n = (i + step + choices.length) % choices.length;
    const next = choices[n];
    if (next) onChange(next.value);
    ((e.currentTarget.parentElement?.querySelectorAll('[role="tab"]') ?? []) as NodeListOf<HTMLElement>)[n]?.focus();
  };
  return (
    <div role="tablist" aria-label={label} className="tabs-line">
      {choices.map((c, i) => (
        <button key={c.value} type="button" role="tab" aria-selected={c.value === value} tabIndex={c.value === value ? 0 : -1} onClick={() => onChange(c.value)} onKeyDown={(e) => onKey(e, i)}>
          {c.label}
          {c.count !== undefined && <span className="seg-n">{c.count}</span>}
        </button>
      ))}
    </div>
  );
}

/** A grid of keys and values (`kv()`); the key column is 128px, or one of the boards' other widths. */
export function Kv({ rows, keyWidth = 128 }: { readonly rows: readonly (readonly [ReactNode, ReactNode])[]; readonly keyWidth?: 80 | 96 | 110 | 120 | 128 | 170 }) {
  return (
    <dl className={cx('kvg', keyWidth !== 128 && `k${keyWidth}`)}>
      {rows.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * A select as the boards draw it (`select()`): a 36px field with a chevron. It stays a
 * native `<select>`, so the browser's list, keyboard and screen-reader support stay too.
 */
export function Select({ className, children, ...rest }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <span className={cx('select-wrap', className)}>
      <select className="select" {...rest}>
        {children}
      </select>
      <Icon name="chevd" size={14} />
    </span>
  );
}

/** How many avatar fills the tokens define (`--avatar-1` … `--avatar-7`). */
export const AVATAR_FILLS = 7;
/**
 * The hash's start value. Any value spreads names over the fills; this one gives the
 * boards' sample people the fills the boards draw them in (Maya green, Lena violet,
 * Arjun blue, Ravi grey, Sam orange, Priya red, CI ink).
 */
const AVATAR_SEED = 146;

/** The avatar fill for a name, 1 … 7: the same name always gets the same one. */
export function avatarFill(name: string): number {
  let h = AVATAR_SEED;
  for (const ch of name) h = (Math.imul(h, 31) + (ch.codePointAt(0) ?? 0)) >>> 0;
  return (h % AVATAR_FILLS) + 1;
}

/**
 * A team's mark fill from its name, 1 … 7: the avatar fills and the same hash, so the
 * boards' organisations get the boards' marks (Acme Labs blue, Northwind ink). A
 * `Workspace` with `markTone: 'name'` is drawn in it; a host's own list of organisations
 * puts `ws-mark a${markFill(name)}` on its marks.
 */
export function markFill(name: string): number {
  return avatarFill(name);
}

/** The initials of a name ("Maya R." → "MR"; "CI" stays). */
export function initialsOf(name: string): string {
  const words = name.replace(/[^\p{L}\s]/gu, ' ').trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return '·';
  if (words.length === 1) return (words[0] ?? '').slice(0, 2).toUpperCase();
  return `${words[0]?.[0] ?? ''}${words[1]?.[0] ?? ''}`.toUpperCase();
}

/** A person's 24px avatar: their initials on the fill their name picks. */
export function Avatar({ name }: { readonly name: string }) {
  return (
    <span className={`avatar sm a${avatarFill(name)}`} aria-hidden="true">
      {initialsOf(name)}
    </span>
  );
}

/** A 24px avatar and a name in ink, with a line under it (`person()`). */
export function Person({ name, sub }: { readonly name: string; readonly sub?: ReactNode }) {
  return (
    <span className="person">
      <Avatar name={name} />
      <span className="person-text">
        <span className="person-name">{name}</span>
        {sub !== undefined && <span className="meta trunc">{sub}</span>}
      </span>
    </span>
  );
}

// ---- page states ----

/** Skeleton rows while a list loads (`loading_rows()`). */
export function LoadingRows({ rows = 4 }: { readonly rows?: number }) {
  return (
    <div className="skel-rows" role="status" aria-label={common.loading}>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i}>
          <span className={`skel w${(i % 5) + 1}`} />
          <span className="grow" />
          <span className="skel w6" />
        </div>
      ))}
    </div>
  );
}

/** A centred state: icon, title, one sentence and the next step (`empty_state()`). */
export function StateBlock({ icon, tone = 'grey', title, body, action, compact = false }: { readonly icon: IconName; readonly tone?: PartTone; readonly title: string; readonly body: ReactNode; readonly action?: ReactNode; readonly compact?: boolean }) {
  return (
    <div className={cx('pstate', compact && 'compact')}>
      <IconTile icon={icon} tone={tone} large />
      <h2 className="st">{title}</h2>
      <p className="sub">{body}</p>
      {action !== undefined && <div className="act">{action}</div>}
    </div>
  );
}

/**
 * A deep link to a page the person's role cannot use (`st_noperm()`): who to ask, the
 * permission, and that machines are not affected. The nav row itself is hidden.
 */
export function NoAccess({ page, permission }: { readonly page: string; readonly permission?: string }) {
  const { accessContact, workspaceName } = useConsoleConfig();
  const to = usePath();
  return (
    <div className="card flush">
      <StateBlock
        compact
        icon="lock"
        title={parts.noAccess.title(page)}
        body={
          <>
            {parts.noAccess.ask(accessContact, workspaceName)}
            {permission !== undefined && (
              <>
                {' ('}
                <span className="mono">{permission}</span>
                {')'}
              </>
            )}
            {parts.noAccess.safe}
          </>
        }
        action={
          <Link className="btn2" to={to('')}>
            {parts.noAccess.back}
          </Link>
        }
      />
    </div>
  );
}

/** A feature above the workspace's plan (`plan_gate()`): "Compare plans" only, never a preview (finding D8). */
export function PlanGate({ feature, plan, body }: { readonly feature: string; readonly plan: string; readonly body: ReactNode }) {
  const { upgradeHref } = useConsoleConfig();
  return (
    <StateBlock
      icon="lock"
      title={parts.plan.title(feature, plan)}
      body={body}
      action={
        upgradeHref !== null ? (
          <Link className="btn2" to={upgradeHref}>
            {parts.plan.compare}
          </Link>
        ) : undefined
      }
    />
  );
}

// ---- the drawer and the dialog ----

function useDismiss(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>('[data-autofocus], button, a, input')?.focus();
    return () => before?.focus?.();
  }, []);
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent): void => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);
  return ref;
}

/** A panel at the right over the page (a finding, a log entry); Escape or Close closes it. */
export function Drawer({ label, onClose, head, children, foot }: { readonly label: string; readonly onClose: () => void; readonly head: ReactNode; readonly children: ReactNode; readonly foot?: ReactNode }) {
  const ref = useDismiss(onClose);
  return (
    <>
      <div className="drawer-backdrop" onClick={onClose} aria-hidden="true" />
      <aside ref={ref} className="drawer" role="dialog" aria-modal="true" aria-label={label}>
        <div className="row">
          {head}
          <span className="grow" />
          <button type="button" className="icon-btn" aria-label={parts.close} onClick={onClose}>
            <Icon name="x" size={16} />
          </button>
        </div>
        {children}
        {foot !== undefined && <div className="drawer-foot">{foot}</div>}
      </aside>
    </>
  );
}

/** A dialog over the dimmed page (`mini_dialog()`): its title, the body and its buttons. */
export function Dialog({ title, sub, onClose, actions, wide = false, children }: { readonly title: string; readonly sub?: ReactNode; readonly onClose: () => void; readonly actions: ReactNode; readonly wide?: boolean; readonly children: ReactNode }) {
  const ref = useDismiss(onClose);
  const id = useId();
  return (
    <div className="modal-backdrop">
      <div ref={ref} className={cx('dialog', wide && 'wide')} role="dialog" aria-modal="true" aria-labelledby={id}>
        <h2 className="st" id={id}>
          {title}
        </h2>
        {sub !== undefined && <p className="sub">{sub}</p>}
        <div className="mt12">{children}</div>
        <div className="dialog-actions">{actions}</div>
      </div>
    </div>
  );
}

// ---- the top bar: a page's quiet actions and its breadcrumb trail ----

/** One step of a page's breadcrumb after the workspace: a link, or the page itself. */
export interface Crumb {
  readonly text: string;
  readonly to?: string;
}

/**
 * Where a page's breadcrumb starts: `after-workspace` (the default) puts the workspace's
 * name, or this machine's, first ("Acme Labs / Members"); `full` draws the page's trail
 * alone, for a page that is not inside the workspace (the account settings, F-8-*:
 * "Settings / Profile").
 */
export type BreadcrumbMode = 'after-workspace' | 'full';

export interface PageChrome {
  /** Where a page's quiet actions go: the top bar's right side. */
  readonly slot: HTMLElement | null;
  /** Sets the page's crumbs (after the workspace unless `mode` is `full`); `null` gives the nav row's name back. */
  readonly setTrail: (trail: readonly Crumb[] | null, mode?: BreadcrumbMode) => void;
}

export const PageChromeContext = createContext<PageChrome>({ slot: null, setTrail: () => undefined });

/** A page's quiet actions, drawn in the top bar (`quiet_action()`). */
export function TopBarActions({ children }: { readonly children: ReactNode }) {
  const { slot } = useContext(PageChromeContext);
  return slot === null ? null : createPortal(children, slot);
}

/** One quiet action: an icon and a word, a link or a button. */
export function QuietAction({ icon, to, onClick, children }: { readonly icon: IconName; readonly to?: string; readonly onClick?: () => void; readonly children: ReactNode }) {
  const inner = (
    <>
      <Icon name={icon} size={16} />
      {children}
    </>
  );
  return to !== undefined ? (
    <Link className="quiet-action" to={to}>
      {inner}
    </Link>
  ) : (
    <button type="button" className="quiet-action" onClick={onClick}>
      {inner}
    </button>
  );
}

/**
 * Sets this page's breadcrumb while it is on screen: after the workspace by default
 * ("Acme Labs / Sessions / sess#c7d2"), or the whole trail with `mode` `full`
 * ("Settings / Profile").
 */
export function useTrail(trail: readonly Crumb[] | null, mode: BreadcrumbMode = 'after-workspace'): void {
  const { setTrail } = useContext(PageChromeContext);
  const key = JSON.stringify(trail);
  useLayoutEffect(() => {
    setTrail(JSON.parse(key) as readonly Crumb[] | null, mode);
    return () => setTrail(null);
  }, [key, mode, setTrail]);
}
