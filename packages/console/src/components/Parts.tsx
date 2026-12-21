// The parts every page is built from: the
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
import { Button } from './Button';
import { Card } from './Card';
import { offControl, refuse } from './OffReason';

export type PartTone = 'grey' | 'info' | 'review' | 'allow' | 'deny';

// ---- the segmented control: one pressed, in a 2px grey group ----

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

/** A card holding a list of rows (`card_list()`): a flush Card around them. */
export function RowsCard({ label, title, aside, children }: { readonly label: string; readonly title?: ReactNode; readonly aside?: ReactNode; readonly children: ReactNode }) {
  return (
    <Card title={title} aside={aside} label={label} flush>
      <ul className="rows">{children}</ul>
    </Card>
  );
}

/** The card under its older name: the same Card. */
export const Panel = Card;

// ---- commands ----

export function useCopied(): [boolean, (text: string) => void] {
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

/** A button that copies a command (the "Copy" beside a set-up step): its label, then "Copied". */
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
export function CmdBox({ lines, label, mark }: { readonly lines: readonly string[]; readonly label?: string; readonly mark?: string | undefined }) {
  const [done, copy] = useCopied();
  return (
    <div className="cmd-box" role="group" aria-label={label ?? (lines.length === 1 ? parts.command : parts.commands)}>
      <pre>
        {lines.map((l, i) => (
          <span key={i} className="code-line">
            <span className="p" aria-hidden="true">
              ${' '}
            </span>
            {mark !== undefined && mark !== '' && l.includes(mark) ? (
              <>
                {l.slice(0, l.indexOf(mark))}
                <mark className="cmd-mark">{mark}</mark>
                {l.slice(l.indexOf(mark) + mark.length)}
              </>
            ) : (
              l
            )}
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

/** Underlined tabs that are links to sibling pages (`.tabs`): the current one 600 over a 2px line. */
export function TabsLine({ label, items, current }: { readonly label: string; readonly items: readonly { readonly id: string; readonly label: ReactNode; readonly to: string }[]; readonly current: string }) {
  return (
    <nav aria-label={label} className="tabs">
      {items.map((t) => (
        <Link key={t.id} className="tab" to={t.to} aria-current={t.id === current ? 'page' : undefined}>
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
    <div role="tablist" aria-label={label} className="tabs">
      {choices.map((c, i) => (
        <button key={c.value} type="button" role="tab" className="tab" aria-selected={c.value === value} tabIndex={c.value === value ? 0 : -1} onClick={() => onChange(c.value)} onKeyDown={(e) => onKey(e, i)}>
          {c.label}
          {c.count !== undefined && <span className="seg-n">{c.count}</span>}
        </button>
      ))}
    </div>
  );
}

/** One read-only row of a record: its label and its value (a missing value reads "Not set"). */
export interface DetailRow {
  readonly label: ReactNode;
  readonly value: ReactNode;
  readonly mono?: boolean;
  /** React's key for the row; the label when it is a string, else its place. */
  readonly key?: string;
}

/** The label column's widths: 200px on a record's page, narrower in a drawer or a side card. */
export type DetailLabelWidth = 80 | 96 | 110 | 120 | 128 | 170 | 200;

/**
 * A record's read-only `label | value` rows (`.kv`): the label column 200px in grey, the
 * value the rest in ink. A value that is `null`, `undefined` or empty reads "Not set".
 */
export function DetailRows({ rows, labelWidth = 200, className }: { readonly rows: readonly DetailRow[]; readonly labelWidth?: DetailLabelWidth; readonly className?: string }) {
  return (
    <dl className={cx('kv', labelWidth !== 200 && `k${labelWidth}`, className)}>
      {rows.map((r, i) => {
        const missing = r.value === undefined || r.value === null || r.value === '';
        return (
          <div key={r.key ?? (typeof r.label === 'string' ? r.label : i)}>
            <dt>{r.label}</dt>
            <dd className={cx(missing ? 'kv-unset' : r.mono === true && 'mono')}>{missing ? parts.notSet : r.value}</dd>
          </div>
        );
      })}
    </dl>
  );
}

/** Rows as `[label, value]` pairs, the label column 128px or another set width: DetailRows. */
export function Kv({ rows, keyWidth = 128 }: { readonly rows: readonly (readonly [ReactNode, ReactNode])[]; readonly keyWidth?: DetailLabelWidth }) {
  return <DetailRows rows={rows.map(([label, value], i) => ({ label, value, key: String(i) }))} labelWidth={keyWidth} />;
}

/**
 * A select: a 36px field with a chevron. It stays a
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
 * sample's people their fixed fills (Maya green, Lena violet,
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
 * sample's organisations get their fixed marks (Acme Labs blue, Northwind ink). A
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

/** The older tone names an EmptyState also takes: `ok`, `warn`, `bad`. */
const STATE_TONE: Record<'ok' | 'warn' | 'bad', PartTone> = { ok: 'allow', warn: 'review', bad: 'deny' };

export interface EmptyStateProps {
  /** Its icon tile; none for a state that is only words (the empty Sessions list). */
  readonly icon?: IconName;
  readonly tone?: PartTone | 'ok' | 'warn' | 'bad';
  /** The one bold line. */
  readonly title: string;
  /** One short sentence, only when the title alone does not say what to do. */
  readonly body?: ReactNode;
  /** The one button. */
  readonly action?: ReactNode;
  /** A little tighter (a state inside a card beside others). */
  readonly compact?: boolean;
  /** The dashed frame of an empty list inside a card. */
  readonly dashed?: boolean;
}

/** An empty or page state, centred: the icon, one bold line, one button (`.empty`). */
export function EmptyState({ icon, tone = 'grey', title, body, action, compact = false, dashed = false }: EmptyStateProps) {
  const t: PartTone = tone === 'ok' || tone === 'warn' || tone === 'bad' ? STATE_TONE[tone] : tone;
  return (
    <div className={cx('empty', compact && 'compact', dashed && 'dashed')}>
      {icon !== undefined && <IconTile icon={icon} tone={t} large />}
      <h2 className="empty-title">{title}</h2>
      {body !== undefined && <p>{body}</p>}
      {action !== undefined && <div className="act">{action}</div>}
    </div>
  );
}

/** The empty state under its older name: the same EmptyState. */
export const StateBlock = EmptyState;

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

const TABBABLE = 'input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), a[href]';

/**
 * A modal's keyboard: focus moves into it (the element marked `data-autofocus`, else the
 * first control), Tab and Shift+Tab stay inside it, Escape closes it, and focus goes back
 * to what had it before.
 */
function useDismiss(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    ref.current?.querySelector<HTMLElement>(`[data-autofocus], ${TABBABLE}`)?.focus();
    return () => before?.focus?.();
  }, []);
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent): void => {
      if (e.key === 'Escape') {
        onClose();
        return;
      }
      const node = ref.current;
      if (e.key !== 'Tab' || node === null) return;
      const all = [...node.querySelectorAll<HTMLElement>(TABBABLE)];
      const first = all[0];
      const last = all.at(-1);
      if (first === undefined || last === undefined) return;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);
  return ref;
}

/** A panel at the right over the dimmed page (a finding, a log entry): it slides in; Escape or Close closes it. */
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

export interface DialogProps {
  /** The 18/26 700 title; the dialog is named by it. */
  readonly title: string;
  /** One grey sentence under the title: the consequence, said once. */
  readonly sub?: ReactNode;
  readonly onClose: () => void;
  /** The buttons at the right of the foot: Cancel, then the primary one ("Save changes"). */
  readonly actions?: ReactNode;
  /** A confirm that asks before something happens (`alertdialog`). */
  readonly alert?: boolean;
  readonly children?: ReactNode;
}

/**
 * How wide a dialog is: 540px by default; `narrow` 440px (a short confirm), `roomy`
 * 600px (a list of choices), `wide` 720px (a form with a table or a long field).
 */
export type DialogSize = 'default' | 'narrow' | 'roomy' | 'wide';

/** `wide` is the older spelling of `size="wide"`; a dialog names one or the other. */
export type DialogWidth = { readonly size?: DialogSize; readonly wide?: never } | { readonly wide?: boolean; readonly size?: never };

/**
 * A dialog over the dimmed page: 540px (`size`: 440px `narrow`, 600px `roomy`, 720px `wide`), its title, the body and the
 * buttons at the right of its foot. It rises in 300ms over a 200ms backdrop fade; focus
 * moves into it and stays there, Escape closes it, and focus goes back to its opener.
 */
export function Dialog({ title, sub, onClose, actions, wide = false, size = wide ? 'wide' : 'default', alert = false, children }: DialogProps & DialogWidth) {
  const ref = useDismiss(onClose);
  const id = useId();
  return (
    <div className="modal-backdrop">
      <div ref={ref} className={cx('dialog', size !== 'default' && size)} role={alert ? 'alertdialog' : 'dialog'} aria-modal="true" aria-labelledby={`${id}-t`} aria-describedby={sub === undefined ? undefined : `${id}-s`}>
        <h2 className="dialog-title" id={`${id}-t`}>
          {title}
        </h2>
        {sub !== undefined && (
          <p className="dialog-sub" id={`${id}-s`}>
            {sub}
          </p>
        )}
        {children !== undefined && <div className="dialog-body">{children}</div>}
        {actions !== undefined && <div className="dialog-actions">{actions}</div>}
      </div>
    </div>
  );
}

/** The usual foot of a dialog: Cancel, then the primary action. */
export function DialogActions({ onCancel, confirm, onConfirm, danger = false, pending = false }: { readonly onCancel: () => void; readonly confirm: string; readonly onConfirm: () => void; readonly danger?: boolean; readonly pending?: boolean }) {
  return (
    <>
      <Button variant="secondary" onClick={onCancel}>
        {parts.cancel}
      </Button>
      <Button variant={danger ? 'danger' : 'primary'} pending={pending} onClick={onConfirm}>
        {confirm}
      </Button>
    </>
  );
}

// ---- badges, a state's dot, the "+ Filter" chip ----

/** A state as a dot and a word ("● Active", "● Enabled"). */
export function StatusDot({ tone = 'grey', children }: { readonly tone?: 'ok' | 'warn' | 'bad' | 'info' | 'grey'; readonly children: ReactNode }) {
  return <span className={cx('status-dot', tone !== 'grey' && tone)}>{children}</span>;
}

/**
 * A list page's filter chip: "+ Status" (dashed) while nothing is filtered, "Status:
 * Active ×" once a value is set. `onOpen` opens the choice (a Picker or a Menu the host
 * shows); × runs `onClear`.
 */
export function FilterChip({ name, value, onOpen, onClear }: { readonly name: string; readonly value?: string; readonly onOpen: () => void; readonly onClear?: () => void }) {
  if (value === undefined) {
    return (
      <button type="button" className="filter-chip" onClick={onOpen}>
        {parts.filterAdd(name)}
      </button>
    );
  }
  return (
    <span className="filter-chip set">
      <button type="button" onClick={onOpen}>
        {parts.filterSet(name, value)}
      </button>
      {onClear && (
        <button type="button" aria-label={parts.filterClear(name)} onClick={onClear}>
          <Icon name="x" size={12} />
        </button>
      )}
    </span>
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
 * alone, for a page that is not inside the workspace (the account settings:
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
