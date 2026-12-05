// Sessions (F-5-6): every agent session and what was decided. The model shows only from
// machines that report usage (protocol v1.1, opt-in); otherwise "—". Risk follows the
// verdicts: a deny is High, a review Medium, everything allowed Low.

import { useState } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { SearchBox } from '../../components/Filters';
import { VerdictBar } from '../../components/charts/VerdictBar';
import { LoadingRows, Person, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useSessions } from '../../data/hooks';
import type { Range, SessionRow } from '../../data/types';
import { usePath, useNow } from '../../lib/config';
import { formatCount, formatDuration, formatWhen } from '../../lib/format';
import { isModelName } from '../../lib/ids';
import { common } from '../../messages';
import { m } from './messages';

type View = 'all' | 'deny' | 'ci' | 'long';
type Risk = 'high' | 'medium' | 'low';

export function riskOf(s: SessionRow): Risk {
  return s.verdicts.deny > 0 ? 'high' : s.verdicts.review > 0 ? 'medium' : 'low';
}
const RISK_TONE: Record<Risk, 'bad' | 'warn' | 'grey'> = { high: 'bad', medium: 'warn', low: 'grey' };
const TWO_HOURS = 2 * 3_600_000;

function matchesView(s: SessionRow, v: View): boolean {
  if (v === 'deny') return s.verdicts.deny > 0;
  if (v === 'ci') return s.person === 'CI';
  if (v === 'long') return s.lastCallAt - s.startedAt > TWO_HOURS;
  return true;
}

export default function SessionsPage() {
  const p = useProduct();
  const to = usePath();
  const now = useNow(30_000);
  const [range, setRange] = useState<Range>('24h');
  const [view, setView] = useState<View>('all');
  const [search, setSearch] = useState('');
  const [agent, setAgent] = useState('all');
  const [machine, setMachine] = useState('all');
  const q = useSessions(range);
  const all = q.data?.items;
  const needle = search.trim().toLowerCase();
  const rows = all?.filter(
    (s) =>
      matchesView(s, view) &&
      (agent === 'all' || s.agent === agent) &&
      (machine === 'all' || s.machine === machine) &&
      (needle === '' || [s.agent, s.person, s.machine, s.model ?? ''].some((x) => x.toLowerCase().includes(needle))),
  );
  const agents = [...new Set((all ?? []).map((s) => s.agent))].sort();
  const machines = [...new Set((all ?? []).map((s) => s.machine))].sort();
  const clear = (): void => {
    setView('all');
    setSearch('');
    setAgent('all');
    setMachine('all');
  };

  let body;
  if (q.isError) body = <ErrorState error={q.error} onRetry={() => void q.refetch()} />;
  else if (!rows || !all)
    body = (
      <div className="card flush">
        <LoadingRows rows={6} />
      </div>
    );
  else if (all.length === 0)
    body = (
      <div className="card flush">
        <StateBlock icon="session" title={m.empty.title} body={m.empty.body} action={range === '24h' ? <button type="button" className="link-button strong" onClick={() => setRange('7d')}>{m.empty.wider}</button> : undefined} />
      </div>
    );
  else if (rows.length === 0)
    body = (
      <div className="card flush">
        <StateBlock icon="search" title={m.noMatch.title} body={m.noMatch.body} action={<button type="button" className="btn2" onClick={clear}>{m.noMatch.clear}</button>} />
      </div>
    );
  else
    body = (
      <div className="card flush">
        <table className="tbl dense">
          <caption className="sr-only">{m.caption}</caption>
          <thead>
            <tr>
              <th scope="col">{m.cols.agent}</th>
              <th scope="col">{m.cols.person}</th>
              <th scope="col">{m.cols.machine}</th>
              <th scope="col">{m.cols.started}</th>
              <th scope="col">{m.cols.duration}</th>
              <th scope="col" className="n">{m.cols.calls}</th>
              <th scope="col" className="n">{m.cols.denies}</th>
              <th scope="col">{m.cols.verdicts}</th>
              <th scope="col">{m.cols.risk}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((s) => {
              const risk = riskOf(s);
              return (
                <tr key={s.id}>
                  <td>
                    <span className="cell-stack">
                      <Link className="cell-link strong" to={to(`sessions/${s.id}`)}>
                        {s.agent}
                      </Link>
                      {s.model !== null && isModelName(s.model) ? <span className="mono meta">{s.model}</span> : <span className="meta">{common.none}</span>}
                    </span>
                  </td>
                  <td>
                    <Person name={s.person} />
                  </td>
                  <td>{s.machine}</td>
                  <td className="meta nowrap">{formatWhen(s.startedAt, now)}</td>
                  <td className="nowrap">{formatDuration(s.lastCallAt - s.startedAt)}</td>
                  <td className="n">{formatCount(s.calls)}</td>
                  <td className="n">{formatCount(s.verdicts.deny)}</td>
                  <td>
                    <VerdictBar counts={s.verdicts} />
                  </td>
                  <td>
                    <Pill tone={RISK_TONE[risk]}>{m.risk[risk]}</Pill>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    );

  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(p)}</p>
        </div>
        <Seg label={m.range} value={range} onChange={setRange} choices={(['24h', '7d', '30d'] as const).map((r) => ({ value: r, label: m.ranges[r] }))} />
      </div>
      <div className="split side-200">
        <aside className="split-side g6" aria-label={m.saved}>
          <span className="lbl">{m.saved}</span>
          <ul className="plain-list">
            {(['all', 'deny', 'ci', 'long'] as const).map((v) => (
              <li key={v}>
                <button type="button" className="view-item" aria-pressed={view === v} onClick={() => setView(v)}>
                  {m.views[v]}
                </button>
              </li>
            ))}
          </ul>
        </aside>
        <div className="split-main">
          <div className="bar-tools">
            <SearchBox label={m.searchLabel} placeholder={m.search} value={search} onChange={setSearch} />
            <label className="sr-only" htmlFor="om-s-agent">
              {m.filters.agent}
            </label>
            <select id="om-s-agent" className="select" value={agent} onChange={(e) => setAgent(e.target.value)}>
              <option value="all">{m.filters.anyAgent}</option>
              {agents.map((a) => (
                <option key={a}>{a}</option>
              ))}
            </select>
            <label className="sr-only" htmlFor="om-s-machine">
              {m.filters.machine}
            </label>
            <select id="om-s-machine" className="select" value={machine} onChange={(e) => setMachine(e.target.value)}>
              <option value="all">{m.filters.anyMachine}</option>
              {machines.map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
          </div>
          {body}
          <p className="meta m0">
            {m.legend} {m.legendModel}
          </p>
        </div>
      </div>
    </div>
  );
}
