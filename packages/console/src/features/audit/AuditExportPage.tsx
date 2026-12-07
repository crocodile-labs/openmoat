// Audit export (F-5-28): take every decision out (JSON lines or CSV), check each machine's
// latest checkpoint against Cloud's copy (`openmoat audit verify --checkpoint <file>`),
// see the gaps a machine reported, and stream to a SIEM (Business+; otherwise the plan's
// state, and each machine can send directly with ~/.moat/delivery.yaml on any plan).
// Cloud only (`auditExport`); needs `audit.export`.

import { useState } from 'react';
import { Button } from '../../components/Button';
import { Callout, CmdInline, CmdText, Ident, KpiStrip, LoadingRows, Panel, PlanGate, Seg, Select } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useAudit } from '../../data/hooks';
import type { AuditSinkId } from '../../data/types';
import { useConsoleConfig } from '../../lib/config';
import { formatCompact, formatCount, formatWhen } from '../../lib/format';
import { common } from '../../messages';
import { useNow } from '../../lib/config';
import { m } from './messages';

const SINKS: readonly AuditSinkId[] = ['splunk', 'sentinel', 'datadog', 'otlp', 'webhook'];

export default function AuditExportPage() {
  const { onAction } = useConsoleConfig();
  const now = useNow(60_000);
  const q = useAudit();
  const [what, setWhat] = useState<'decisions' | 'checkpoints' | 'activity'>('decisions');
  const [days, setDays] = useState<'30' | '90' | '365'>('30');
  const [format, setFormat] = useState<'jsonl' | 'csv'>('jsonl');
  const [started, setStarted] = useState(false);
  const page = q.data;
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : (
        <>
          <KpiStrip
            label={m.title}
            cells={[
              { value: formatCompact(page.kept), label: m.kpi.kept, sub: m.kpi.keptFoot(page.retentionDays) },
              { value: `${page.witnessed.done} / ${page.witnessed.total}`, label: m.kpi.witnessed, sub: m.kpi.witnessedFoot },
              { value: page.gaps.length, label: m.kpi.gaps, ...(page.gaps[0] ? { sub: m.kpi.gapsFoot(page.gaps[0].machine, page.gaps[0].skipped) } : {}) },
              { value: page.siem === 'available' ? page.sinks.filter((s) => s.connected).length : common.none, label: m.kpi.siem, ...(page.siem === 'plan' ? { sub: m.kpi.siemPlan } : {}) },
            ]}
          />
          <Panel title={m.export.title}>
            <div className="row g12 wrap">
              <Seg label={m.export.what} value={what} onChange={setWhat} choices={(['decisions', 'checkpoints', 'activity'] as const).map((v) => ({ value: v, label: m.export.whatChoice[v] }))} />
              <label className="sr-only" htmlFor="om-audit-range">
                {m.export.range}
              </label>
              <Select id="om-audit-range"  value={days} onChange={(e) => setDays(e.target.value as '30' | '90' | '365')}>
                {(['30', '90', '365'] as const).map((d) => (
                  <option key={d} value={d}>
                    {m.export.days(Number(d))}
                  </option>
                ))}
              </Select>
              <Seg label={m.export.format} value={format} onChange={setFormat} choices={[{ value: 'jsonl' as const, label: m.export.jsonl }, { value: 'csv' as const, label: m.export.csv }]} />
              <span className="grow" />
              <Button
                onClick={() => {
                  onAction({ type: 'export-audit', what, format, days: Number(days) as 30 | 90 | 365 });
                  setStarted(true);
                }}
              >
                {m.export.button}
              </Button>
            </div>
            {started && (
              <div className="mt12">
                <Callout tone="allow" role="status">
                  {m.export.started}
                </Callout>
              </div>
            )}
          </Panel>
          <div className="split side-400">
            <div className="split-main">
              <Panel title={m.checkpoints.title} flush aside={<CmdInline command={m.checkpoints.command} />}>
                <table className="tbl dense">
                  <caption className="sr-only">{m.checkpoints.title}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{m.checkpoints.cols.machine}</th>
                      <th scope="col">{m.checkpoints.cols.latest}</th>
                      <th scope="col">{m.checkpoints.cols.root}</th>
                      <th scope="col" className="n">{m.checkpoints.cols.events}</th>
                      <th scope="col">{m.checkpoints.cols.status}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {page.checkpoints.length === 0 ? (
                      <tr>
                        <td colSpan={5} className="empty-row">
                          {m.checkpoints.none}
                        </td>
                      </tr>
                    ) : (
                      page.checkpoints.map((c) => (
                        <tr key={c.machine}>
                          <td>
                            <Ident value={c.machine} />
                          </td>
                          <td>{m.checkpoints.latest(formatWhen(c.at, now), c.witnesses)}</td>
                          <td className="mono small">{c.root}</td>
                          <td className="n">{formatCount(c.events)}</td>
                          <td>
                            <Pill tone={c.status === 'matches' ? 'ok' : c.status === 'gap' ? 'warn' : 'bad'}>{c.status === 'gap' ? m.checkpoints.gap(c.skipped) : m.checkpoints.status[c.status]}</Pill>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </Panel>
            </div>
            <div className="split-side">
              <Panel title={m.siem.title} flush>
                {page.siem === 'plan' ? (
                  <PlanGate feature={m.siem.feature} plan={m.siem.plan} body={m.siem.gateBody} />
                ) : (
                  <ul className="rows">
                    {SINKS.map((id) => {
                      const sink = page.sinks.find((s) => s.id === id);
                      return (
                        <li key={id}>
                          <span className="row-main">
                            <span className="strong">{m.siem.sinks[id].name}</span>
                            <span className="meta">{m.siem.sinks[id].sub}</span>
                          </span>
                          {sink?.connected ? (
                            <Pill tone="ok">{m.siem.connected}</Pill>
                          ) : (
                            <Button variant="secondary" onClick={() => onAction({ type: 'connect-sink', sink: id })}>
                              {m.siem.connect}
                            </Button>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </Panel>
            </div>
          </div>
          <p className="meta m0">
            {m.direct} <CmdText>{m.deliveryFile}</CmdText>
            {m.directCheck} <CmdInline command={m.deliverStatus} />
          </p>
        </>
      )}
    </div>
  );
}
