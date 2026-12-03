// Findings (Console-Findings): denied and held calls, grouped for review.

import { useState } from 'react';
import { Button } from '../../components/Button';
import { DataTable } from '../../components/DataTable';
import { Chips } from '../../components/Filters';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useFindings, useMarkReviewed } from '../../data/hooks';
import type { Finding, FindingStatus, FindingType, FindingView, Severity } from '../../data/types';
import { callLabel, toolLabel } from '../../lib/calls';
import { useConsoleConfig, useNow } from '../../lib/config';
import { formatAgo, formatWhen } from '../../lib/format';
import { m } from './messages';

const SEVERITY_CLASS: Record<Severity, string> = { critical: 'sev-critical', high: 'bad', medium: 'warn' };
const STATUS_TONE: Record<FindingStatus, 'warn' | 'info' | 'ok'> = { open: 'warn', waiting: 'info', reviewed: 'ok', declined: 'ok' };
const TYPES: readonly (FindingType | 'all')[] = ['all', 'secrets', 'supply-chain', 'injected-input', 'mcp', 'integrity'];

/** "Bash · cmd#5be1c0…" for a hashed shell call; the text itself for a full-text one. */
function callLine(f: Finding): string {
  const d = f.decision;
  const label = callLabel(d.call, d.toolKind);
  return d.call.shown === 'hash' ? `${toolLabel(d)} · ${label}` : label;
}

export default function FindingsPage() {
  const { capabilities, onAction } = useConsoleConfig();
  const [view, setView] = useState<FindingView>('needs-review');
  const [type, setType] = useState<FindingType | 'all'>('all');
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const q = useFindings(view, type);
  const mark = useMarkReviewed();
  const now = useNow();
  const page = q.data;
  const rows = page?.items;
  const toggle = (id: string): void =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  const allSelected = rows !== undefined && rows.length > 0 && rows.every((r) => selected.has(r.id));
  const markSelected = (): void => {
    mark.mutate([...selected], { onSuccess: () => setSelected(new Set()) });
  };

  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          <>
            {capabilities.exportData && (
              <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'findings' })}>
                {m.exportCsv}
              </Button>
            )}
            {capabilities.markFindings && (
              <Menu
                label={m.markMenu}
                align="end"
                buttonClassName={selected.size > 0 ? 'btn' : 'btn dis'}
                button={
                  <>
                    {mark.isPending && <span className="spin" aria-hidden="true" />}
                    {m.mark(selected.size)} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={[
                  { key: 'mark', label: m.markSelected, disabled: selected.size === 0, onSelect: markSelected },
                  { key: 'clear', label: m.clearSelection, disabled: selected.size === 0, onSelect: () => setSelected(new Set()) },
                ]}
              />
            )}
          </>
        }
      />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <section className="card card-flush">
          <div className="row toolbar toolbar-wrap">
            <Chips
              label={m.viewLabel}
              strong
              value={view}
              onChange={setView}
              choices={(['needs-review', 'reviewed', 'all'] as const).map((v) => ({
                value: v,
                label: m.views[v],
                count: page ? String(v === 'needs-review' ? page.counts.needsReview : v === 'reviewed' ? page.counts.reviewed : page.counts.all) : '',
              }))}
            />
            <span className="toolbar-sep" aria-hidden="true" />
            <Chips label={m.typeLabel} value={type} onChange={setType} choices={TYPES.map((t) => ({ value: t, label: m.types[t] }))} />
            {page?.lastEventAt != null && (
              <span className="sm push">
                <span className="allow-text" aria-hidden="true">
                  ●
                </span>{' '}
                {m.upToDate(formatAgo(page.lastEventAt, now))}
              </span>
            )}
          </div>
          <DataTable<Finding>
            caption={m.caption}
            density="tall"
            rows={rows}
            loading={q.isPending}
            skeletonRows={9}
            rowKey={(f) => f.id}
            empty={m.empty}
            rowClassName={(f) => (selected.has(f.id) ? 'sel' : undefined)}
            columns={[
              {
                key: 'select',
                header: capabilities.markFindings ? (
                  <input type="checkbox" aria-label={m.cols.select} checked={allSelected} onChange={() => setSelected(allSelected ? new Set() : new Set(rows?.map((r) => r.id)))} />
                ) : null,
                className: 'cell-check',
                cell: (f) => (capabilities.markFindings ? <input type="checkbox" aria-label={m.cols.selectRow(f.title)} checked={selected.has(f.id)} onChange={() => toggle(f.id)} /> : null),
              },
              { key: 'when', header: m.cols.observed, className: 'faint nowrap', cell: (f) => formatWhen(f.decision.at, now) },
              { key: 'sev', header: m.cols.severity, cell: (f) => <span className={`pill ${SEVERITY_CLASS[f.severity]}`}>{m.severity[f.severity]}</span> },
              {
                key: 'finding',
                header: m.cols.finding,
                cell: (f) => (
                  <div className="col cell-stack">
                    <span className="strong">{f.title}</span>
                    <span className="mono small faint">{callLine(f)}</span>
                  </div>
                ),
              },
              {
                key: 'verdict',
                header: m.cols.verdict,
                className: 'nowrap',
                cell: (f) => (
                  <>
                    <VerdictPill verdict={f.decision.verdict} /> <span className="mono small">{f.decision.rules.join(', ')}</span>
                  </>
                ),
              },
              {
                key: 'machine',
                header: m.cols.machine,
                className: 'nowrap',
                cell: (f) => (
                  <>
                    <span className="mono">{f.decision.machine}</span> <span className="faint">· {f.decision.agent}</span>
                  </>
                ),
              },
              { key: 'status', header: m.cols.status, cell: (f) => <Pill tone={STATUS_TONE[f.status]}>{m.status[f.status]}</Pill> },
            ]}
          />
          <p className="sm card-foot">
            {m.footnote} <span className="mono">{m.why}</span>
          </p>
        </section>
      )}
    </div>
  );
}
