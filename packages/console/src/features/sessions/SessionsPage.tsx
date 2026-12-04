// Sessions (Sessions-List): every agent session, what OpenMoat decided in it, and its
// risk. The model shows only where the machine reports usage (protocol v1.1, opt-in).

import { useState } from 'react';
import { Link } from 'react-router';
import { StackMeter } from '../../components/charts/Meters';
import { DataTable } from '../../components/DataTable';
import { Chips, RangeGroup, SearchBox } from '../../components/Filters';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useSessions } from '../../data/hooks';
import type { Range, SessionRow } from '../../data/types';
import { useNow, usePath } from '../../lib/config';
import { isModelName } from '../../lib/ids';
import { formatCount, formatHoursMinutes, formatWhen } from '../../lib/format';
import { m } from './messages';

export type Risk = 'high' | 'medium' | 'low';
type View = 'all' | 'deny' | 'ci' | 'long';
type VerdictChoice = 'any' | 'deny' | 'review' | 'clean';

const RISK_TONE: Record<Risk, Tone> = { high: 'bad', medium: 'warn', low: 'ok' };
const RANGES = (['24h', '7d', '30d'] as const).map((value) => ({ value, label: m.ranges[value] }));
const TWO_HOURS = 2 * 3_600_000;

/** High: a call was denied. Medium: one was held for review. Low: everything was allowed. */
export function riskOf(s: SessionRow): Risk {
  if (s.verdicts.deny > 0) return 'high';
  if (s.verdicts.review > 0) return 'medium';
  return 'low';
}

/** The model as the row may show it: only a `ModelName`, never other text a host put there. */
export function modelOf(s: SessionRow): string | null {
  return s.model !== null && isModelName(s.model) ? s.model : null;
}

function FilterMenu({ label, value, values, onChange }: { readonly label: string; readonly value: string; readonly values: readonly string[]; readonly onChange: (v: string) => void }) {
  return (
    <Menu
      label={label}
      buttonClassName="btn2 filter-menu"
      button={
        <>
          {value === 'all' ? label : value} <span aria-hidden="true">⌄</span>
        </>
      }
      items={['all', ...values].map((x) => ({ key: x, label: x === 'all' ? m.filters.any(label) : x, checked: x === value, onSelect: () => onChange(x) }))}
    />
  );
}

export default function SessionsPage() {
  const [range, setRange] = useState<Range>('7d');
  const [view, setView] = useState<View>('all');
  const [search, setSearch] = useState('');
  const [person, setPerson] = useState('all');
  const [machine, setMachine] = useState('all');
  const [agent, setAgent] = useState('all');
  const [model, setModel] = useState('all');
  const [verdict, setVerdict] = useState<VerdictChoice>('any');
  const [risk, setRisk] = useState<Risk | 'all'>('all');
  const q = useSessions(range);
  const now = useNow(30_000);
  const to = usePath();
  const all = q.data?.items ?? [];
  const uniq = (f: (s: SessionRow) => string | null): string[] => [...new Set(all.map(f).filter((x): x is string => x !== null))];
  const needle = search.trim().toLowerCase();
  const rows = q.data?.items.filter((s) => {
    const r = riskOf(s);
    return (
      (view !== 'deny' || s.verdicts.deny > 0) &&
      (view !== 'ci' || s.person === 'CI') &&
      (view !== 'long' || s.lastCallAt - s.startedAt > TWO_HOURS) &&
      (person === 'all' || s.person === person) &&
      (machine === 'all' || s.machine === machine) &&
      (agent === 'all' || s.agent === agent) &&
      (model === 'all' || modelOf(s) === model) &&
      (verdict === 'any' || (verdict === 'deny' ? s.verdicts.deny > 0 : verdict === 'review' ? s.verdicts.review > 0 : s.verdicts.deny + s.verdicts.review === 0)) &&
      (risk === 'all' || r === risk) &&
      (needle === '' || [s.agent, s.person, s.machine, modelOf(s) ?? ''].some((x) => x.toLowerCase().includes(needle)))
    );
  });
  const f = m.filters;
  return (
    <div className="page">
      <PageHeader title={m.title} sub={m.sub} help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }} actions={<RangeGroup label={m.range} choices={RANGES} value={range} onChange={setRange} />} />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <div className="col filter-stack">
            <div className="row toolbar-wrap">
              <SearchBox label={m.searchLabel} placeholder={m.search} value={search} onChange={setSearch} wide />
              <FilterMenu label={f.person} value={person} values={uniq((s) => s.person)} onChange={setPerson} />
              <FilterMenu label={f.machine} value={machine} values={uniq((s) => s.machine)} onChange={setMachine} />
              <FilterMenu label={f.agent} value={agent} values={uniq((s) => s.agent)} onChange={setAgent} />
              <FilterMenu label={f.model} value={model} values={uniq(modelOf)} onChange={setModel} />
              <Menu
                label={f.verdict}
                buttonClassName="btn2 filter-menu"
                button={
                  <>
                    {verdict === 'any' ? f.verdict : m.verdictChoice[verdict]} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={(['any', 'deny', 'review', 'clean'] as const).map((x) => ({ key: x, label: m.verdictChoice[x], checked: x === verdict, onSelect: () => setVerdict(x) }))}
              />
              <Menu
                label={f.risk}
                buttonClassName="btn2 filter-menu"
                button={
                  <>
                    {risk === 'all' ? f.risk : m.risk[risk]} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={(['all', 'high', 'medium', 'low'] as const).map((x) => ({ key: x, label: x === 'all' ? f.any(f.risk) : m.risk[x], checked: x === risk, onSelect: () => setRisk(x) }))}
              />
            </div>
            <div className="row">
              <span className="lbl">{m.saved}</span>
              <Chips label={m.saved} size="small" value={view} onChange={setView} choices={(['all', 'deny', 'ci', 'long'] as const).map((v) => ({ value: v, label: m.views[v] }))} />
            </div>
          </div>
          <section className="card card-flush">
            <DataTable<SessionRow>
              caption={m.caption}
              rows={rows}
              loading={q.isPending}
              skeletonRows={9}
              rowKey={(s) => s.id}
              empty={m.empty}
              columns={[
                {
                  key: 'agent',
                  header: m.cols.agent,
                  cell: (s) => (
                    <>
                      <Link className="strong" to={to(`sessions/${encodeURIComponent(s.id)}`)}>
                        {s.agent}
                      </Link>{' '}
                      <span className="sm">· {modelOf(s) ?? m.noModel}</span>
                      {s.live && <span className="allow-text small"> {m.live}</span>}
                    </>
                  ),
                },
                { key: 'person', header: m.cols.person, cell: (s) => s.person },
                { key: 'machine', header: m.cols.machine, className: 'mono', cell: (s) => s.machine },
                { key: 'started', header: m.cols.started, className: 'sm', cell: (s) => formatWhen(s.startedAt, now) },
                { key: 'duration', header: m.cols.duration, className: 'n', cell: (s) => formatHoursMinutes((s.live ? now : s.lastCallAt) - s.startedAt) },
                { key: 'calls', header: m.cols.calls, className: 'n mono', cell: (s) => formatCount(s.calls) },
                { key: 'denies', header: m.cols.denies, className: 'n mono', cell: (s) => formatCount(s.verdicts.deny) },
                {
                  key: 'verdicts',
                  header: m.cols.verdicts,
                  cell: (s) => (
                    <StackMeter
                      className="verdict-mix"
                      label={m.verdictMix(formatCount(s.verdicts.allow + s.verdicts.defer), formatCount(s.verdicts.review), formatCount(s.verdicts.deny))}
                      parts={[
                        { key: 'allow', value: s.verdicts.allow + s.verdicts.defer, tone: 'ok' },
                        { key: 'review', value: s.verdicts.review, tone: 'warn' },
                        { key: 'deny', value: s.verdicts.deny, tone: 'bad' },
                      ]}
                    />
                  ),
                },
                {
                  key: 'risk',
                  header: <abbr title={m.riskHint}>{m.cols.risk}</abbr>,
                  cell: (s) => {
                    const r = riskOf(s);
                    return <Pill tone={RISK_TONE[r]}>{m.risk[r]}</Pill>;
                  },
                },
              ]}
            />
          </section>
        </>
      )}
    </div>
  );
}
