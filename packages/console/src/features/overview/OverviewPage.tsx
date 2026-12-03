// Overview: Console-Overview (a team), Console-Overview-Personal (one person's machines,
// and the local console), Console-EmptyMachines (no machine has reported yet).

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { DayBars } from '../../components/charts/DayBars';
import { CommandBox } from '../../components/CommandBox';
import { DataTable } from '../../components/DataTable';
import { RangeGroup } from '../../components/Filters';
import { KpiSkeleton, KpiTile } from '../../components/KpiTile';
import { AttentionList, TopList } from '../../components/Lists';
import { PageHeader } from '../../components/PageHeader';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useOverview, useShellInfo } from '../../data/hooks';
import type { Decision, Overview, Range } from '../../data/types';
import { callLabel } from '../../lib/calls';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatCount, formatHm, formatMillis } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { SetupCard } from './SetupCard';

const DOCS = 'https://openmoat.dev/docs/';
const RANGES = (['24h', '7d', '30d'] as const).map((value) => ({ value, label: m.ranges[value] }));

function Tiles({ o, personal }: { readonly o: Overview; readonly personal: boolean }) {
  const t = m.tiles;
  if (personal) {
    return (
      <div className="grid4">
        <KpiTile label={t.decisions} value={formatCount(o.decisions)} foot={t.today} />
        <KpiTile label={t.denied} value={formatCount(o.denied)} foot={t.deniedFoot} />
        <KpiTile label={t.held} value={formatCount(o.held)} foot={t.heldFootPersonal} />
        <KpiTile label={t.machines} value={formatCount(o.machines)} foot={o.setup.firstMachine?.name ?? ''} />
      </div>
    );
  }
  return (
    <div className="grid6">
      <KpiTile label={t.decisions} value={formatCount(o.decisions)} foot={t.decisionsFoot} />
      <KpiTile label={t.denied} value={formatCount(o.denied)} foot={t.deniedFoot} tone="bad" />
      <KpiTile label={t.held} value={formatCount(o.held)} foot={t.heldFoot} tone="warn" />
      <KpiTile label={t.waiting} value={formatCount(o.waiting)} foot={t.waitingFoot} tone="warn" />
      <KpiTile label={t.machines} value={formatCount(o.machines)} foot={t.machinesFoot(formatCount(o.machinesReportedToday))} />
      <KpiTile label={t.p95} value={o.p95Ms === null ? common.none : formatMillis(o.p95Ms)} foot={t.p95Foot} />
    </div>
  );
}

function TeamBody({ o }: { readonly o: Overview }) {
  const to = usePath();
  const total = o.days.reduce((n, d) => n + d.allow + d.review + d.deny, 0);
  const peak = Math.max(0, ...o.days.map((d) => d.allow + d.review + d.deny));
  const a = m.attention;
  return (
    <>
      <div className="grid-wide">
        <Card
          title={m.chart.title}
          sub={<span className="mono">{m.chart.meta(formatCount(total), formatCount(peak))}</span>}
          aside={
            <span className="legend" aria-hidden="true">
              <span>
                <span className="key" />
                {m.chart.allow}
              </span>
              <span>
                <span className="key warn" />
                {m.chart.review}
              </span>
              <span>
                <span className="key bad" />
                {m.chart.deny}
              </span>
            </span>
          }
        >
          <DayBars days={o.days} labels={{ chart: m.chart.label(formatCount(total)), day: m.chart.day, allow: m.chart.allow, review: m.chart.review, deny: m.chart.deny }} />
        </Card>
        <Card title={a.title} sub={a.sub}>
          <AttentionList
            rows={[
              { key: 'denied', label: a.denied, value: formatCount(o.attention.deniedToday), tone: 'bad', to: to('findings') },
              { key: 'held', label: a.held, value: formatCount(o.attention.held), tone: 'warn', to: to('approvals') },
              { key: 'off', label: a.offPolicy, value: formatCount(o.attention.offPolicy), tone: 'warn', to: to('machines') },
              { key: 'silent', label: a.silent, value: formatCount(o.attention.silent), tone: 'info', to: to('machines') },
            ]}
          />
        </Card>
      </div>
      <div className="grid4 grid4-wide">
        <TopList title={m.top.rules} mono rows={o.top.rules.map((r) => ({ key: r.name, value: common.ruleCount(formatCount(r.count), common.verdictWord[r.verdict]) }))} />
        <TopList title={m.top.agents} rows={o.top.agents.map((r) => ({ key: r.name, value: common.events(formatCount(r.count)) }))} />
        <TopList title={m.top.machines} mono rows={o.top.machines.map((r) => ({ key: r.name, value: common.events(formatCount(r.count)) }))} />
        <TopList title={m.top.tools} mono rows={o.top.tools.map((r) => ({ key: r.name, value: common.events(formatCount(r.count)) }))} />
      </div>
    </>
  );
}

function PersonalBody({ o }: { readonly o: Overview }) {
  const p = m.personal;
  return (
    <>
      <div className="grid2">
        <Card title={p.latest} className="col">
          <DataTable<Decision>
            caption={p.latest}
            showHeader={false}
            rows={o.latest}
            rowKey={(d) => d.id}
            empty={p.noDecisions}
            columns={[
              { key: 'time', header: '', className: 'mono small', cell: (d) => formatHm(d.at) },
              { key: 'verdict', header: '', cell: (d) => <VerdictPill verdict={d.verdict} /> },
              { key: 'call', header: '', className: 'mono small clip', cell: (d) => callLabel(d.call, d.toolKind) },
              { key: 'rule', header: '', className: 'mono small', cell: (d) => d.rules.join(', ') },
            ]}
          />
        </Card>
        <Card title={p.agents} className="col">
          <DataTable
            caption={p.agents}
            showHeader={false}
            rows={o.agents}
            rowKey={(a) => a.name}
            columns={[
              { key: 'name', header: '', cell: (a) => a.name },
              { key: 'prot', header: '', cell: (a) => <Pill tone={a.protection === 'hook-and-os-sandbox' ? 'ok' : a.protection === 'none' ? 'bad' : 'warn'}>{common.protection[a.protection]}</Pill> },
            ]}
          />
        </Card>
      </div>
      <p className="sm">{p.note}</p>
    </>
  );
}

function EmptyBody() {
  const { mode } = useConsoleConfig();
  const to = usePath();
  const info = useShellInfo();
  const e = m.empty;
  const enrol = info.data?.enrolCommand ?? null;
  return (
    <>
      <div className="grid6">
        {[m.tiles.decisions, m.tiles.denied, m.tiles.held, m.tiles.waiting, m.tiles.machines, m.tiles.p95].map((label) => (
          <KpiTile key={label} label={label} value={common.none} foot={m.tiles.waitingForMachine} tone="none" />
        ))}
      </div>
      <section className="card empty empty-hero" aria-labelledby="om-no-machines">
        <span className="state-icon info lg" aria-hidden="true">
          <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
            <path d="M3 4h18v12H3zM8 20h8M12 16v4" />
          </svg>
        </span>
        <h2 className="empty-title lg" id="om-no-machines">
          {e.title}
        </h2>
        <p className="sub">{e.body}</p>
        {enrol !== null && <CommandBox label={e.enrol} lines={[{ command: enrol }]} className="empty-command" />}
        <div className="row">
          {mode === 'cloud' && (
            <Link className="btn2" to={to('members')}>
              {e.invite}
            </Link>
          )}
          <a className="btn" href={e.guideHref} target="_blank" rel="noreferrer">
            {e.guide}
          </a>
        </div>
        <p className="sm empty-foot">
          {e.notInstalled} <span className="mono">{e.install}</span>
        </p>
      </section>
      <div className="grid2">
        <section className="card card-flush" aria-label={e.recent}>
          <div className="card-bar h2">{e.recent}</div>
          <div className="mini-head lbl">
            {e.recentCols.map((c) => (
              <span key={c}>{c}</span>
            ))}
          </div>
          <p className="mini-empty">
            {e.recentEmpty} <Link to={to('live')}>{e.live}</Link>
          </p>
        </section>
        <section className="card card-flush" aria-label={e.waiting}>
          <div className="card-bar h2">{e.waiting}</div>
          <div className="mini-head lbl">
            {e.waitingCols.map((c) => (
              <span key={c}>{c}</span>
            ))}
          </div>
          <p className="mini-empty">
            {e.waitingEmpty} <span className="mono">{e.watch}</span> {e.waitingEmptyEnd}
          </p>
        </section>
      </div>
    </>
  );
}

export default function OverviewPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const [range, setRange] = useState<Range>('7d');
  const [setupHidden, setSetupHidden] = useState(false);
  const q = useOverview(range);
  const now = useNow(30_000);
  const o = q.data;
  const personal = mode === 'local' || o?.workspace === 'personal';
  const empty = o !== undefined && o.machines === 0;
  const sub = empty ? m.subEmpty : personal ? m.subPersonal : m.sub;
  const showRange = !empty && !personal;

  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={o ? sub : m.sub}
        help={{ topic: empty ? m.helpEmpty : m.help, href: DOCS }}
        actions={
          showRange && o ? (
            <>
              <RangeGroup label={m.range} choices={RANGES} value={range} onChange={setRange} />
              {capabilities.exportData && (
                <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'overview' })}>
                  {m.export}
                </Button>
              )}
            </>
          ) : undefined
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <SkeletonBlock lines={2} />
          <div className="grid6">
            {Array.from({ length: 6 }, (_, i) => (
              <KpiSkeleton key={i} />
            ))}
          </div>
          <div className="grid-wide">
            <SkeletonBlock lines={6} />
            <SkeletonBlock lines={4} />
          </div>
        </>
      )}
      {o && (
        <>
          {!setupHidden && <SetupCard setup={o.setup} personal={personal} now={now} onHide={() => setSetupHidden(true)} />}
          {empty ? (
            <EmptyBody />
          ) : (
            <>
              <Tiles o={o} personal={personal} />
              {personal ? <PersonalBody o={o} /> : <TeamBody o={o} />}
            </>
          )}
        </>
      )}
    </div>
  );
}
