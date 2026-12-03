// Live activity (Console-Live): every decision as machines make it. New rows are tinted
// for a moment; Pause keeps the table still and counts what arrives meanwhile.

import { useState } from 'react';
import { Button } from '../../components/Button';
import { DataTable } from '../../components/DataTable';
import { Chips } from '../../components/Filters';
import { PageHeader } from '../../components/PageHeader';
import { RuleTag, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useLiveDecisions, useLiveSummary } from '../../data/hooks';
import type { Decision, ToolFilter, Verdict } from '../../data/types';
import { VERDICT_TONE, callLabel, toolLabel } from '../../lib/calls';
import { useConsoleConfig } from '../../lib/config';
import { formatClock, formatCount, formatMillis } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const ROWS = 11;
const VERDICTS: readonly Verdict[] = ['deny', 'review', 'defer', 'allow'];

export default function LivePage() {
  const { mode } = useConsoleConfig();
  const [paused, setPaused] = useState(false);
  const [tools, setTools] = useState<ToolFilter>('all');
  const [verdicts, setVerdicts] = useState<readonly Verdict[]>([]);
  const summary = useLiveSummary();
  const live = useLiveDecisions({ verdicts, tools }, ROWS, paused);
  const s = summary.data;
  const toggleVerdict = (v: Verdict): void => setVerdicts((list) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]));
  const query = verdicts.length === 0 ? m.queryAll : verdicts.map((v) => `verdict:${v}`).join(' OR ');

  return (
    <div className="page page-snug">
      <PageHeader
        title={m.title}
        sub={mode === 'local' ? m.subLocal : m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          <>
            <span className={paused ? 'live-badge live-badge-paused' : 'live-badge'} role="status">
              <span className="live-badge-dot" aria-hidden="true" />
              {paused ? m.paused(formatCount(live.missed)) : m.streaming(s ? formatCount(s.perMinute) : common.none)}
            </span>
            <Button variant="secondary" aria-pressed={paused} onClick={() => setPaused((p) => !p)}>
              {paused ? m.resume : m.pause}
            </Button>
          </>
        }
      />
      {live.isError ? (
        <ErrorState error={live.error} onRetry={() => void live.refetch()} />
      ) : (
        <section className="card card-flush">
          <div className="col toolbar toolbar-stack">
            <div className="search search-query" aria-hidden="true">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8">
                <circle cx="11" cy="11" r="7" />
                <path d="M20 20l-3.5-3.5" />
              </svg>
              <span className="mono query-text">{query}</span>
              <span className="query-hint">{m.queryHint}</span>
            </div>
            <div className="row">
              <Chips label={m.toolLabel} strong size="small" value={tools} onChange={setTools} choices={(['all', 'shell', 'file', 'fetch', 'mcp'] as const).map((t) => ({ value: t, label: m.tools[t] }))} />
              <span className="toolbar-sep" aria-hidden="true" />
              <div role="group" aria-label={m.verdictLabel} className="row filters">
                {VERDICTS.map((v) => (
                  <button key={v} type="button" className={`pill ${VERDICT_TONE[v]} verdict-chip`} aria-pressed={verdicts.includes(v)} onClick={() => toggleVerdict(v)}>
                    {common.verdict[v]} {s ? formatCount(s.today[v]) : ''}
                  </button>
                ))}
              </div>
              <span className="sm push">{m.today}</span>
            </div>
          </div>
          <DataTable<Decision>
            caption={m.caption}
            density="compact"
            rows={live.isPending ? undefined : live.items}
            loading={live.isPending}
            skeletonRows={ROWS}
            rowKey={(d) => d.id}
            empty={m.empty}
            rowClassName={(d) => (live.freshIds.has(d.id) ? 'row-fresh' : undefined)}
            columns={[
              { key: 'time', header: m.cols.time, className: 'mono small muted nowrap', cell: (d) => formatClock(d.at) },
              { key: 'verdict', header: m.cols.verdict, cell: (d) => <VerdictPill verdict={d.verdict} fixed /> },
              {
                key: 'machine',
                header: m.cols.machine,
                className: 'nowrap',
                cell: (d) => (
                  <>
                    <span className="mono">{d.machine}</span> <span className="muted">· {d.agent}</span>
                  </>
                ),
              },
              { key: 'tool', header: m.cols.tool, className: 'mono small', cell: (d) => toolLabel(d) },
              { key: 'call', header: m.cols.call, className: 'mono small clip clip-300', cell: (d) => callLabel(d.call, d.toolKind) },
              { key: 'rule', header: m.cols.rule, cell: (d) => <RuleTag>{d.rules.join(', ')}</RuleTag> },
              { key: 'check', header: m.cols.check, className: 'mono small muted', cell: (d) => formatMillis(d.checkMs) },
            ]}
          />
        </section>
      )}
      <p className="sm">
        <span className="mono">{m.hash}</span> {m.footnote} <span className="mono">{m.watch}</span>
      </p>
    </div>
  );
}
