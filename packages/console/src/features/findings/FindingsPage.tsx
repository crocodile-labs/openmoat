// Findings: denied and held calls with their severity, for review; and a finding's
// detail in a drawer (`findings/<id>`), the decoy hit (rule `canary`) among them.
// Marking reviewed and the CSV are Cloud only; the local console is read-only.

import { useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { FindingsTabs } from '../../components/FindingsTabs';
import { PlannedButton } from '../../components/Planned';
import { Callout, CmdInline, CmdText, Drawer, Kv, LoadingRows, Seg, Select, StateBlock, useTrail } from '../../components/Parts';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { conflictOf } from '../../data/ConsoleData';
import { useFindings, useMarkReviewed, useReloadFindings } from '../../data/hooks';
import type { Finding, FindingMark, FindingStatus, FindingType, FindingView, Severity } from '../../data/types';
import { callLabel, toolLabel } from '../../lib/calls';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo, formatWhen } from '../../lib/format';
import { keyed } from '../../lib/ids';
import { common } from '../../messages';
import { shell } from '../../shell/messages';
import { m } from './messages';

const SEVERITY_TONE: Record<Severity, 'bad' | 'warn'> = { critical: 'bad', high: 'bad', medium: 'warn' };
const STATUS_TONE: Record<FindingStatus, 'warn' | 'info' | 'ok' | 'grey'> = { open: 'warn', waiting: 'info', reviewed: 'ok', declined: 'grey' };
const TYPES: readonly (FindingType | 'all')[] = ['all', 'secrets', 'supply-chain', 'injected-input', 'mcp', 'integrity'];

function withVersion(id: string, version: number | undefined): FindingMark {
  return version === undefined ? { id } : { id, ifVersion: version };
}

/** "shell · cmd#5be1c0" for a hashed call, the text for a full-text one; a path is never sent. */
function callLine(f: Finding): string {
  const d = f.decision;
  if (d.call.shown === 'text') return callLabel(d.call, d.toolKind);
  if (d.toolKind === 'fs.read' || d.toolKind === 'fs.write') return `${common.toolKind[d.toolKind]} · ${common.pathNotSent}`;
  return `${toolLabel(d)} · ${callLabel(d.call, d.toolKind)}`;
}

function FindingDrawer({ finding, onClose }: { readonly finding: Finding; readonly onClose: () => void }) {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const to = usePath();
  const now = useNow(30_000);
  const d = finding.decision;
  const rule = d.rules[0] ?? common.none;
  const decoy = d.rules.includes('canary');
  const t = m.detail;
  return (
    <Drawer
      label={t.label}
      onClose={onClose}
      head={
        <>
          <Pill tone={SEVERITY_TONE[finding.severity]}>{m.severity[finding.severity]}</Pill>
          <VerdictPill verdict={d.verdict} />
          <span className="mono small">{rule}</span>
        </>
      }
      foot={
        <>
          <Link className="btn2" to={to(`sessions/${d.session}`)}>
            {t.openSession}
          </Link>
          {mode === 'cloud' && capabilities.cases && (
            <Button onClick={() => onAction({ type: 'open-case', from: { session: d.session } })}>{t.openCase}</Button>
          )}
        </>
      }
    >
      <h2 className="st title-lg">
        {decoy ? t.decoyTitle(d.machine, common.verdictWord[d.verdict] === 'deny' ? 'denied' : common.verdictWord[d.verdict]) : finding.title}
      </h2>
      <p className="sub m0">
        {decoy ? t.decoyBody : d.verdict === 'deny' ? t.stopped : t.held}
      </p>
      <Kv
        keyWidth={110}
        rows={[
          [t.machine, d.machine],
          [t.agent, t.session(d.agent, keyed('sess', d.session, 4))],
          [t.tool, callLine(finding)],
          [
            t.rule,
            <>
              <span className="mono">{rule}</span>
              {decoy ? ` · ${t.plantedBy}` : d.why !== undefined ? ` · ${d.why}` : ''}
            </>,
          ],
          [t.when, formatWhen(d.at, now)],
        ]}
      />
      {decoy && <Callout tone="review">{t.decoyTodo}</Callout>}
      {mode === 'local' && (
        <p className="meta m0">
          {t.whyLocal} <CmdInline command={m.why} />
        </p>
      )}
    </Drawer>
  );
}

export default function FindingsPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const { findingId } = useParams();
  const navigate = useNavigate();
  const to = usePath();
  const [view, setView] = useState<FindingView>('needs-review');
  const [type, setType] = useState<FindingType | 'all'>('all');
  const [severity, setSeverity] = useState<Severity | 'all'>('all');
  const [machine, setMachine] = useState('all');
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const q = useFindings(view, type);
  const every = useFindings('all', 'all');
  const mark = useMarkReviewed();
  const reload = useReloadFindings();
  const now = useNow();
  const page = q.data;
  const machines = useMemo(() => [...new Set((page?.items ?? []).map((f) => f.decision.machine))].sort(), [page]);
  const rows = page?.items.filter((f) => (severity === 'all' || f.severity === severity) && (machine === 'all' || f.decision.machine === machine));
  const open = findingId === undefined ? null : (every.data?.items.find((f) => f.id === findingId) ?? null);
  useTrail(open === null ? null : [{ text: shell.nav.findings, to: to('findings') }, { text: open.title }]);

  const toggle = (id: string): void =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  const allSelected = rows !== undefined && rows.length > 0 && rows.every((r) => selected.has(r.id));
  const send = (marks: readonly FindingMark[]): void => {
    mark.mutate(marks, { onSuccess: () => setSelected(new Set()) });
  };
  // Each mark carries the version the person saw: a finding changed meanwhile is a conflict.
  const markSelected = (): void => {
    const version = new Map(rows?.map((r) => [r.id, r.version]));
    send([...selected].map((id) => withVersion(id, version.get(id))));
  };
  const conflict = conflictOf(mark.error);
  const keepMine = (): void => {
    if (!conflict || !mark.variables) return;
    send(mark.variables.map((x) => (conflict.id === undefined || x.id === conflict.id ? withVersion(x.id, conflict.version) : x)));
  };

  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
        <div className="row">
          {capabilities.exportData ? (
            <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'findings' })}>
              {m.exportCsv}
            </Button>
          ) : (
            mode === 'cloud' && <PlannedButton label={m.exportCsv} />
          )}
          {capabilities.markFindings ? (
            <Button disabled={selected.size === 0} pending={mark.isPending} onClick={markSelected}>
              {m.markReviewed}
            </Button>
          ) : (
            mode === 'cloud' && <PlannedButton label={m.markReviewed} variant="primary" />
          )}
        </div>
      </div>
      <FindingsTabs current="" />
      {conflict && (
        <ConflictNotice
          conflict={conflict}
          now={now}
          onReview={() => {
            mark.reset();
            void reload();
          }}
          onKeepMine={keepMine}
          pending={mark.isPending}
        />
      )}
      {mark.isError && !conflict && (
        <Banner tone="bad" role="alert">
          <span>{m.markFailed}</span>
        </Banner>
      )}
      <div className="bar-tools">
        <Seg
          label={m.viewLabel}
          value={view}
          onChange={(v) => {
            setView(v);
            setSelected(new Set());
          }}
          choices={(['needs-review', 'reviewed', 'all'] as const).map((v) => ({
            value: v,
            label: m.views[v],
            ...(page ? { count: v === 'needs-review' ? page.counts.needsReview : v === 'reviewed' ? page.counts.reviewed : page.counts.all } : {}),
          }))}
        />
        <span className="grow" />
        <label className="sr-only" htmlFor="om-f-type">
          {m.typeLabel}
        </label>
        <Select id="om-f-type"  value={type} onChange={(e) => setType(e.target.value as FindingType | 'all')}>
          {TYPES.map((t) => (
            <option key={t} value={t}>
              {m.types[t]}
            </option>
          ))}
        </Select>
        <label className="sr-only" htmlFor="om-f-sev">
          {m.severityLabel}
        </label>
        <Select id="om-f-sev"  value={severity} onChange={(e) => setSeverity(e.target.value as Severity | 'all')}>
          <option value="all">{m.severityAll}</option>
          {(['critical', 'high', 'medium'] as const).map((s) => (
            <option key={s} value={s}>
              {m.severity[s]}
            </option>
          ))}
        </Select>
        <label className="sr-only" htmlFor="om-f-machine">
          {m.machineLabel}
        </label>
        <Select id="om-f-machine"  value={machine} onChange={(e) => setMachine(e.target.value)}>
          <option value="all">{m.machineAll}</option>
          {machines.map((x) => (
            <option key={x} value={x}>
              {x}
            </option>
          ))}
        </Select>
        {page && page.lastEventAt !== null && (
          <span className="meta row g6">
            <span className="dot-live" aria-hidden="true" />
            {m.upToDate(formatAgo(page.lastEventAt, now))}
          </span>
        )}
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : page?.counts.all === 0 && view === 'needs-review' && type === 'all' ? (
        <div className="card flush">
          <StateBlock icon="check" tone="allow" title={m.empty.title} body={m.empty.body} action={<Link to={to('live')}>{m.empty.live}</Link>} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                {capabilities.markFindings && (
                  <th scope="col" className="cell-check">
                    <input type="checkbox" aria-label={m.cols.select} checked={allSelected} onChange={() => setSelected(allSelected ? new Set() : new Set(rows.map((r) => r.id)))} />
                  </th>
                )}
                <th scope="col">{m.cols.observed}</th>
                <th scope="col">{m.cols.severity}</th>
                <th scope="col">{m.cols.finding}</th>
                <th scope="col">{m.cols.verdict}</th>
                <th scope="col">{m.cols.machine}</th>
                <th scope="col">{m.cols.status}</th>
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 ? (
                <tr>
                  <td colSpan={7} className="empty-row">
                    {m.empty.filtered}
                  </td>
                </tr>
              ) : (
                rows.map((f) => (
                  <tr key={f.id} aria-selected={selected.has(f.id) || undefined}>
                    {capabilities.markFindings && (
                      <td className="cell-check">
                        <input type="checkbox" aria-label={m.cols.selectRow(f.title)} checked={selected.has(f.id)} onChange={() => toggle(f.id)} />
                      </td>
                    )}
                    <td className="meta nowrap">{formatWhen(f.decision.at, now)}</td>
                    <td>
                      <Pill tone={SEVERITY_TONE[f.severity]}>{m.severity[f.severity]}</Pill>
                    </td>
                    <td>
                      <span className="cell-stack">
                        <Link className="cell-link strong" to={to(`findings/${encodeURIComponent(f.id)}`)}>
                          {f.title}
                        </Link>
                        <span className="meta mono trunc call-meta">
                          {callLine(f)}
                        </span>
                      </span>
                    </td>
                    <td>
                      <span className="row g6">
                        <VerdictPill verdict={f.decision.verdict} />
                        <span className="mono small">{f.decision.rules[0] ?? common.none}</span>
                      </span>
                    </td>
                    <td>
                      {f.decision.machine} <span className="meta">· {f.decision.agent}</span>
                    </td>
                    <td>
                      <Pill tone={STATUS_TONE[f.status]}>{m.status[f.status]}</Pill>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
      <p className="meta m0">
        {m.footnote} <CmdText>{m.why}</CmdText>
      </p>
      {open !== null && <FindingDrawer finding={open} onClose={() => navigate(to('findings'))} />}
    </div>
  );
}
