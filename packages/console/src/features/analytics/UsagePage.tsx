// Usage (F-5-9): tokens, opt-in per machine (`share: usage`, ADR-153). An agent or a count
// that was not reported reads "not reported", never 0; with nothing shared at all the
// page says how to turn it on.

import { useState } from 'react';
import { useProduct } from '../../brand';
import { ShareBar } from '../../components/charts/VerdictBar';
import { KpiStrip, LoadingRows, Panel, QuietAction, Seg, StateBlock, TopBarActions, useTrail } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useUsage } from '../../data/hooks';
import type { Range, TokenCounts, UsageReport } from '../../data/types';
import { usePath } from '../../lib/config';
import { formatCount, formatTokens } from '../../lib/format';
import { common } from '../../messages';
import { shell } from '../../shell/messages';
import { m as all } from './messages';

const m = all.usage;

/** A token count, or "not reported" when nothing in the set reported it (never 0). */
export function tokens(n: number | null): string {
  return n === null ? common.notReported : formatTokens(n);
}

function total(t: TokenCounts): number | null {
  const parts = [t.input, t.output, t.cached, t.reasoning].filter((x): x is number => x !== null);
  return parts.length === 0 ? null : parts.reduce((a, b) => a + b, 0);
}

/** Whether any machine shares usage at all. */
export function anyUsage(u: UsageReport): boolean {
  return u.agents.some((a) => a.tokens || a.model) || total(u.totals) !== null;
}

function Split({ t }: { readonly t: TokenCounts }) {
  const sum = total(t) ?? 0;
  const rows: [string, number | null][] = [
    [m.split.cached, t.cached],
    [m.split.input, t.input],
    [m.split.output, t.output],
    [m.split.reasoning, t.reasoning],
  ];
  return (
    <Panel title={m.split.title}>
      <ul className="plain-list col g12">
        {rows.map(([name, v]) => {
          const share = v === null || sum === 0 ? null : v / sum;
          return (
            <li key={name} className="col g4">
              <span className="row">
                <span className="grow">{name}</span>
                <b className="num">{tokens(v)}</b>
                <span className="meta num share-label">{share === null ? '' : `${Math.round(share * 100)}%`}</span>
              </span>
              {share !== null && <ShareBar share={share} />}
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}

export function UsagePage() {
  const p = useProduct();
  const to = usePath();
  const [range, setRange] = useState<Range>('7d');
  const [by, setBy] = useState<'model' | 'person' | 'agent'>('model');
  const q = useUsage(range);
  const u = q.data;
  useTrail([{ text: shell.nav.analytics, to: to('analytics') }, { text: m.title }]);
  const reporting = u?.agents.filter((a) => a.tokens).length ?? 0;
  const k = m.kpi;
  return (
    <div className="page">
      <TopBarActions>
        <QuietAction icon="analytics" to={to('analytics')}>
          {m.activity}
        </QuietAction>
      </TopBarActions>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(p)}</p>
        </div>
        <div className="row">
          {u && anyUsage(u) && <Pill tone="grey">{m.reporting(reporting, u.agents.length)}</Pill>}
          <Seg label={all.range} value={range} onChange={setRange} choices={(['24h', '7d', '30d'] as const).map((r) => ({ value: r, label: all.ranges[r] }))} />
        </div>
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !u ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : !anyUsage(u) ? (
        <div className="card flush">
          <StateBlock icon="usage" title={m.empty.title} body={m.empty.body} />
        </div>
      ) : (
        <>
          <KpiStrip
            label={k.total}
            cells={[
              { value: tokens(total(u.totals)), label: k.total, sub: all.rangeWords[range] },
              { value: tokens(u.totals.input), label: k.input, sub: k.inputFoot },
              { value: tokens(u.totals.output), label: k.output, sub: k.outputFoot },
              { value: tokens(u.totals.cached), label: k.cached, ...(u.totals.cached !== null && u.totals.input !== null && u.totals.input + u.totals.cached > 0 ? { sub: k.cachedFoot(`${Math.round((u.totals.cached / (u.totals.input + u.totals.cached)) * 100)}%`) } : {}) },
              { value: tokens(u.totals.reasoning), label: k.reasoning, sub: k.reasoningFoot },
            ]}
          />
          <div className="split side-340">
            <div className="split-main">
              <Panel
                title={m.by.title}
                flush
                aside={<Seg label={m.by.label} value={by} onChange={setBy} choices={(['model', 'person', 'agent'] as const).map((b) => ({ value: b, label: m.by.choice[b] }))} />}
              >
                <table className="tbl dense">
                  <caption className="sr-only">{m.by.caption}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{m.by.name[by]}</th>
                      <th scope="col" className="n">{m.by.sessions}</th>
                      <th scope="col" className="n">{m.by.input}</th>
                      <th scope="col" className="n">{m.by.output}</th>
                      <th scope="col" className="n">{m.by.cached}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {u.by[by].map((r) => (
                      <tr key={r.name}>
                        <td className={by === 'model' ? 'mono small strong' : undefined}>{r.name}</td>
                        <td className="n">{formatCount(r.sessions)}</td>
                        <td className="n">{tokens(r.input)}</td>
                        <td className="n">{tokens(r.output)}</td>
                        <td className="n">{tokens(r.cached)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </Panel>
              {u.by.ci.length === 0 && u.ci.runners > 0 && (
                <div className="card flush">
                  <StateBlock icon="machine" title={m.ci.title} body={m.ci.body(u.ci.runners, u.ci.runs)} />
                </div>
              )}
              <Panel title={m.agents.title} flush>
                <table className="tbl dense">
                  <caption className="sr-only">{m.agents.caption}</caption>
                  <tbody>
                    {u.agents.map((a) => (
                      <tr key={a.agent}>
                        <th scope="row" className="th-plain">
                          {a.agent}
                        </th>
                        <td>{a.tokens ? <Pill tone="ok">{m.agents.reported}</Pill> : <span className="meta">{common.notReported}</span>}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </Panel>
            </div>
            <div className="split-side">
              <Split t={u.totals} />
            </div>
          </div>
        </>
      )}
    </div>
  );
}
