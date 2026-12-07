// Sessions (F-5-6): every agent session and what was decided. The model shows only from
// machines that report usage (protocol v1.1, opt-in); otherwise "—". Risk follows the
// verdicts: a deny is High, a review Medium, everything allowed Low.
//
// The filters (Person, Machine, Agent, Model, Verdict, Rule, Risk) and the view live in
// the address, so a filtered list can be shared. "Save current filters" keeps them under
// Saved views for this person, in this browser only, and the page says so.

import { useState } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { FilterSelect, SearchBox, plainOptions } from '../../components/Filters';
import { VerdictBar } from '../../components/charts/VerdictBar';
import { Ident, LoadingRows, Person, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { distinct, filterSessions, riskOf } from '../../data/filters';
import type { SessionFilter, SessionRisk, SessionView } from '../../data/filters';
import { useSessions } from '../../data/hooks';
import type { Range, Verdict } from '../../data/types';
import { usePath, useNow } from '../../lib/config';
import { formatCount, formatDuration, formatWhen } from '../../lib/format';
import { isModelName } from '../../lib/ids';
import { useSavedViews } from '../../lib/savedViews';
import { useUrlFilters } from '../../lib/urlState';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { m } from './messages';

const RISK_TONE: Record<SessionRisk, 'bad' | 'warn' | 'grey'> = { high: 'bad', medium: 'warn', low: 'grey' };
const VIEWS: readonly SessionView[] = ['all', 'deny', 'ci', 'team', 'long'];
const VERDICTS: readonly Verdict[] = ['allow', 'defer', 'review', 'deny'];
const RISKS: readonly SessionRisk[] = ['high', 'medium', 'low'];
const RANGES = ['24h', '7d', '30d'] as const;

/** The page's view, period and filters in the address (`?view=deny&agent=Codex&risk=high`). */
const FILTERS = {
  range: { key: 'range', fallback: '24h' as Range, allowed: RANGES },
  view: { key: 'view', fallback: 'all' as SessionView, allowed: VIEWS },
  search: { key: 'q', fallback: '' as string },
  person: { key: 'person', fallback: 'all' as string },
  machine: { key: 'machine', fallback: 'all' as string },
  agent: { key: 'agent', fallback: 'all' as string },
  model: { key: 'model', fallback: 'all' as string },
  verdict: { key: 'verdict', fallback: 'all' as Verdict | 'all', allowed: ['all', ...VERDICTS] },
  rule: { key: 'rule', fallback: 'all' as string },
  risk: { key: 'risk', fallback: 'all' as SessionRisk | 'all', allowed: ['all', ...RISKS] },
} as const;

/** The filters a saved view keeps: everything but the period. */
const SAVED_KEYS = ['view', 'search', 'person', 'machine', 'agent', 'model', 'verdict', 'rule', 'risk'] as const;

export default function SessionsPage() {
  const p = useProduct();
  const to = usePath();
  const now = useNow(30_000);
  const [f, setF] = useUrlFilters(FILTERS);
  const saved = useSavedViews('sessions');
  const [savedNote, setSavedNote] = useState<'saved' | 'failed' | null>(null);
  const q = useSessions(f.range);
  const all = q.data?.items;
  const myTeam = q.data?.myTeam ?? null;
  const filter: SessionFilter = { view: f.view, search: f.search, person: f.person, machine: f.machine, agent: f.agent, model: f.model, verdict: f.verdict, rule: f.rule, risk: f.risk };
  const rows = all ? filterSessions(all, filter, myTeam) : undefined;
  const list = all ?? [];
  const people = distinct(list.map((s) => s.person));
  const machines = distinct(list.map((s) => s.machine));
  const agents = distinct(list.map((s) => s.agent));
  const models = distinct(list.flatMap((s) => (s.model !== null && isModelName(s.model) ? [s.model] : [])));
  const reportsRules = list.some((s) => s.rules !== undefined);
  const rules = distinct(list.flatMap((s) => s.rules ?? []));
  const views = VIEWS.filter((v) => v !== 'team' || (myTeam !== null && myTeam.length > 0));
  const clear = (): void => setF(Object.fromEntries(SAVED_KEYS.map((k) => [k, FILTERS[k].fallback])));
  const filtered = SAVED_KEYS.some((k) => f[k] !== FILTERS[k].fallback);
  const query = new URLSearchParams(SAVED_KEYS.filter((k) => f[k] !== FILTERS[k].fallback).map((k) => [FILTERS[k].key, f[k]])).toString();
  const currentSaved = saved.views.find((v) => v.query === query);
  const nameOf = (): string =>
    SAVED_KEYS.filter((k): k is Exclude<(typeof SAVED_KEYS)[number], 'view'> => k !== 'view' && f[k] !== FILTERS[k].fallback)
      .map((k) => (k === 'search' ? `“${f.search}”` : `${m.filters[k]}: ${k === 'risk' ? m.risk[f.risk as SessionRisk] : k === 'model' && f.model === 'none' ? m.filters.noModel : f[k]}`))
      .concat(f.view !== 'all' ? [m.views[f.view]] : [])
      .join(' · ');
  const apply = (savedQuery: string): void => {
    const params = new URLSearchParams(savedQuery);
    const next: Partial<Record<(typeof SAVED_KEYS)[number], string>> = {};
    for (const k of SAVED_KEYS) next[k] = params.get(FILTERS[k].key) ?? FILTERS[k].fallback;
    setF(next);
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
        <StateBlock icon="session" title={m.empty.title} body={m.empty.body} action={f.range === '24h' ? <button type="button" className="link-button strong" onClick={() => setF({ range: '7d' })}>{m.empty.wider}</button> : undefined} />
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
                  <td>
                    <Ident value={s.machine} />
                  </td>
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
        <Seg label={m.range} value={f.range} onChange={(v) => setF({ range: v })} choices={RANGES.map((r) => ({ value: r, label: m.ranges[r] }))} />
      </div>
      <div className="split side-200">
        <aside className="split-side g6" aria-label={m.saved}>
          <span className="lbl">{m.saved}</span>
          <ul className="plain-list">
            {views.map((v) => (
              <li key={v}>
                <button type="button" className="view-item" aria-pressed={!filtered ? v === 'all' : query === (v === 'all' ? '' : `view=${v}`)} onClick={() => apply(v === 'all' ? '' : `view=${v}`)}>
                  {m.views[v]}
                </button>
              </li>
            ))}
            {saved.views.map((v) => (
              <li key={v.id} className="row g2">
                <button type="button" className="view-item grow" aria-pressed={v.query === query} onClick={() => apply(v.query)} title={v.name}>
                  <span className="trunc">{v.name}</span>
                </button>
                <button type="button" className="icon-btn sm" aria-label={m.removeView(v.name)} onClick={() => saved.remove(v.id)}>
                  <Icon name="x" size={14} />
                </button>
              </li>
            ))}
          </ul>
          <button
            type="button"
            className="btn2 quiet"
            disabled={!filtered || currentSaved !== undefined}
            onClick={() => setSavedNote(saved.save(nameOf(), query) ? 'saved' : 'failed')}
          >
            <Icon name="plus" size={16} />
            {m.saveFilters}
          </button>
          <p className="meta m0" role="status">
            {savedNote === 'failed' ? m.saveFailed : m.savedHere}
          </p>
        </aside>
        <div className="split-main">
          <div className="bar-tools">
            <SearchBox label={m.searchLabel} placeholder={m.search} value={f.search} onChange={(v) => setF({ search: v })} />
            <FilterSelect label={m.filters.person} allLabel={m.filters.anyPerson} value={f.person} onChange={(v) => setF({ person: v })} options={plainOptions(people)} />
            <FilterSelect label={m.filters.machine} allLabel={m.filters.anyMachine} value={f.machine} onChange={(v) => setF({ machine: v })} options={plainOptions(machines)} />
            <FilterSelect label={m.filters.agent} allLabel={m.filters.anyAgent} value={f.agent} onChange={(v) => setF({ agent: v })} options={plainOptions(agents)} />
            <FilterSelect label={m.filters.model} allLabel={m.filters.anyModel} value={f.model} onChange={(v) => setF({ model: v })} options={[...plainOptions(models), { value: 'none', label: m.filters.noModel }]} />
            <FilterSelect label={m.filters.verdict} allLabel={m.filters.anyVerdict} value={f.verdict} onChange={(v) => setF({ verdict: v })} options={VERDICTS.map((v) => ({ value: v, label: m.filters.verdicts[v] }))} />
            {reportsRules && <FilterSelect label={m.filters.rule} allLabel={m.filters.anyRule} value={f.rule} onChange={(v) => setF({ rule: v })} options={plainOptions(rules)} />}
            <FilterSelect label={m.filters.risk} allLabel={m.filters.anyRisk} value={f.risk} onChange={(v) => setF({ risk: v })} options={RISKS.map((r) => ({ value: r, label: m.risk[r] }))} />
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
