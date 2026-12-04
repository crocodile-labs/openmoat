// Analytics · Usage (Analytics-Usage): tokens per day, model, person and agent, from the
// agents that report them, on machines that turned on the usage group (ADR-153 §5). A
// count an agent does not report is "not reported", never zero; OpenMoat reads no prompt.

import { useState } from 'react';
import { Link } from 'react-router';
import { Banner } from '../../components/Banner';
import { Card } from '../../components/Card';
import { StackMeter } from '../../components/charts/Meters';
import { StackBars } from '../../components/charts/StackBars';
import { DataTable } from '../../components/DataTable';
import { Chips, RangeGroup } from '../../components/Filters';
import { KpiSkeleton, KpiTile } from '../../components/KpiTile';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useUsage } from '../../data/hooks';
import type { Range, UsageBreakdown, UsageReport, UsageRow } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { isModelName } from '../../lib/ids';
import { formatCount, formatTokens, formatWeekday } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { RANGES } from './AnalyticsPage';

const u = m.usage;

/** A token count, or "not reported" when the agent did not report it: never a zero it did not send. */
function Tokens({ n }: { readonly n: number | null }) {
  return n === null ? <span className="faint not-reported">{common.notReported}</span> : <span className="mono">{formatTokens(n)}</span>;
}

function share(part: number | null, whole: number): string {
  return part === null || whole <= 0 ? common.none : `${Math.round((part / whole) * 100)}%`;
}

function Kpis({ r, range }: { readonly r: UsageReport; readonly range: Range }) {
  const t = r.totals;
  const k = u.kpi;
  const reported = [t.input, t.output, t.cached].filter((x): x is number => x !== null);
  const total = reported.length === 0 ? null : reported.reduce((n, x) => n + x, 0);
  const inputAll = (t.input ?? 0) + (t.cached ?? 0);
  return (
    <div className="grid5">
      <KpiTile label={k.total} value={<Tokens n={total} />} foot={k.totalFoot(m.rangeWords[range])} />
      <KpiTile label={k.input} value={<Tokens n={t.input} />} foot={k.inputFoot} />
      <KpiTile label={k.output} value={<Tokens n={t.output} />} foot={k.outputFoot} />
      <KpiTile label={k.cached} value={<Tokens n={t.cached} />} foot={t.cached === null ? undefined : k.cachedFoot(share(t.cached, inputAll))} />
      <KpiTile label={k.reasoning} value={<Tokens n={t.reasoning} />} foot={k.reasoningFoot} />
    </div>
  );
}

function Split({ r }: { readonly r: UsageReport }) {
  const t = r.totals;
  const s = u.split;
  const rows = [
    { key: 'cached', label: s.cached, value: t.cached, tone: 'info' as const },
    { key: 'input', label: s.input, value: t.input, tone: 'ok' as const },
    { key: 'output', label: s.output, value: t.output, tone: 'warn' as const },
    { key: 'reasoning', label: s.reasoning, value: t.reasoning, tone: 'grey' as const },
  ];
  const whole = rows.reduce((n, x) => n + (x.value ?? 0), 0);
  const words = rows.map((x) => `${x.label} ${x.value === null ? common.notReported : `${formatTokens(x.value)} (${share(x.value, whole)})`}`).join(', ');
  return (
    <Card title={s.title} className="col split-card">
      <StackMeter label={s.label(words)} parts={rows.map((x) => ({ key: x.key, value: x.value ?? 0, tone: x.tone }))} className="tall" />
      <ul className="plain-list col">
        {rows.map((x) => (
          <li key={x.key} className="row split-row">
            <span className={`key-dot seg-${x.tone}`} aria-hidden="true" />
            <span className="grow">{x.label}</span>
            <Tokens n={x.value} />
            <span className="sm split-share">{x.value === null ? '' : share(x.value, whole)}</span>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function AgentsTable({ r }: { readonly r: UsageReport }) {
  const a = u.agents;
  return (
    <Card title={a.title} sub={a.sub} flush className="col">
      <DataTable
        caption={a.caption}
        rows={r.agents}
        rowKey={(x) => x.agent}
        columns={[
          { key: 'agent', header: a.agent, cell: (x) => <span className="strong">{x.agent}</span> },
          { key: 'model', header: a.model, cell: (x) => (x.model ? <Pill tone="ok">{a.yes}</Pill> : <Pill tone="grey">{common.notReported}</Pill>) },
          { key: 'tokens', header: a.tokens, cell: (x) => (x.tokens ? <Pill tone="ok">{a.yes}</Pill> : <Pill tone="grey">{common.notReported}</Pill>) },
          { key: 'machines', header: a.machines, className: 'n mono', cell: (x) => formatCount(x.machines) },
        ]}
      />
    </Card>
  );
}

function ByCard({ r }: { readonly r: UsageReport }) {
  const to = usePath();
  const [by, setBy] = useState<UsageBreakdown>('model');
  const b = u.by;
  const rows = r.by[by];
  return (
    <section className="card card-flush col" aria-labelledby="om-usage-by">
      <div className="row card-bar">
        <h2 className="h2" id="om-usage-by">
          {b.title}
        </h2>
        <span className="push">
          <Chips label={b.label} size="small" value={by} onChange={setBy} choices={(['model', 'person', 'agent', 'ci'] as const).map((v) => ({ value: v, label: b.choice[v] }))} />
        </span>
      </div>
      {by === 'ci' && rows.length === 0 ? (
        <EmptyState
          icon="machine"
          tone="info"
          title={b.ciEmpty}
          body={b.ciEmptyBody(r.ci.runners, r.ci.runs)}
          action={
            <Link className="btn2" to={to('agents')}>
              {b.ciAgents}
            </Link>
          }
        />
      ) : (
        <DataTable<UsageRow>
          caption={b.caption}
          rows={rows}
          rowKey={(x) => x.name}
          empty={u.empty}
          columns={[
            {
              key: 'name',
              header: b.name[by],
              // A model name is shown only in its shape (ModelName); anything else is not a model.
              cell: (x) => (by === 'model' ? <span className="mono">{isModelName(x.name) ? x.name : common.none}</span> : x.name),
            },
            { key: 'sessions', header: b.sessions, className: 'n mono', cell: (x) => formatCount(x.sessions) },
            { key: 'input', header: b.input, className: 'n', cell: (x) => <Tokens n={x.input} /> },
            { key: 'output', header: b.output, className: 'n', cell: (x) => <Tokens n={x.output} /> },
            { key: 'cached', header: b.cached, className: 'n', cell: (x) => <Tokens n={x.cached} /> },
          ]}
        />
      )}
    </section>
  );
}

export function UsagePage() {
  const { mode, workspaceName } = useConsoleConfig();
  const [range, setRange] = useState<Range>('7d');
  const q = useUsage(range);
  const to = usePath();
  const r = q.data;
  const c = u.chart;
  const reporting = r ? r.agents.filter((x) => x.tokens).length : 0;
  const total = r ? r.days.reduce((n, d) => n + d.input + d.output + d.cached, 0) : 0;
  return (
    <div className="page">
      <PageHeader
        title={u.title}
        sub={mode === 'local' || workspaceName === null ? u.subLocal : u.sub(workspaceName)}
        help={{ topic: u.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          <>
            <RangeGroup label={m.range} choices={RANGES} value={range} onChange={setRange} />
            <Link className="btn2" to={to('analytics')}>
              {u.activity}
            </Link>
          </>
        }
      />
      <Banner tone="info" className="usage-banner">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z" />
        </svg>
        <b>{u.banner}</b>
        <Pill tone="grey">{u.opt}</Pill>
        {r && r.agents.length > 0 && <span className="sm push">{u.reporting(reporting, r.agents.length)}</span>}
      </Banner>
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <div className="grid5">
            {Array.from({ length: 5 }, (_, i) => (
              <KpiSkeleton key={i} />
            ))}
          </div>
          <div className="grid-wide">
            <SkeletonBlock lines={6} />
            <SkeletonBlock lines={5} />
          </div>
        </>
      )}
      {r && r.agents.length === 0 && (
        <section className="card">
          <EmptyState icon="clock" tone="info" title={u.empty} body={u.emptyBody} />
        </section>
      )}
      {r && r.agents.length > 0 && (
        <>
          <Kpis r={r} range={range} />
          <div className="grid-wide">
            <Card
              title={c.title}
              aside={
                <span className="legend" aria-hidden="true">
                  <span>
                    <span className="key info" />
                    {c.cached}
                  </span>
                  <span>
                    <span className="key" />
                    {c.input}
                  </span>
                  <span>
                    <span className="key warn" />
                    {c.output}
                  </span>
                </span>
              }
            >
              <StackBars
                label={c.label(formatTokens(total))}
                bucketHeader={c.day}
                format={formatTokens}
                series={[
                  { key: 'cached', label: c.cached, tone: 'info' },
                  { key: 'input', label: c.input, tone: 'ok' },
                  { key: 'output', label: c.output, tone: 'warn' },
                ]}
                buckets={r.days.map((d) => ({ key: String(d.start), label: formatWeekday(d.start), values: { cached: d.cached, input: d.input, output: d.output } }))}
              />
            </Card>
            <Split r={r} />
          </div>
          <div className="grid2">
            <AgentsTable r={r} />
            <ByCard r={r} />
          </div>
        </>
      )}
    </div>
  );
}
