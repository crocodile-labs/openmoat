// Live activity (F-5-15; local F-10-5): every decision as machines make it. New rows are
// tinted for a moment; Pause keeps the table still and counts what arrives meanwhile.
// The local console says whether it shows keyed hashes (the default) or each call's
// masked text (`openmoat serve --full-text`).

import { useState } from 'react';
import { Button } from '../../components/Button';
import { Callout, CmdInline, Ident, LoadingRows, Seg, StateBlock } from '../../components/Parts';
import { VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useLiveDecisions, useLiveSummary, useThisMachineFacts } from '../../data/hooks';
import type { Decision, ToolFilter, Verdict } from '../../data/types';
import { VERDICT_TONE, callLabel } from '../../lib/calls';
import { useConsoleConfig } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatClock, formatCount, formatMillis } from '../../lib/format';
import { keyed } from '../../lib/ids';
import { common } from '../../messages';
import { m } from './messages';

const ROWS = 11;
const VERDICTS: readonly Verdict[] = ['deny', 'review', 'defer', 'allow'];

/** A call as the stream shows it: text from a full-text machine, a keyed hash, or "path not sent". */
function callCell(d: Decision): string {
  if (d.call.shown === 'hash' && d.toolKind !== 'fs.read' && d.toolKind !== 'fs.write') return keyed('cmd', d.call.hash);
  return callLabel(d.call, d.toolKind);
}

export default function LivePage() {
  const { mode, clock } = useConsoleConfig();
  /** When Pause was pressed, for "Paused at 14:09:12"; `null` while streaming. */
  const [pausedAt, setPausedAt] = useState<number | null>(null);
  const paused = pausedAt !== null;
  const [tools, setTools] = useState<ToolFilter>('all');
  const [verdicts, setVerdicts] = useState<readonly Verdict[]>([]);
  const summary = useLiveSummary();
  const live = useLiveDecisions({ verdicts, tools }, ROWS, paused);
  const machine = useThisMachineFacts(mode === 'local');
  const s = summary.data;
  const toggle = (v: Verdict): void => setVerdicts((list) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]));
  const query = verdicts.length === 0 ? m.queryAll : verdicts.map((v) => `verdict:${v}`).join(' OR ');
  const fullText = machine.data?.fullText === true;
  const reconnecting = live.stream === 'reconnecting';

  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{mode === 'local' ? m.subLocal : m.sub}</p>
        </div>
        <div className="row">
          <span className="meta row g6" role="status">
            {!paused && !reconnecting && <span className="dot-live" aria-hidden="true" />}
            {paused ? m.paused(formatCount(live.missed)) : reconnecting ? m.reconnectingShort : m.streaming(s ? formatCount(s.perMinute) : common.none)}
          </span>
          <Button variant="secondary" aria-pressed={paused} onClick={() => setPausedAt((at) => (at === null ? clock() : null))}>
            {paused ? m.resume : m.pause}
          </Button>
        </div>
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
      {pausedAt !== null && <Callout icon="stop">{m.pausedNote(formatClock(pausedAt), formatCount(live.missed))}</Callout>}
      <div className="bar-tools">
        <span className="search" aria-label={m.queryLabel}>
          <span className="mono small">{query}</span>
        </span>
        <Seg label={m.toolLabel} value={tools} onChange={setTools} choices={(['all', 'shell', 'file', 'fetch', 'mcp'] as const).map((t) => ({ value: t, label: m.tools[t] }))} />
        <span className="grow" />
        <div role="group" aria-label={m.verdictLabel} className="row g6">
          {VERDICTS.map((v) => (
            <button key={v} type="button" className={cx('pill', VERDICT_TONE[v], 'verdict-chip')} aria-pressed={verdicts.includes(v)} onClick={() => toggle(v)}>
              {common.verdict[v]} {s ? formatCount(s.today[v]) : ''}
            </button>
          ))}
          <span className="meta">{m.today}</span>
        </div>
      </div>
      {live.isError ? (
        <ErrorState error={live.error} onRetry={() => void live.refetch()} />
      ) : live.isPending ? (
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      ) : live.items.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="live" title={m.quiet.title} body={m.quiet.body} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{m.cols.time}</th>
                <th scope="col">{m.cols.verdict}</th>
                <th scope="col">{m.cols.machine}</th>
                <th scope="col">{m.cols.tool}</th>
                <th scope="col">{m.cols.call}</th>
                <th scope="col">{m.cols.rule}</th>
                <th scope="col">{m.cols.check}</th>
              </tr>
            </thead>
            <tbody>
              {live.items.map((d) => (
                <tr key={d.id} className={live.freshIds.has(d.id) ? 'row-fresh' : undefined}>
                  <td className="meta num nowrap">{formatClock(d.at)}</td>
                  <td>
                    <VerdictPill verdict={d.verdict} fixed />
                  </td>
                  <td className="nowrap">
                    {d.machine} <span className="meta">· {d.agent}</span>
                  </td>
                  <td className="meta">{common.toolKind[d.toolKind]}</td>
                  <td className="mono small clip">{callCell(d)}</td>
                  <td className="mono small">
                    <Ident value={d.rules.join(', ') || common.none} />
                  </td>
                  <td className="meta num">{formatMillis(d.checkMs)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p className="meta m0">
        {m.footnote} <CmdInline command={m.watch} />
      </p>
    </div>
  );
}
