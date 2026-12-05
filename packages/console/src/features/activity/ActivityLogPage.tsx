// The activity log (F-5-29) and one entry (F-5-30, `activity/<id>`, in a drawer): every
// person's action in this console, append-only and hash-chained, just-in-time and
// break-glass entries among them. Agent decisions are not here. Cloud only
// (`activityLog`); needs `audit.read`.

import { useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { Button } from '../../components/Button';
import { FilterSelect, SearchBox, plainOptions } from '../../components/Filters';
import { Callout, Drawer, Kv, LoadingRows, Person, Select, StateBlock, useTrail } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { actorKey, distinct, filterActivity } from '../../data/filters';
import { useActivity, useActivityEntry } from '../../data/hooks';
import type { ActivityDay, ActivityEntry } from '../../data/types';
import { copyText } from '../../lib/clipboard';
import { useConsoleConfig, usePath } from '../../lib/config';
import { useUrlFilters } from '../../lib/urlState';
import { formatClock, formatCount } from '../../lib/format';
import { common } from '../../messages';
import { shell } from '../../shell/messages';
import { m } from './messages';

const DAYS: readonly ActivityDay[] = ['today', '7d', '30d', 'all'];

/** The page's filters in the address (`?person=Maya%20R.&action=member.role.changed&day=7d`); the day starts at today, as on the board. */
const FILTERS = {
  search: { key: 'q', fallback: '' as string },
  person: { key: 'person', fallback: 'all' as string },
  action: { key: 'action', fallback: 'all' as string },
  day: { key: 'day', fallback: 'today' as ActivityDay, allowed: DAYS },
} as const;

function Actor({ e }: { readonly e: ActivityEntry }) {
  if (e.actor.kind === 'person') return <Person name={e.actor.name} />;
  return <span className="meta">{m.actor[e.actor.kind]}</span>;
}

function EntryDrawer({ id, onClose }: { readonly id: string; readonly onClose: () => void }) {
  const q = useActivityEntry(id);
  const [copied, setCopied] = useState(false);
  const d = q.data;
  return (
    <Drawer
      label={m.entry.label}
      onClose={onClose}
      head={<span className="mono strong">{d?.entry.action ?? ''}</span>}
      foot={
        d && (
          <Button
            variant="secondary"
            onClick={() => {
              void copyText(JSON.stringify(d.entry, null, 2)).then(setCopied);
            }}
          >
            {copied ? common.copied : m.entry.copy}
          </Button>
        )
      }
    >
      {q.isError ? (
        <StateBlock icon="search" title={m.entry.notFound.title} body={m.entry.notFound.body} />
      ) : !d ? (
        <LoadingRows rows={5} />
      ) : (
        <>
          <Kv
            keyWidth={110}
            rows={[
              [m.entry.time, new Date(d.entry.at).toISOString().replace('T', ' ').replace(/\.\d+Z$/, ' UTC')],
              [m.entry.person, d.entry.actor.kind === 'person' ? `${d.entry.actor.name}${d.email === null ? '' : ` · ${d.email}`}` : m.actor[d.entry.actor.kind]],
              [m.entry.signIn, d.signIn === null ? common.none : `${d.signIn}${d.session === null ? '' : ` · session ${d.session}`}`],
              [m.entry.ip, d.entry.ip === null ? common.none : `${d.entry.ip}${d.place === null ? '' : ` · ${d.place}`}`],
              [m.entry.target, `${d.entry.target}${d.targetEmail === null ? '' : ` · ${d.targetEmail}`}`],
            ]}
          />
          <div>
            <span className="lbl">{m.entry.change}</span>
            <div className="diff-box mt6">
              <div className="deny-text">{`- ${d.entry.before ?? common.none}`}</div>
              <div className="allow-text">{`+ ${d.entry.after ?? common.none}`}</div>
            </div>
          </div>
          <Kv
            keyWidth={110}
            rows={[
              [m.entry.chain, m.entry.position(formatCount(d.entry.seq))],
              [m.entry.hash, <span key="h" className="mono small">{d.hash}</span>],
              [m.entry.prev, <span key="p" className="mono small">{d.prev}</span>],
              [m.entry.verified, d.verified ? <Pill key="v" tone="ok">{m.entry.intact}</Pill> : <Pill key="v" tone="bad">{m.entry.broken}</Pill>],
            ]}
          />
          {!d.verified && (
            <Callout tone="deny" role="alert">
              {m.entry.brokenNote(formatCount(d.entry.seq))}
            </Callout>
          )}
        </>
      )}
    </Drawer>
  );
}

export default function ActivityLogPage() {
  const { onAction, clock } = useConsoleConfig();
  const { entryId } = useParams();
  const navigate = useNavigate();
  const to = usePath();
  const [f, setF] = useUrlFilters(FILTERS);
  const filter = { search: f.search, person: f.person, action: f.action, day: f.day };
  const q = useActivity(filter);
  const data = q.data;
  // The page applies the filters again, for an implementation that does not know them.
  const page = data ? { ...data, items: filterActivity(data.items, filter, clock()) } : undefined;
  const people = data?.facets?.people ?? distinct((data?.items ?? []).map(actorKey));
  const actions = data?.facets?.actions ?? distinct((data?.items ?? []).map((e) => e.action));
  useTrail(entryId === undefined ? null : [{ text: shell.nav.activity, to: to('activity') }, { text: m.entry.crumb(page?.items.find((e) => e.id === entryId)?.seq ?? null) }]);
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(page?.retentionDays ?? 365)}</p>
        </div>
        <div className="row">
          <Button variant="secondary" onClick={() => onAction({ type: 'export-audit', what: 'activity', format: 'jsonl', days: 365 })}>
            {m.exportJsonl}
          </Button>
          <Button variant="secondary" onClick={() => onAction({ type: 'export-audit', what: 'activity', format: 'csv', days: 365 })}>
            {m.exportCsv}
          </Button>
        </div>
      </div>
      <div className="bar-tools">
        <SearchBox label={m.search} placeholder={m.search} value={f.search} onChange={(v) => setF({ search: v })} />
        <FilterSelect label={m.filters.person} allLabel={m.filters.personAll} value={f.person} onChange={(v) => setF({ person: v })} options={people.map((p) => ({ value: p, label: p in m.actor ? m.actor[p as keyof typeof m.actor] : p }))} />
        <FilterSelect label={m.filters.action} allLabel={m.filters.actionAll} value={f.action} onChange={(v) => setF({ action: v })} options={plainOptions(actions)} />
        <label className="sr-only" htmlFor="om-activity-day">
          {m.filters.day}
        </label>
        <Select id="om-activity-day" value={f.day} onChange={(e) => setF({ day: e.target.value })}>
          {DAYS.map((d) => (
            <option key={d} value={d}>
              {m.filters.days[d]}
            </option>
          ))}
        </Select>
        <span className="grow" />
        {page && <Pill tone={page.chain.intact ? 'ok' : 'bad'}>{page.chain.intact ? m.chainIntact(formatCount(page.chain.entries)) : m.chainBroken}</Pill>}
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      ) : page.items.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="search" title={m.noMatch.title} body={m.noMatch.body} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.title}</caption>
            <thead>
              <tr>
                {(['time', 'person', 'action', 'target', 'ip', 'change'] as const).map((c) => (
                  <th key={c} scope="col">
                    {m.cols[c]}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {page.items.map((e) => (
                <tr key={e.id} aria-selected={e.id === entryId || undefined}>
                  <td className="meta num">{formatClock(e.at)}</td>
                  <td>
                    <Actor e={e} />
                  </td>
                  <td>
                    <Link className="mono small" to={to(`activity/${encodeURIComponent(e.id)}`)}>
                      {e.action}
                    </Link>
                  </td>
                  <td>{e.target}</td>
                  <td className="meta num">{e.ip ?? common.none}</td>
                  <td className="meta">{`${e.before ?? common.none} → ${e.after ?? common.none}`}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p className="meta m0">
        {m.foot}
      </p>
      {entryId !== undefined && <EntryDrawer id={entryId} onClose={() => navigate(to('activity'))} />}
    </div>
  );
}
