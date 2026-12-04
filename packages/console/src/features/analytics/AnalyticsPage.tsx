// Analytics · Activity (Analytics-Activity): what OpenMoat checked, stopped and held,
// per day, per rule and by severity. The charts that were on the old Overview live here.

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { StackMeter } from '../../components/charts/Meters';
import { StackBars } from '../../components/charts/StackBars';
import { DataTable } from '../../components/DataTable';
import { Chips, RangeGroup } from '../../components/Filters';
import { KpiSkeleton, KpiTile } from '../../components/KpiTile';
import { PageHeader } from '../../components/PageHeader';
import { VerdictPill } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useAnalytics } from '../../data/hooks';
import type { Analytics, Range, RuleActivity, RuleBreakdown } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatChange, formatCount, formatMinSec, formatWeekday } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const a = m.activity;
export const RANGES = (['24h', '7d', '30d'] as const).map((value) => ({ value, label: m.ranges[value] }));

function Kpis({ x }: { readonly x: Analytics }) {
  const to = usePath();
  const k = a.kpi;
  const share = x.checked > 0 ? `${((x.held / x.checked) * 100).toFixed(1)}%` : '0%';
  const drifted = x.machines - x.inPolicy;
  return (
    <div className="grid6">
      <KpiTile label={k.checked} value={formatCount(x.checked)} foot={x.checkedChange === null ? undefined : k.checkedFoot(formatChange(x.checkedChange))} />
      <KpiTile label={k.denied} value={formatCount(x.denied)} foot={k.deniedFoot(x.deniedRules)} tone="bad" />
      <KpiTile label={k.held} value={formatCount(x.held)} foot={k.heldFoot(share)} tone="warn" />
      <KpiTile
        label={k.median}
        value={x.medianAnswerMs === null ? common.none : formatMinSec(x.medianAnswerMs)}
        foot={x.medianAnswerChangeMs === null ? undefined : k.medianFoot(`${x.medianAnswerChangeMs < 0 ? '−' : '+'}${formatMinSec(Math.abs(x.medianAnswerChangeMs))}`)}
      />
      <KpiTile label={k.load} value={x.reviewsPerActiveHour === null ? common.none : x.reviewsPerActiveHour.toFixed(1)} foot={k.loadFoot} />
      <KpiTile
        label={k.inPolicy}
        value={`${formatCount(x.inPolicy)} / ${formatCount(x.machines)}`}
        foot={drifted > 0 ? <Link to={to('fleet')}>{k.drifted(drifted)}</Link> : k.allInPolicy}
      />
    </div>
  );
}

function RulesTable({ x }: { readonly x: Analytics }) {
  const to = usePath();
  const [by, setBy] = useState<RuleBreakdown>('agent');
  const columns = x.columns[by];
  const r = a.rules;
  return (
    <section className="card card-flush" aria-labelledby="om-top-rules">
      <div className="row card-bar">
        <h2 className="h2" id="om-top-rules">
          {r.title}
        </h2>
        <span className="push">
          <Chips label={r.by} size="small" value={by} onChange={setBy} choices={(['agent', 'person', 'model', 'repository'] as const).map((v) => ({ value: v, label: r.breakdown[v] }))} />
        </span>
      </div>
      <DataTable<RuleActivity>
        caption={r.caption}
        rows={x.rules}
        rowKey={(row) => row.rule}
        empty={a.empty}
        columns={[
          {
            key: 'rule',
            header: r.rule,
            cell: (row) => (
              <Link to={to('policies')} title={r.edit}>
                <span className="mono">{row.rule}</span>
              </Link>
            ),
          },
          { key: 'verdict', header: r.verdict, cell: (row) => <VerdictPill verdict={row.verdict} /> },
          { key: 'hits', header: r.hits, className: 'n mono', cell: (row) => formatCount(row.hits) },
          ...columns.map((c) => ({ key: `c:${c}`, header: <span className={by === 'model' || by === 'repository' ? 'mono' : undefined}>{c}</span>, className: 'n mono', cell: (row: RuleActivity) => formatCount(row.by[by][c] ?? 0) })),
        ]}
      />
      {(by === 'model' || by === 'repository') && <p className="sm table-note">{by === 'model' ? r.modelNote : r.repoNote}</p>}
    </section>
  );
}

function Severity({ x }: { readonly x: Analytics }) {
  const s = a.severity;
  const tone = { high: 'bad', medium: 'warn', low: 'info', info: 'grey' } as const;
  return (
    <Card title={s.title} className="col severity-card">
      <ul className="plain-list col">
        {x.severity.map((row) => {
          const share = x.checked > 0 ? `${((row.count / x.checked) * 100).toFixed(1)}%` : '0%';
          return (
            <li key={row.level} className="col severity-row">
              <div className="row">
                <span className="strong">{s.level[row.level]}</span>
                <span className="sm push mono">{formatCount(row.count)}</span>
              </div>
              <StackMeter
                label={s.bar(s.level[row.level], formatCount(row.count), share)}
                parts={[
                  { key: 'v', value: row.count, tone: tone[row.level] },
                  { key: 'rest', value: Math.max(0, x.checked - row.count), tone: 'grey' },
                ]}
                className="thin"
              />
              <span className="sm">{row.level === 'info' ? s.info : row.rules.join(', ')}</span>
            </li>
          );
        })}
      </ul>
    </Card>
  );
}

export default function AnalyticsPage() {
  const { mode, capabilities, onAction, workspaceName } = useConsoleConfig();
  const [range, setRange] = useState<Range>('7d');
  const q = useAnalytics(range);
  const to = usePath();
  const x = q.data;
  const c = a.chart;
  return (
    <div className="page">
      <PageHeader
        title={a.title}
        sub={mode === 'local' || workspaceName === null ? a.subLocal : a.sub(workspaceName)}
        help={{ topic: a.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          <>
            <RangeGroup label={m.range} choices={RANGES} value={range} onChange={setRange} />
            <Link className="btn2" to={to('analytics/usage')}>
              {a.usage}
            </Link>
            {capabilities.exportData && (
              <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'analytics' })}>
                {a.export}
              </Button>
            )}
          </>
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <div className="grid6">
            {Array.from({ length: 6 }, (_, i) => (
              <KpiSkeleton key={i} />
            ))}
          </div>
          <SkeletonBlock lines={6} />
          <div className="grid-wide">
            <SkeletonBlock lines={7} />
            <SkeletonBlock lines={5} />
          </div>
        </>
      )}
      {x && x.checked === 0 && (
        <section className="card">
          <EmptyState icon="clock" tone="info" title={a.empty} body={a.emptyBody} />
        </section>
      )}
      {x && x.checked > 0 && (
        <>
          <Kpis x={x} />
          <Card
            title={c.title(m.rangeWords[range])}
            aside={
              <span className="legend" aria-hidden="true">
                <span>
                  <span className="key" />
                  {c.allow}
                </span>
                <span>
                  <span className="key warn" />
                  {c.review}
                </span>
                <span>
                  <span className="key bad" />
                  {c.deny}
                </span>
              </span>
            }
          >
            <StackBars
              label={c.label(formatCount(x.checked))}
              bucketHeader={c.day}
              series={[
                { key: 'allow', label: c.allow, tone: 'ok' },
                { key: 'review', label: c.review, tone: 'warn' },
                { key: 'deny', label: c.deny, tone: 'bad' },
              ]}
              buckets={x.days.map((d) => ({ key: String(d.start), label: formatWeekday(d.start), values: { allow: d.allow, review: d.review, deny: d.deny } }))}
            />
          </Card>
          <div className="grid-wide">
            <RulesTable x={x} />
            <Severity x={x} />
          </div>
        </>
      )}
    </div>
  );
}
