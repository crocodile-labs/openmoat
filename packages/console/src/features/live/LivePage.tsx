// Live: every decision as machines make it. New rows are tinted for a moment; "Freeze list"
// keeps the list still and counts what arrives meanwhile (agents and checks keep running).
// A row opens the call's details at the right while the list keeps streaming under it.
// The local console says whether it shows keyed hashes (the default) or each call's masked
// text (`openmoat serve --full-text`).

import { useEffect, useMemo, useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { FilterMenu } from '../../components/FilterMenu';
import type { FilterMenuOption } from '../../components/FilterMenu';
import { SearchBox } from '../../components/Filters';
import { Callout, LoadingRows } from '../../components/Parts';
import { ErrorState } from '../../components/States';
import { useLiveDecisions, useLiveSummary, useThisMachineFacts } from '../../data/hooks';
import type { Decision, ToolFilter, Verdict } from '../../data/types';
import { callLabel } from '../../lib/calls';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatClock, formatCount, formatDuration, formatMillis } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import './live.css';

const ROWS = 12;
const VERDICTS: readonly Verdict[] = ['allow', 'review', 'deny', 'defer'];
const TOOLS: readonly Exclude<ToolFilter, 'all'>[] = ['shell', 'file', 'fetch', 'mcp'];
/** A verdict's dot and words: allowed and deferred grey, held amber, denied red. */
const TONE: Readonly<Record<Verdict, 'a' | 'r' | 'd'>> = { allow: 'a', defer: 'a', review: 'r', deny: 'd' };
const HEX = /^[0-9a-f]{8,}$/;

/** A keyed hash as the stream writes it: its first and last four digits ("cmd#a91f…3c0e"). */
function hashLabel(d: Decision, hash: string): string {
  const prefix = d.toolKind === 'fs.read' || d.toolKind === 'fs.write' ? 'file' : 'cmd';
  return HEX.test(hash) ? `${prefix}#${hash.slice(0, 4)}…${hash.slice(-4)}` : `${prefix}#?`;
}

/** A call as the stream shows it: text from a full-text machine, or a keyed hash. */
function callCell(d: Decision): { readonly text: string; readonly hashed: boolean } {
  if (d.call.shown === 'hash') return { text: hashLabel(d, d.call.hash), hashed: true };
  return { text: callLabel(d.call, d.toolKind), hashed: false };
}

/** The values in `list` with how many rows have each, most first. */
function options(list: readonly string[]): FilterMenuOption[] {
  const counts = new Map<string, number>();
  for (const v of list) counts.set(v, (counts.get(v) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([value, n]) => ({ value, label: value, n }));
}

function VerdictMark({ verdict, children }: { readonly verdict: Verdict; readonly children?: string | undefined }) {
  return (
    <span className={cx('lv-pv', TONE[verdict])}>
      <i aria-hidden="true" />
      {children ?? m.verdict[verdict]}
    </span>
  );
}

/** One call's details at the right of the page, over the stream. Escape or Close closes it. */
function CallDrawer({ d, onClose }: { readonly d: Decision; readonly onClose: () => void }) {
  const to = usePath();
  const now = useNow(10_000);
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);
  const call = callCell(d);
  const rule = d.rules[0];
  return (
    <aside className="lv-drw" aria-label={m.drawer.label}>
      <div className="lv-drw-h">
        <div className="lv-drw-title">
          <VerdictMark verdict={d.verdict}>{d.verdict === 'review' ? m.drawer.held : undefined}</VerdictMark>
          <span className={cx('lv-drw-call', call.hashed && 'hs')}>{call.text}</span>
          <span className="lv-drw-on">{m.drawer.on(d.agent, d.machine, formatClock(d.at))}</span>
        </div>
        <button type="button" className="lv-drw-x" aria-label={m.drawer.close} onClick={onClose}>
          ✕
        </button>
      </div>
      {(d.why !== undefined || d.verdict === 'review') && (
        <div className="lv-drw-why">
          <b>{m.drawer.why[d.verdict]}</b>
          {d.why !== undefined && <span>{d.why}</span>}
          {d.verdict === 'review' && (
            <div className="lv-drw-wait">
              <i aria-hidden="true" />
              {m.drawer.waiting(formatDuration(Math.max(0, now - d.at)), d.machine, d.agent)}
            </div>
          )}
        </div>
      )}
      <dl className="lv-drw-dl">
        <dt>{m.drawer.rule}</dt>
        <dd>
          {rule === undefined ? (
            common.none
          ) : (
            <>
              <span className="lv-code">{d.rules.join(', ')}</span> · {m.drawer.ruleVerdict[d.verdict]}
            </>
          )}
        </dd>
        <dt>{m.drawer.tool}</dt>
        <dd>{m.toolKind[d.toolKind]}</dd>
        <dt>{m.drawer.machine}</dt>
        <dd>{d.machine}</dd>
        <dt>{m.drawer.agent}</dt>
        <dd>{d.agent}</dd>
        <dt>{m.drawer.session}</dt>
        <dd>
          <Link className="lv-drw-link" to={to(`sessions/${d.session}`)}>
            {HEX.test(d.session) ? `${d.session.slice(0, 4)}…${d.session.slice(-4)}` : d.session} ›
          </Link>
        </dd>
        <dt>{m.drawer.check}</dt>
        <dd>{formatMillis(d.checkMs)}</dd>
      </dl>
      <div className="lv-drw-foot">
        <span>{m.drawer.explain}</span>
        <code className="lv-cmd" data-command="">
          {m.drawer.why_cmd}
        </code>
      </div>
    </aside>
  );
}

export default function LivePage() {
  const { mode, clock } = useConsoleConfig();
  /** When the list was frozen, for "List frozen at 10:47:22"; `null` while streaming. */
  const [frozenAt, setFrozenAt] = useState<number | null>(null);
  const frozen = frozenAt !== null;
  const [verdict, setVerdict] = useState<Verdict | 'all'>('all');
  const [tool, setTool] = useState<ToolFilter>('all');
  const [machineF, setMachineF] = useState('all');
  const [agentF, setAgentF] = useState('all');
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<Decision | null>(null);
  const summary = useLiveSummary();
  const live = useLiveDecisions({ verdicts: verdict === 'all' ? [] : [verdict], tools: tool }, ROWS, frozen);
  const machine = useThisMachineFacts(mode === 'local');
  const s = summary.data;
  const fullText = machine.data?.fullText === true;
  const reconnecting = live.stream === 'reconnecting';
  const q = query.trim().toLowerCase();
  const rows = useMemo(
    () =>
      live.items.filter((d) => {
        if (machineF !== 'all' && d.machine !== machineF) return false;
        if (agentF !== 'all' && d.agent !== agentF) return false;
        if (q === '') return true;
        return [callCell(d).text, d.machine, d.agent, ...d.rules].some((t) => t.toLowerCase().includes(q));
      }),
    [live.items, machineF, agentF, q],
  );
  const filtered = verdict !== 'all' || tool !== 'all' || machineF !== 'all' || agentF !== 'all' || q !== '';
  const quiet = !live.isPending && !live.isError && live.items.length === 0 && !filtered && !frozen;
  const hashedMachines = [...new Set(rows.filter((d) => d.call.shown === 'hash').map((d) => d.machine))];
  const sub = mode === 'local' ? m.subLocal : m.sub;

  return (
    <div className="page lv-page">
      <div className="lv-head">
        <h1 className="h1">{m.title}</h1>
        <span className="lv-sub">{sub}</span>
        <span className="grow" />
        {!quiet && (
          <>
            <span className={cx('lv-strm', (frozen || reconnecting) && 'p')} role="status">
              <i aria-hidden="true" />
              {frozen ? m.frozen(formatCount(live.missed)) : reconnecting ? m.reconnectingShort : m.streaming(s ? formatCount(s.perMinute) : null)}
            </span>
            {frozen ? (
              <Button onClick={() => setFrozenAt(null)}>{m.resume}</Button>
            ) : (
              <Button variant="secondary" title={m.freezeHint} onClick={() => setFrozenAt(clock())}>
                {m.freeze}
              </Button>
            )}
          </>
        )}
      </div>
      {reconnecting && (
        <Callout tone="review" role="status" icon="alert">
          <b>{m.reconnecting.title}</b> {m.reconnecting.body}
        </Callout>
      )}
      {mode === 'local' && machine.data !== undefined && (
        <Callout tone={fullText ? 'review' : 'info'}>
          <b>{fullText ? m.fullText.title : m.metadataOnly.title}.</b> {fullText ? m.fullText.body : m.metadataOnly.body}
        </Callout>
      )}
      {quiet ? (
        <section className="lv-quiet">
          <span className="lv-strm">
            <i aria-hidden="true" />
            {m.streaming(null)}
          </span>
          <b>{m.quiet.title}</b>
          <span>{m.quiet.body}</span>
        </section>
      ) : (
        <>
          <div className="filter-bar">
            <SearchBox label={m.search} placeholder={m.search} value={query} onChange={setQuery} />
            <FilterMenu name={m.filters.verdict} icon="verdict" value={verdict} onChange={(v) => setVerdict(v as Verdict | 'all')} options={VERDICTS.map((v) => ({ value: v, label: m.verdict[v] }))} />
            <FilterMenu name={m.filters.tool} icon="tool" value={tool} onChange={(v) => setTool(v as ToolFilter)} options={TOOLS.map((t) => ({ value: t, label: m.tools[t] }))} />
            <FilterMenu name={m.filters.machine} icon="machine" value={machineF} onChange={setMachineF} options={options(live.items.map((d) => d.machine))} />
            <FilterMenu name={m.filters.agent} icon="agent" value={agentF} onChange={setAgentF} options={options(live.items.map((d) => d.agent))} />
            <span className="grow" />
            {s && <span className="lv-today">{m.today(formatCount(s.today.allow + s.today.defer + s.today.review + s.today.deny), formatCount(s.today.review), formatCount(s.today.deny))}</span>}
          </div>
          {frozenAt !== null && (
            <div className="lv-pban" role="status">
              <span>
                {m.frozenAt(formatClock(frozenAt))}
                <b>{m.frozenNew(formatCount(live.missed))}</b>
                {m.frozenTail(live.missedBy.review === 0 ? null : formatCount(live.missedBy.review))}
              </span>
              <span className="grow" />
              <Button onClick={() => setFrozenAt(null)}>{m.resume}</Button>
            </div>
          )}
          {live.isError ? (
            <ErrorState error={live.error} onRetry={() => void live.refetch()} />
          ) : live.isPending ? (
            <div className="lv-tbl">
              <LoadingRows rows={8} />
            </div>
          ) : (
            <section className="lv-tbl" aria-label={m.caption} role="table">
              <div className="lv-row lv-h" role="row">
                <span role="columnheader">{m.cols.time}</span>
                <span role="columnheader">{m.cols.verdict}</span>
                <span role="columnheader">{m.cols.machine}</span>
                <span role="columnheader">{m.cols.tool}</span>
                <span role="columnheader">{m.cols.call}</span>
                <span role="columnheader">{m.cols.rule}</span>
                <span role="columnheader" className="lv-ms">
                  {m.cols.check}
                </span>
              </div>
              {rows.length === 0 && (
                <div className="lv-row lv-none" role="row">
                  <span role="cell">{m.noMatch}</span>
                </div>
              )}
              {rows.map((d) => {
                const call = callCell(d);
                return (
                  <div key={d.id} role="row" className={cx('lv-row', live.freshIds.has(d.id) && 'new', open?.id === d.id && 'sel')}>
                    <span role="cell" className="lv-t">
                      {formatClock(d.at)}
                    </span>
                    <span role="cell">
                      <VerdictMark verdict={d.verdict} />
                    </span>
                    <span role="cell" className="lv-cut">
                      {d.machine} · <span className="lv-agent">{d.agent}</span>
                    </span>
                    <span role="cell">{m.toolKind[d.toolKind]}</span>
                    <span role="cell" className={cx('lv-c', call.hashed && 'hs')}>
                      <button type="button" className="lv-open" aria-label={m.openCall(call.text)} onClick={() => setOpen(d)}>
                        {call.text}
                      </button>
                    </span>
                    <span role="cell" className="lv-r">
                      {d.rules.join(', ') || common.none}
                    </span>
                    <span role="cell" className="lv-ms">
                      {formatMillis(d.checkMs)}
                    </span>
                  </div>
                );
              })}
            </section>
          )}
          <div className="lv-foot">
            {hashedMachines.length > 0 && <span>{m.hashedFrom(hashedMachines.join(', '))}</span>}
            <span className="grow" />
            <span>{m.terminal}</span>
            <code className="lv-code" data-command="">
              {m.watch}
            </code>
          </div>
        </>
      )}
      {open !== null && <CallDrawer d={open} onClose={() => setOpen(null)} />}
    </div>
  );
}
