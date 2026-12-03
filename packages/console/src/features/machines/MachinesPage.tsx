// Machines (Console-Machines).

import { useState } from 'react';
import { Link } from 'react-router';
import { CommandBox } from '../../components/CommandBox';
import { DataTable } from '../../components/DataTable';
import { SearchBox } from '../../components/Filters';
import { KpiTile } from '../../components/KpiTile';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill, ToBuild } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useMachines, useShellInfo } from '../../data/hooks';
import type { Machine, MachineStatus, Protection } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo, formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

export const PROTECTION_TONE: Record<Protection, Tone> = { 'hook-and-os-sandbox': 'ok', 'openmoat-run': 'ok', 'hook-only': 'warn', none: 'bad' };
export const STATUS_TONE: Record<MachineStatus, Tone> = { reporting: 'ok', silent: 'info', 'lock-drift': 'bad', revoked: 'grey' };
const PROTECTIONS: readonly (Protection | 'all')[] = ['all', 'hook-and-os-sandbox', 'openmoat-run', 'hook-only', 'none'];

export function TeamCell({ machine }: { readonly machine: Machine }) {
  const t = machine.team;
  if (!t) return <Pill tone="grey">{m.notJoined}</Pill>;
  return t.behind > 0 ? <Pill tone="warn">{m.behind(t.name, t.serial, t.behind)}</Pill> : <Pill tone="ok">{m.team(t.name, t.serial)}</Pill>;
}

export default function MachinesPage() {
  const { mode } = useConsoleConfig();
  const [search, setSearch] = useState('');
  const [protection, setProtection] = useState<Protection | 'all'>('all');
  const q = useMachines(search, protection);
  const info = useShellInfo();
  const now = useNow(5000);
  const to = usePath();
  const page = q.data;
  const enrol = info.data?.enrolCommand ?? null;
  const c = page?.counts;
  const t = m.tiles;
  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={mode === 'local' ? m.subLocal : m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={enrol !== null ? <CommandBox size="compact" copy="primary" label={m.enrol} lines={[{ command: enrol }]} extra={<ToBuild />} /> : undefined}
      />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          {mode === 'cloud' && (
            <div className="grid4">
              <KpiTile label={t.reporting} value={c ? formatCount(c.reporting) : common.none} foot={t.reportingFoot} />
              <KpiTile label={t.silent} value={c ? formatCount(c.silent) : common.none} foot={t.silentFoot} tone="info" />
              <KpiTile label={t.offPolicy} value={c ? formatCount(c.offPolicy) : common.none} foot={<span className="mono-foot">{t.offPolicyFoot}</span>} tone="warn" />
              <KpiTile label={t.revoked} value={c ? formatCount(c.revoked) : common.none} foot={t.revokedFoot} />
            </div>
          )}
          <section className="card card-flush">
            <div className="row toolbar">
              <SearchBox label={m.search} placeholder={m.search} value={search} onChange={setSearch} />
              <Menu
                label={m.protectionFilter}
                buttonClassName="select"
                button={
                  <>
                    {protection === 'all' ? m.protectionAll : common.protection[protection]} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={PROTECTIONS.map((p) => ({ key: p, label: p === 'all' ? m.protectionAll : common.protection[p], checked: p === protection, onSelect: () => setProtection(p) }))}
              />
              {c && <span className="sm push">{m.count(formatCount(c.total))}</span>}
            </div>
            <DataTable<Machine>
              caption={m.caption}
              density="tall"
              rows={page?.items}
              loading={q.isPending}
              skeletonRows={8}
              rowKey={(r) => r.id}
              empty={m.empty}
              columns={[
                {
                  key: 'machine',
                  header: m.cols.machine,
                  cell: (r) => (
                    <Link className="col cell-stack cell-link" to={to(`machines/${encodeURIComponent(r.id)}`)}>
                      <span className="mono strong">{r.name}</span>
                      <span className="small muted">
                        {r.person} · {r.os}
                      </span>
                    </Link>
                  ),
                },
                { key: 'agents', header: m.cols.agents, cell: (r) => r.agents.map((a) => (a.unattended ? m.unattended(a.name) : a.name)).join(', ') },
                { key: 'prot', header: m.cols.protection, cell: (r) => <Pill tone={PROTECTION_TONE[r.protection]}>{common.protection[r.protection]}</Pill> },
                { key: 'team', header: m.cols.team, cell: (r) => <TeamCell machine={r} /> },
                { key: 'ver', header: m.cols.version, className: 'mono', cell: (r) => r.version },
                { key: 'seen', header: m.cols.seen, className: 'muted', cell: (r) => formatAgo(r.lastReportAt, now) },
                { key: 'status', header: m.cols.status, cell: (r) => <Pill tone={STATUS_TONE[r.status]}>{m.status[r.status]}</Pill> },
              ]}
            />
          </section>
        </>
      )}
    </div>
  );
}
