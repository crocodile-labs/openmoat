// Sessions (Console-Sessions).

import { useState } from 'react';
import { Link } from 'react-router';
import { DataTable } from '../../components/DataTable';
import { Chips } from '../../components/Filters';
import { KpiTile } from '../../components/KpiTile';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useSessions } from '../../data/hooks';
import type { SessionRow, SessionView, Taint } from '../../data/types';
import { useNow, usePath } from '../../lib/config';
import { formatCount, formatDuration, formatWhen, shortId } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

export const TAINT_TONE: Record<Taint, Tone> = { clean: 'ok', untrusted: 'warn', private: 'warn', 'private-untrusted': 'bad' };

export default function SessionsPage() {
  const [view, setView] = useState<SessionView>('active');
  const [agent, setAgent] = useState('all');
  const q = useSessions(view);
  const now = useNow(30_000);
  const to = usePath();
  const page = q.data;
  const c = page?.counts;
  const agents = [...new Set((page?.items ?? []).map((s) => s.agent))];
  const rows = page?.items.filter((s) => agent === 'all' || s.agent === agent);
  const t = m.tiles;
  return (
    <div className="page">
      <PageHeader title={m.title} sub={m.sub} help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }} />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <div className="grid4">
            <KpiTile label={t.active} value={c ? formatCount(c.active) : common.none} foot={t.activeFoot} />
            <KpiTile label={t.untrusted} value={c ? formatCount(c.untrusted) : common.none} foot={t.untrustedFoot} tone="warn" />
            <KpiTile label={t.private} value={c ? formatCount(c.private) : common.none} foot={t.privateFoot} tone="warn" />
            <KpiTile label={t.week} value={c ? formatCount(c.week) : common.none} foot={t.weekFoot(c ? formatCount(c.machines) : common.none)} />
          </div>
          <section className="card card-flush">
            <div className="row toolbar">
              <Chips label={m.viewLabel} strong value={view} onChange={setView} choices={(['active', 'stopped', 'tainted', 'all'] as const).map((v) => ({ value: v, label: m.views[v] }))} />
              <span className="push">
                <Menu
                  label={m.agentFilter}
                  align="end"
                  buttonClassName="select"
                  button={
                    <>
                      {agent === 'all' ? m.allAgents : agent} <span aria-hidden="true">⌄</span>
                    </>
                  }
                  items={['all', ...agents].map((x) => ({ key: x, label: x === 'all' ? m.allAgents : x, checked: x === agent, onSelect: () => setAgent(x) }))}
                />
              </span>
            </div>
            <DataTable<SessionRow>
              caption={m.caption}
              density="tall"
              rows={rows}
              loading={q.isPending}
              skeletonRows={7}
              rowKey={(s) => s.id}
              empty={m.empty}
              columns={[
                {
                  key: 'session',
                  header: m.cols.session,
                  cell: (s) => (
                    <Link className="col cell-stack cell-link" to={to(`sessions/${encodeURIComponent(s.id)}`)}>
                      <span className="strong">
                        {s.agent} {s.live && <span className="allow-text small">{common.live}</span>}
                      </span>
                      <span className="mono small faint">{shortId(s.id)}</span>
                    </Link>
                  ),
                },
                {
                  key: 'machine',
                  header: m.cols.machine,
                  cell: (s) => (
                    <>
                      <span className="mono">{s.machine}</span> <span className="faint">· {s.person}</span>
                    </>
                  ),
                },
                { key: 'started', header: m.cols.started, className: 'faint', cell: (s) => m.started(formatWhen(s.startedAt, now), formatDuration(s.lastCallAt - s.startedAt)) },
                { key: 'calls', header: m.cols.calls, className: 'mono', cell: (s) => formatCount(s.calls) },
                {
                  key: 'stopped',
                  header: m.cols.stopped,
                  cell: (s) => (
                    <>
                      {s.denied > 0 && <Pill tone="bad">{m.denied(s.denied)}</Pill>} {s.held > 0 && <Pill tone="warn">{m.held(s.held)}</Pill>}
                    </>
                  ),
                },
                { key: 'taint', header: m.cols.taint, cell: (s) => <Pill tone={TAINT_TONE[s.taint]}>{common.taint[s.taint]}</Pill> },
              ]}
            />
          </section>
        </>
      )}
    </div>
  );
}
