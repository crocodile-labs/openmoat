// Sessions (boards 86, 87, 96): every agent session in a period, its views with their
// counts, search, the filters and the quick chips; each row its agent, machine and person,
// risk, calls by tool kind, held and denied calls, and its times. The view, period,
// filters and chips live in the address, so a filtered list can be shared.
//
// The model shows only from machines that report usage (protocol v1.1, opt-in). Where the
// host does not count calls by tool kind the Activity bar shows "—".

import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { SearchBox } from '../../components/Filters';
import { Ident, LoadingRows, Seg, StateBlock, TabsFilter } from '../../components/Parts';
import { PlannedButton } from '../../components/Planned';
import { ErrorState } from '../../components/States';
import { ACTIVITY_GROUPS, SESSION_CHIPS, SESSION_VIEWS, activityOf, filterSessions, inView, riskOf } from '../../data/filters';
import type { SessionChip, SessionFilter, SessionView } from '../../data/filters';
import { useSessions } from '../../data/hooks';
import type { SessionRisk, SessionRow } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo, formatCount, formatHoursMinutes, formatWhen, percent } from '../../lib/format';
import { isModelName } from '../../lib/ids';
import { useUrlFilters } from '../../lib/urlState';
import { common } from '../../messages';
import { FilterMenu } from './FilterMenu';
import { m } from './messages';

const RANGES = ['24h', '7d', '30d'] as const;
type ListRange = (typeof RANGES)[number];
/** The wider period the empty state offers, if any. */
const WIDER: Readonly<Record<ListRange, ListRange | null>> = { '24h': '7d', '7d': '30d', '30d': null };
const RISKS: readonly SessionRisk[] = ['high', 'medium', 'low'];
/** How often the list's relative times ("1 min ago") are redrawn. */
const TICK_MS = 30_000;
/** The board's filter icons that the shell's icon set does not have: a model's chip. */
const MODEL_ICON = 'M6 6h12v12H6zM9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4';

/** The page's view, period, filters and chip in the address (`?view=deny&agent=Codex&risk=high`). */
const FILTERS = {
  range: { key: 'range', fallback: '24h' as ListRange, allowed: RANGES },
  view: { key: 'view', fallback: 'all' as SessionView, allowed: SESSION_VIEWS },
  chip: { key: 'show', fallback: 'all' as SessionChip, allowed: SESSION_CHIPS },
  search: { key: 'q', fallback: '' as string },
  machine: { key: 'machine', fallback: 'all' as string },
  agent: { key: 'agent', fallback: 'all' as string },
  model: { key: 'model', fallback: 'all' as string },
  person: { key: 'person', fallback: 'all' as string },
  risk: { key: 'risk', fallback: 'all' as SessionRisk | 'all', allowed: ['all', ...RISKS] },
} as const;

/** The filters "Clear filters" resets: everything but the period and the view. */
const CLEARED = { chip: 'all', search: '', machine: 'all', agent: 'all', model: 'all', person: 'all', risk: 'all' } as const;

/** Each value of `values` with how many rows have it, most first. */
function counts(values: readonly string[]): { readonly value: string; readonly n: number }[] {
  const out = new Map<string, number>();
  for (const v of values) out.set(v, (out.get(v) ?? 0) + 1);
  return [...out].map(([value, n]) => ({ value, n })).sort((a, b) => b.n - a.n || a.value.localeCompare(b.value));
}

/** The share of each tool kind in the session's calls, or "—" where the host does not count them. */
function Activity({ s }: { readonly s: SessionRow }) {
  const groups = activityOf(s);
  const total = s.calls;
  return (
    <span className="ss-act">
      <span>
        <b>{formatCount(total)}</b> {m.calls}
      </span>
      {groups === null ? (
        <span className="ss-nt">{common.none}</span>
      ) : (
        <span className="ss-kb" role="img" aria-label={m.activityLabel(ACTIVITY_GROUPS.map((g) => `${m.activity[g]} ${formatCount(groups[g])}`).join(', '))}>
          {ACTIVITY_GROUPS.map((g) => (
            <i key={g} className={`ss-k-${g}`} ref={(el) => el?.style.setProperty('width', `${percent(groups[g], total)}%`)} />
          ))}
        </span>
      )}
    </span>
  );
}

function Row({ s, now }: { readonly s: SessionRow; readonly now: number }) {
  const to = usePath();
  const risk = riskOf(s);
  const who = s.ci === true ? m.ci : s.person;
  const rest = [who, s.model !== null && isModelName(s.model) ? s.model : null].filter((x): x is string => x !== null);
  const held = s.verdicts.review;
  const denied = s.verdicts.deny;
  const length = (s.live ? now : s.lastCallAt) - s.startedAt;
  return (
    <tr>
      <td>
        <span className="ss-who">
          <span className="ss-name">
            <Link className="cell-link" to={to(`sessions/${encodeURIComponent(s.id)}`)}>
              {s.agent}
            </Link>
            {s.live && (
              <span className="ss-live">
                <i aria-hidden="true" />
                {m.live}
              </span>
            )}
          </span>
          <span className="ss-sub">
            <Ident value={s.machine} />
            {rest.map((x) => ` · ${x}`).join('')}
          </span>
        </span>
      </td>
      <td>
        <span className={`ss-rk ${risk}`}>{m.risk[risk]}</span>
      </td>
      <td>
        <Activity s={s} />
      </td>
      <td>{held + denied === 0 ? <span className="ss-nt">{m.noneStopped}</span> : m.stopped(formatCount(held), formatCount(denied))}</td>
      <td className="ss-when">{formatWhen(s.startedAt, now)}</td>
      <td className="ss-when">{s.live ? m.soFar(formatHoursMinutes(length)) : formatHoursMinutes(length)}</td>
      <td className="ss-when">{formatAgo(s.lastCallAt, now)}</td>
    </tr>
  );
}

export default function SessionsPage() {
  const p = useProduct();
  const { capabilities, mode, onAction } = useConsoleConfig();
  const now = useNow(TICK_MS);
  const [f, setF] = useUrlFilters(FILTERS);
  const q = useSessions(f.range);
  const all = q.data?.items;
  const list = all ?? [];
  const filter: SessionFilter = { view: f.view, chip: f.chip, search: f.search, machine: f.machine, agent: f.agent, model: f.model, person: f.person, risk: f.risk };
  const rows = all === undefined ? undefined : filterSessions(all, filter);
  const people = counts(list.flatMap((s) => (s.person === null ? [] : [s.person])));
  const models = counts(list.flatMap((s) => (s.model !== null && isModelName(s.model) ? [s.model] : [])));
  const option = ({ value, n }: { readonly value: string; readonly n: number }) => ({ value, label: value, n });
  const wider = WIDER[f.range];

  let body: ReactNode;
  if (q.isError) body = <ErrorState error={q.error} onRetry={() => void q.refetch()} />;
  else if (rows === undefined)
    body = (
      <div className="card flush">
        <LoadingRows rows={6} />
      </div>
    );
  else if (list.length === 0)
    body = (
      <section className="ss-tbl ss-empty" aria-label={m.caption}>
        <StateBlock
          icon="session"
          title={m.empty.title(f.range)}
          body={m.empty.body}
          action={
            wider !== null ? (
              <Button variant="secondary" onClick={() => setF({ range: wider })}>
                {m.empty.wider(wider)}
              </Button>
            ) : undefined
          }
        />
      </section>
    );
  else if (rows.length === 0)
    body = (
      <section className="ss-tbl ss-empty" aria-label={m.caption}>
        <StateBlock
          icon="search"
          title={m.noMatch.title}
          body={m.noMatch.body}
          action={
            <Button variant="secondary" onClick={() => setF(CLEARED)}>
              {m.noMatch.clear}
            </Button>
          }
        />
      </section>
    );
  else
    body = (
      <section className="ss-tbl">
        <table>
          <caption className="sr-only">{m.caption}</caption>
          <thead>
            <tr>
              <th scope="col">{m.cols.session}</th>
              <th scope="col">{m.cols.risk}</th>
              <th scope="col">
                <span className="ss-acth">
                  {m.cols.activity}
                  <span className="ss-kl" aria-hidden="true">
                    {ACTIVITY_GROUPS.map((g) => (
                      <span key={g}>
                        <i className={`ss-k-${g}`} />
                        {m.activity[g]}
                      </span>
                    ))}
                  </span>
                </span>
              </th>
              <th scope="col">{m.cols.stopped}</th>
              <th scope="col">{m.cols.started}</th>
              <th scope="col">{m.cols.duration}</th>
              <th scope="col">{m.cols.lastCall}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((s) => (
              <Row key={s.id} s={s} now={now} />
            ))}
          </tbody>
        </table>
      </section>
    );

  return (
    <div className="page ss-page">
      <div className="ss-head">
        <h1 className="h1">{m.title}</h1>
        <span className="ss-headsub">{m.sub(p)}</span>
        <span className="grow" />
        {list.length > 0 &&
          (capabilities.exportData ? (
            <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'sessions' })}>
              {m.exportCsv}
            </Button>
          ) : (
            mode === 'cloud' && <PlannedButton label={m.exportCsv} />
          ))}
      </div>
      <TabsFilter label={m.viewsLabel} value={f.view} onChange={(v) => setF({ view: v })} choices={SESSION_VIEWS.map((v) => ({ value: v, label: m.views[v], count: formatCount(list.filter((s) => inView(s, v)).length) }))} />
      <div className="ss-tools">
        <SearchBox label={m.searchLabel} placeholder={m.search} value={f.search} onChange={(v) => setF({ search: v })} />
        <Seg label={m.range} value={f.range} onChange={(v) => setF({ range: v })} choices={RANGES.map((r) => ({ value: r, label: m.ranges[r] }))} />
        <FilterMenu name={m.filters.machine} icon="M3 4h18v12H3zM2 20h20" value={f.machine} onChange={(v) => setF({ machine: v })} options={counts(list.map((s) => s.machine)).map(option)} />
        <FilterMenu name={m.filters.agent} icon="M4 17l6-6-6-6M12 19h8" value={f.agent} onChange={(v) => setF({ agent: v })} options={counts(list.map((s) => s.agent)).map(option)} />
        <FilterMenu
          name={m.filters.model}
          icon={MODEL_ICON}
          value={f.model}
          onChange={(v) => setF({ model: v })}
          options={[...models.map(option), { value: 'none', label: m.filters.noModel, n: list.filter((s) => s.model === null).length }].filter((o) => o.n > 0)}
        />
        <FilterMenu name={m.filters.person} icon="M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6.5 18.5a6 6 0 0 1 11 0" value={f.person} onChange={(v) => setF({ person: v })} options={people.map(option)} />
        <FilterMenu
          name={m.filters.risk}
          icon="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"
          value={f.risk}
          onChange={(v) => setF({ risk: v as SessionRisk | 'all' })}
          options={RISKS.map((r) => ({ value: r, label: m.risk[r], n: list.filter((s) => riskOf(s) === r).length })).filter((o) => o.n > 0)}
        />
      </div>
      <div role="group" aria-label={m.chipsLabel} className="ss-chips">
        {SESSION_CHIPS.map((c) => (
          <button key={c} type="button" aria-pressed={f.chip === c} onClick={() => setF({ chip: c })}>
            {m.chips[c]}
          </button>
        ))}
      </div>
      {body}
      {list.length > 0 && <p className="ss-foot">{m.foot}</p>}
    </div>
  );
}
