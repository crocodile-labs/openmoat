// Cases (F-5-25): findings someone owns until they are closed. Cloud only (`cases`);
// the page needs `cases.view`, opening and assigning `cases.manage`.

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { SearchBox } from '../../components/Filters';
import { KpiStrip, LoadingRows, Person, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useCases } from '../../data/hooks';
import type { CaseSeverity, CaseStatus } from '../../data/types';
import { useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatDuration } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

export const SEVERITY_TONE: Record<CaseSeverity, Tone> = { high: 'bad', medium: 'warn', low: 'grey' };
export const STATUS_TONE: Record<CaseStatus, Tone> = { open: 'warn', investigating: 'info', resolved: 'ok' };

export default function CasesPage() {
  const { onAction } = useConsoleConfig();
  const can = useCan();
  const to = usePath();
  const now = useNow(60_000);
  const [status, setStatus] = useState<CaseStatus | 'all'>('open');
  const [search, setSearch] = useState('');
  const q = useCases(status);
  const page = q.data;
  const n = search.trim().toLowerCase();
  const rows = page?.items.filter((c) => n === '' || [c.id, c.title, c.owner, c.rule].some((x) => x.toLowerCase().includes(n)));
  const k = m.kpi;
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
        <div className="row">
          <Link className="btn2" to={to('findings')}>
            {m.fromFinding}
          </Link>
          {can('cases.manage') && <Button onClick={() => onAction({ type: 'new-case' })}>{m.newCase}</Button>}
        </div>
      </div>
      {page && page.counts.all > 0 && (
        <KpiStrip
          label={m.title}
          cells={[
            { value: page.counts.open, label: k.open, sub: k.openFoot(page.highOpen) },
            { value: page.counts.investigating, label: k.investigating, ...(page.waitingOn ? { sub: k.waitingOn(page.waitingOn.cases, page.waitingOn.person) } : {}) },
            { value: page.medianResolveMs === null ? common.none : formatDuration(page.medianResolveMs), label: k.median, sub: k.medianFoot },
            { value: page.oldestOpen === null ? common.none : formatDuration(now - page.oldestOpen.since), label: k.oldest, ...(page.oldestOpen ? { sub: page.oldestOpen.id } : {}) },
          ]}
        />
      )}
      <div className="bar-tools">
        <Seg
          label={m.statusLabel}
          value={status}
          onChange={setStatus}
          choices={(['open', 'investigating', 'resolved', 'all'] as const).map((s) => ({ value: s, label: m.status[s], ...(page ? { count: page.counts[s] } : {}) }))}
        />
        <SearchBox label={m.search} placeholder={m.search} value={search} onChange={setSearch} />
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : page?.counts.all === 0 || (rows.length === 0 && status === 'open' && n === '') ? (
        <div className="card flush">
          <StateBlock icon="case" title={m.empty.title} body={m.empty.body} action={<Link to={to('findings')}>{m.empty.findings}</Link>} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                {(['id', 'title', 'severity', 'status', 'owner', 'age', 'machines', 'rule'] as const).map((c) => (
                  <th key={c} scope="col">
                    {m.cols[c]}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 ? (
                <tr>
                  <td colSpan={8} className="empty-row">
                    {m.noMatch}
                  </td>
                </tr>
              ) : (
                rows.map((c) => (
                  <tr key={c.id}>
                    <td>
                      <Link className="cell-link strong" to={to(`cases/${encodeURIComponent(c.id)}`)}>
                        {c.id}
                      </Link>
                    </td>
                    <td>{c.title}</td>
                    <td>
                      <Pill tone={SEVERITY_TONE[c.severity]}>{m.severity[c.severity]}</Pill>
                    </td>
                    <td>
                      <Pill tone={STATUS_TONE[c.status]}>{m.statusWord[c.status]}</Pill>
                    </td>
                    <td>
                      <Person name={c.owner} />
                    </td>
                    <td className="meta">{formatDuration(now - c.openedAt)}</td>
                    <td>{c.machines.length > 1 ? m.more(c.machines[0] ?? '', c.machines.length - 1) : (c.machines[0] ?? common.none)}</td>
                    <td className="mono small">{c.rule}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
