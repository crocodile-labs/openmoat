// Secrets (Console-Secrets): which tokens are brokered, never their values.

import { Card } from '../../components/Card';
import { CommandBox } from '../../components/CommandBox';
import { DataTable } from '../../components/DataTable';
import { KpiTile } from '../../components/KpiTile';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useSecrets } from '../../data/hooks';
import type { BrokeredSecret } from '../../data/types';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

function DenyTile({ label, rule, value }: { readonly label: string; readonly rule: string; readonly value: string }) {
  return (
    <div className="kpi kpi-alert bad">
      <span className="col">
        <span className="kpi-alert-label">{label}</span>
        <span className="mono small">{rule}</span>
      </span>
      <span className="kpi-alert-value">{value}</span>
    </div>
  );
}

export default function SecretsPage() {
  const q = useSecrets();
  const page = q.data;
  const t = m.tiles;
  const lock = (
    <span className="info-badge">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
        <path d="M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z" />
      </svg>
      {m.noValue}
    </span>
  );
  return (
    <div className="page page-snug">
      <PageHeader title={m.title} sub={m.sub} help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }} actions={lock} />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <div className="grid4">
            <KpiTile label={t.brokered} value={page ? formatCount(page.items.length) : common.none} foot={t.brokeredFoot} />
            <KpiTile label={t.machines} value={page ? formatCount(page.machinesUsing) : common.none} foot={t.machinesFoot(page ? formatCount(page.machines) : common.none)} />
            <DenyTile label={t.placeholder} rule={t.placeholderRule} value={page ? formatCount(page.denied.placeholderEgress) : common.none} />
            <DenyTile label={t.token} rule={t.tokenRule} value={page ? formatCount(page.denied.tokenEgress) : common.none} />
          </div>
          <Card title={m.table} sub={m.tableSub} flush>
            <DataTable<BrokeredSecret>
              caption={m.caption}
              rows={page?.items}
              loading={q.isPending}
              skeletonRows={5}
              rowKey={(s) => s.id}
              empty={m.empty}
              columns={[
                {
                  key: 'id',
                  header: m.cols.secret,
                  cell: (s) => (
                    <>
                      <span className="mono strong">{s.id}</span> <span className="small muted">{s.env}</span>
                    </>
                  ),
                },
                { key: 'ph', header: m.cols.sees, className: 'mono small', cell: (s) => s.placeholder },
                { key: 'host', header: m.cols.host, className: 'mono', cell: (s) => s.host },
                { key: 'scope', header: m.cols.scope, cell: (s) => (s.scope.length === 0 ? m.allRequests : s.scope.join(' · ')) },
                { key: 'machines', header: m.cols.machines, className: 'mono', cell: (s) => formatCount(s.machines) },
                { key: 'value', header: m.cols.value, cell: () => <Pill tone="grey">{m.onMachine}</Pill> },
              ]}
            />
          </Card>
          <CommandBox label={m.commands} lines={m.add} className="code-section" />
        </>
      )}
    </div>
  );
}
