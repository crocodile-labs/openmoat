// Analytics (F-5-8): calls checked, denied and held, the approval median, the prompt load
// (`openmoat audit stats`), the top rules and severity. The chart has its numbers in a
// table too. The CSV holds counts and rule ids only (Cloud, `exportData`).

import { useState } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { StackBars } from '../../components/charts/StackBars';
import { Button } from '../../components/Button';
import { PlannedButton } from '../../components/Planned';
import { Callout, Ident, KpiStrip, LoadingRows, Panel, QuietAction, Seg, StateBlock, TopBarActions } from '../../components/Parts';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useAnalytics } from '../../data/hooks';
import type { Analytics, Range, RuleBreakdown } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatChange, formatCount, formatMinSec, formatWeekday } from '../../lib/format';
import { common } from '../../messages';
import { m as all } from './messages';

const m = all.activity;
const SEV_TONE = { high: 'bad', medium: 'warn', low: 'grey', info: 'grey' } as const;

function Kpis({ a }: { readonly a: Analytics }) {
  const k = m.kpi;
  const share = a.checked === 0 ? 0 : (a.held / a.checked) * 100;
  return (
    <KpiStrip
      label={k.checked}
      cells={[
        { value: formatCount(a.checked), label: k.checked, ...(a.checkedChange !== null ? { sub: k.checkedFoot(formatChange(a.checkedChange)) } : {}) },
        { value: formatCount(a.denied), label: k.denied, sub: k.deniedFoot(a.deniedRules) },
        { value: formatCount(a.held), label: k.held, sub: k.heldFoot(`${share.toFixed(1)}%`) },
        {
          value: a.medianAnswerMs === null ? common.none : formatMinSec(a.medianAnswerMs),
          label: k.median,
          ...(a.medianAnswerChangeMs !== null ? { sub: k.medianFoot(`${a.medianAnswerChangeMs < 0 ? '−' : '+'}${formatMinSec(Math.abs(a.medianAnswerChangeMs))}`) } : {}),
        },
        { value: a.reviewsPerActiveHour === null ? common.none : a.reviewsPerActiveHour.toFixed(1), label: k.load, sub: k.loadFoot },
        { value: `${formatCount(a.inPolicy)} / ${formatCount(a.machines)}`, label: k.inPolicy, sub: a.inPolicy < a.machines ? k.drifted(a.machines - a.inPolicy) : k.allInPolicy },
      ]}
    />
  );
}

function TopRules({ a }: { readonly a: Analytics }) {
  const [by, setBy] = useState<RuleBreakdown>('agent');
  const cols = a.columns[by].slice(0, 4);
  return (
    <Panel
      title={m.rules.title}
      flush
      aside={<Seg label={m.rules.by} value={by} onChange={setBy} choices={(['agent', 'model', 'person', 'repository'] as const).map((b) => ({ value: b, label: m.rules.breakdown[b] }))} />}
    >
      <table className="tbl dense">
        <caption className="sr-only">{m.rules.caption}</caption>
        <thead>
          <tr>
            <th scope="col">{m.rules.rule}</th>
            <th scope="col">{m.rules.verdict}</th>
            <th scope="col" className="n">
              {m.rules.hits}
            </th>
            {cols.map((c) => (
              <th key={c} scope="col" className="n">
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {a.rules.map((r) => (
            <tr key={r.rule}>
              <td className="mono small strong">
                <Ident value={r.rule} />
              </td>
              <td>
                <VerdictPill verdict={r.verdict} />
              </td>
              <td className="n">{formatCount(r.hits)}</td>
              {cols.map((c) => (
                <td key={c} className="n">
                  {formatCount(r.by[by][c] ?? 0)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {by === 'model' && (
        <p className="meta m0 pad-row">
          {m.rules.modelNote}
        </p>
      )}
    </Panel>
  );
}

export default function AnalyticsPage() {
  const { mode, capabilities, workspaceName, workspaceKind, onAction } = useConsoleConfig();
  const p = useProduct();
  const to = usePath();
  const [range, setRange] = useState<Range>('7d');
  const [exported, setExported] = useState(false);
  const q = useAnalytics(range);
  const a = q.data;
  const team = mode === 'cloud' && workspaceKind === 'team';
  return (
    <div className="page">
      {team && (
        <TopBarActions>
          <QuietAction icon="usage" to={to('analytics/usage')}>
            {m.usage}
          </QuietAction>
          {capabilities.ciRuns && (
            <QuietAction icon="ci" to={to('ci')}>
              {m.ci}
            </QuietAction>
          )}
        </TopBarActions>
      )}
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{mode === 'local' ? m.subLocal(p) : m.sub(p, workspaceName ?? '')}</p>
        </div>
        <div className="row">
          <Seg label={all.range} value={range} onChange={setRange} choices={(['24h', '7d', '30d'] as const).map((r) => ({ value: r, label: all.ranges[r] }))} />
          {!capabilities.exportData && mode === 'cloud' && <PlannedButton label={m.export} />}
          {capabilities.exportData && (
            <Button
              variant="secondary"
              onClick={() => {
                onAction({ type: 'export', screen: 'analytics' });
                setExported(true);
              }}
            >
              {m.export}
            </Button>
          )}
        </div>
      </div>
      {exported && (
        <Callout tone="allow" role="status">
          {m.exported}
        </Callout>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !a ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : a.checked === 0 ? (
        <div className="card flush">
          <StateBlock icon="analytics" title={m.empty.title} body={m.empty.body} action={mode === 'cloud' ? <Link to={to('connect')}>{m.empty.action}</Link> : undefined} />
        </div>
      ) : (
        <>
          <Kpis a={a} />
          <div className="split">
            <div className="split-main">
              <Panel title={m.chart.title(all.rangeWords[range])}>
                <StackBars
                  label={m.chart.label(formatCount(a.checked))}
                  bucketHeader={m.chart.day}
                  series={[
                    { key: 'allow', label: m.chart.allow, tone: 'ok' },
                    { key: 'review', label: m.chart.review, tone: 'warn' },
                    { key: 'deny', label: m.chart.deny, tone: 'bad' },
                  ]}
                  buckets={a.days.map((d) => ({ key: String(d.start), label: formatWeekday(d.start), values: { allow: d.allow, review: d.review, deny: d.deny } }))}
                />
              </Panel>
              <TopRules a={a} />
            </div>
            <div className="split-side">
              <Panel title={m.severity.title}>
                <ul className="plain-list">
                  {a.severity.map((s) => (
                    <li key={s.level} className="row list-line">
                      <Pill tone={SEV_TONE[s.level]}>{m.severity.level[s.level]}</Pill>
                      <b className="num">{formatCount(s.count)}</b>
                      <span className="meta trunc">{s.level === 'info' ? m.severity.info : s.rules.join(', ')}</span>
                    </li>
                  ))}
                </ul>
              </Panel>
            </div>
          </div>
        </>
      )}
    </div>
  );
}
