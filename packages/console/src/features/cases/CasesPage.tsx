// Cases (F-5-25): findings someone owns until they are closed. Cloud only (`cases`);
// the page needs `cases.view`, opening and assigning `cases.manage`.

import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { FilterSelect, SearchBox, plainOptions } from '../../components/Filters';
import { Ident, KpiStrip, LoadingRows, Person, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { distinct, filterCases } from '../../data/filters';
import { useCases } from '../../data/hooks';
import type { CaseSeverity, CaseStatus } from '../../data/types';
import { useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { useUrlFilters } from '../../lib/urlState';
import { formatDuration } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

export const SEVERITY_TONE: Record<CaseSeverity, Tone> = { high: 'bad', medium: 'warn', low: 'grey' };
export const STATUS_TONE: Record<CaseStatus, Tone> = { open: 'warn', investigating: 'info', resolved: 'ok' };

const STATUSES = ['open', 'investigating', 'resolved', 'all'] as const;
const SEVERITIES: readonly CaseSeverity[] = ['high', 'medium', 'low'];

/** The page's filters in the address (`?status=all&owner=Ravi%20S.&severity=high`). */
const FILTERS = {
  status: { key: 'status', fallback: 'open' as CaseStatus | 'all', allowed: STATUSES },
  search: { key: 'q', fallback: '' as string },
  owner: { key: 'owner', fallback: 'all' as string },
  severity: { key: 'severity', fallback: 'all' as CaseSeverity | 'all', allowed: ['all', ...SEVERITIES] },
  rule: { key: 'rule', fallback: 'all' as string },
} as const;

export default function CasesPage() {
  const { onAction } = useConsoleConfig();
  const can = useCan();
  const to = usePath();
  const now = useNow(60_000);
  const [f, setF] = useUrlFilters(FILTERS);
  const status = f.status;
  const n = f.search.trim().toLowerCase();
  const filter = { status, owner: f.owner, severity: f.severity, rule: f.rule };
  const q = useCases(filter);
  const page = q.data;
  // The page applies the filters again, for an implementation that does not know them.
  const rows = page ? filterCases(page.items, filter).filter((c) => n === '' || [c.id, c.title, c.owner, c.rule].some((x) => x.toLowerCase().includes(n))) : undefined;
  const owners = page?.facets?.owners ?? distinct((page?.items ?? []).map((c) => c.owner));
  const rules = page?.facets?.rules ?? distinct((page?.items ?? []).map((c) => c.rule));
  const filtered = n !== '' || f.owner !== 'all' || f.severity !== 'all' || f.rule !== 'all';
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
          onChange={(v) => setF({ status: v })}
          choices={STATUSES.map((s) => ({ value: s, label: m.status[s], ...(page ? { count: page.counts[s] } : {}) }))}
        />
        <SearchBox label={m.search} placeholder={m.search} value={f.search} onChange={(v) => setF({ search: v })} />
        <FilterSelect label={m.filters.owner} allLabel={m.filters.ownerAll} value={f.owner} onChange={(v) => setF({ owner: v })} options={plainOptions(owners)} />
        <FilterSelect label={m.filters.severity} allLabel={m.filters.severityAll} value={f.severity} onChange={(v) => setF({ severity: v })} options={SEVERITIES.map((s) => ({ value: s, label: m.severity[s] }))} />
        <FilterSelect label={m.filters.rule} allLabel={m.filters.ruleAll} value={f.rule} onChange={(v) => setF({ rule: v })} options={plainOptions(rules)} />
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : page?.counts.all === 0 || (rows.length === 0 && status === 'open' && !filtered) ? (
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
                    <td>
                      <Ident value={c.machines.length > 1 ? m.more(c.machines[0] ?? '', c.machines.length - 1) : (c.machines[0] ?? common.none)} />
                    </td>
                    <td className="mono small">
                      <Ident value={c.rule} />
                    </td>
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
