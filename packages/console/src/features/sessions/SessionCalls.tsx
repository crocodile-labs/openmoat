// A session's calls (board 89) and its held, denied and watched calls (boards 90, 91): a
// watched call ran, and a rule in Watching (a shadow rule) recorded that it would have
// held or denied it. Where the
// host pages a session's calls (`ConsoleData.sessionCalls`) the filters go to it and "Show
// more" asks for the next page; otherwise the calls the session's detail listed are
// filtered here. A call shows its text only from a full-text machine, otherwise its keyed
// hash; search looks at the calls shown.

import { useState } from 'react';
import { Button } from '../../components/Button';
import { FilterMenu } from '../../components/FilterMenu';
import { SearchBox } from '../../components/Filters';
import { Drawer, LoadingRows } from '../../components/Parts';
import { ErrorState } from '../../components/States';
import { matchesCall, watchedBy } from '../../data/filters';
import { useSessionCalls } from '../../data/hooks';
import type { Decision, SessionCallFilter, SessionDetail, ShadowMatch, ToolKind, Verdict } from '../../data/types';
import { callLabel } from '../../lib/calls';
import { formatClock, formatCount, formatDayTime } from '../../lib/format';
import { isRuleId } from '../../lib/ids';
import { ruleWhy } from '../../lib/rules';
import { useUrlFilters } from '../../lib/urlState';
import { common } from '../../messages';
import { m } from './messages';

const d = m.detail;
const c = d.calls;
const VERDICTS: readonly Verdict[] = ['allow', 'defer', 'review', 'deny'];
const KINDS = Object.keys(d.kinds) as ToolKind[];
/** The verdicts the Approvals & policy tab lists: a person was asked, or a rule said no. */
const STOPPED: readonly Verdict[] = ['review', 'deny'];
type Stopped = 'review' | 'deny';
const WATCHING: SessionCallFilter = { watching: true };

/** The calls `filter` picks: the host's pages, or the detail's own calls filtered here. While `on` is false, none. */
function useCallList(s: SessionDetail, filter: SessionCallFilter, on = true) {
  const paged = useSessionCalls(s.session.id, filter, on);
  if (!on || paged === null) {
    const items = on ? s.events.filter((e) => matchesCall(e, filter)) : [];
    return { items, loading: false, error: null, retry: null, more: null, fetchingMore: false } as const;
  }
  return {
    items: paged.data?.pages.flatMap((p) => p.items) ?? [],
    loading: paged.isPending,
    error: paged.isError ? paged.error : null,
    retry: () => void paged.refetch(),
    more: paged.hasNextPage ? () => void paged.fetchNextPage() : null,
    fetchingMore: paged.isFetchingNextPage,
  } as const;
}

/** The first rule that decided the call, as a rule id, or "—". */
function ruleOf(e: Decision): string {
  const rule = e.rules[0];
  return rule === undefined ? common.none : isRuleId(rule) ? rule : common.ruleHidden;
}

/** Why a held or denied call was stopped: the host's words, else the rule's from the facts. */
function whyOf(e: Decision): string | null {
  if (e.verdict !== 'review' && e.verdict !== 'deny') return null;
  const rule = e.rules[0];
  return e.why ?? (rule === undefined ? null : ruleWhy(rule));
}

/** The shadow match a call that ran was watched by; `null` for a held or denied call, or one no shadow rule would have stopped. */
function watchOf(e: Decision): ShadowMatch | null {
  return STOPPED.includes(e.verdict) ? null : watchedBy(e);
}

/** A shadow match's rule id, or the hidden-rule words when it is not one. */
function shadowRule(w: ShadowMatch): string {
  return isRuleId(w.rule) ? w.rule : common.ruleHidden;
}

function VerdictMark({ verdict }: { readonly verdict: Verdict }) {
  return (
    <span className={`ss-pv ${verdict}`}>
      <i aria-hidden="true" />
      {c.verdicts[verdict]}
    </span>
  );
}

function matchesSearch(e: Decision, text: string): boolean {
  const q = text.trim().toLowerCase();
  if (q === '') return true;
  const hay = [callLabel(e.call, e.toolKind), e.tool ?? '', ...e.rules];
  return hay.some((h) => h.toLowerCase().includes(q));
}

const CALL_FILTERS = {
  q: { key: 'cq', fallback: '' as string },
  verdict: { key: 'verdict', fallback: 'all' as Verdict | 'all', allowed: ['all', ...VERDICTS] },
  kind: { key: 'kind', fallback: 'all' as ToolKind | 'all', allowed: ['all', ...KINDS] },
  rule: { key: 'rule', fallback: 'all' as string },
} as const;

export function SessionCalls({ s }: { readonly s: SessionDetail }) {
  const [f, setF] = useUrlFilters(CALL_FILTERS);
  const filter: SessionCallFilter = {
    ...(f.verdict === 'all' ? {} : { verdicts: [f.verdict] }),
    ...(f.kind === 'all' ? {} : { kind: f.kind }),
    ...(f.rule === 'all' ? {} : { rule: f.rule }),
  };
  const list = useCallList(s, filter);
  const shown = list.items.filter((e) => matchesSearch(e, f.q));
  const unfiltered = Object.keys(filter).length === 0 && f.q.trim() === '' && list.more === null;
  const rules = [...new Set([...(s.session.rules ?? []), ...list.items.flatMap((e) => e.rules)])].filter(isRuleId).sort();
  return (
    <>
      <div className="ss-ctl">
        <SearchBox label={c.searchLabel} placeholder={c.search} value={f.q} onChange={(v) => setF({ q: v })} />
        <FilterMenu name={c.verdict} value={f.verdict} onChange={(v) => setF({ verdict: v as Verdict | 'all' })} options={VERDICTS.map((v) => ({ value: v, label: c.verdicts[v] }))} />
        <FilterMenu name={c.kind} value={f.kind} onChange={(v) => setF({ kind: v as ToolKind | 'all' })} options={KINDS.map((k) => ({ value: k, label: d.kinds[k] }))} />
        <FilterMenu name={c.rule} value={f.rule} onChange={(v) => setF({ rule: v })} options={rules.map((r) => ({ value: r, label: r }))} />
      </div>
      {list.error !== null ? (
        <ErrorState error={list.error} onRetry={list.retry ?? undefined} />
      ) : (
        <section className="ss-cd">
          {list.loading ? (
            <LoadingRows rows={6} />
          ) : (
            <table className="ss-ct">
              <caption className="sr-only">{c.caption}</caption>
              <thead>
                <tr>
                  <th scope="col">{c.col.time}</th>
                  <th scope="col">{c.col.verdict}</th>
                  <th scope="col">{c.col.rule}</th>
                  <th scope="col">{c.col.call}</th>
                  <th scope="col">{c.col.why}</th>
                </tr>
              </thead>
              <tbody>
                {shown.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="ss-nt">
                      {c.none}
                    </td>
                  </tr>
                ) : (
                  shown.map((e) => (
                    <tr key={e.id}>
                      <td className="ss-when">{formatClock(e.at)}</td>
                      <td>
                        <VerdictMark verdict={e.verdict} />
                      </td>
                      <td>
                        <span className="mono ss-sm">{ruleOf(e)}</span>
                        <br />
                        <span className="ss-meta">{d.kinds[e.toolKind]}</span>
                      </td>
                      <td>
                        <code className="ss-code">{callLabel(e.call, e.toolKind)}</code>
                      </td>
                      <td className="ss-why">{whyOf(e) ?? ''}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          )}
          <div className="ss-tfoot">
            <span>{c.foot(formatCount(shown.length), unfiltered ? formatCount(s.session.calls) : null)}</span>
            {list.more !== null && (
              <Button variant="secondary" pending={list.fetchingMore} onClick={list.more}>
                {c.more}
              </Button>
            )}
          </div>
        </section>
      )}
    </>
  );
}

/** The evidence of one held or denied call (board 91), from what the machine sent. */
function Evidence({ e, s, onClose }: { readonly e: Decision; readonly s: SessionDetail; readonly onClose: () => void }) {
  const v = d.evidence;
  const call = callLabel(e.call, e.toolKind);
  const verdict = e.verdict === 'deny' ? 'deny' : 'review';
  const watched = watchOf(e);
  const r = s.session;
  const rows = (title: string, items: readonly (readonly [string, string])[]) => (
    <section className="ss-ev">
      <h3>{title}</h3>
      <dl>
        {items.map(([k, val]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{val}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
  return (
    <Drawer
      label={v.title}
      onClose={onClose}
      head={
        <span className="ss-evh">
          <b>{v.title}</b>
          <code className="ss-code">{call}</code>
          <span className="ss-meta">{v.at(c.verdicts[e.verdict].toLowerCase(), formatClock(e.at))}</span>
        </span>
      }
      foot={
        <Button variant="secondary" onClick={onClose}>
          {v.close}
        </Button>
      }
    >
      {rows(v.decision, [
        [v.result, c.verdicts[e.verdict]],
        [v.rule, watched === null ? `${ruleOf(e)} · ${d.approvals.ruleVerdict[verdict]}` : `${shadowRule(watched)} · ${d.approvals.ruleVerdict.watching}`],
      ])}
      {rows(v.call, [
        [v.command, call],
        [v.agent, e.tool === undefined ? e.agent : `${e.agent} · ${e.tool}`],
        [v.machine, r.person === null ? e.machine : `${e.machine} · ${r.person}`],
        [v.time, formatDayTime(e.at)],
      ])}
      {rows(v.record, [[v.event, e.id]])}
      <p className="ss-meta">{v.eventFoot}</p>
    </Drawer>
  );
}

type Show = Stopped | 'watching' | 'all';

/** The rows a filter lists: held and denied calls, watched ones, or both ("All"), newest first. */
function useApprovalList(s: SessionDetail, show: Show) {
  const watching = typeof s.watching === 'number';
  const main = useCallList(s, show === 'watching' ? WATCHING : { verdicts: show === 'all' ? STOPPED : [show] });
  const watched = useCallList(s, WATCHING, show === 'all' && watching);
  const seen = new Set(main.items.map((e) => e.id));
  const items = [...main.items, ...watched.items.filter((e) => !seen.has(e.id))].sort((a, b) => b.at - a.at);
  const lists = [main, watched];
  const more = lists.flatMap((l) => (l.more === null ? [] : [l.more]));
  const retry = lists.flatMap((l) => (l.error !== null && l.retry !== null ? [l.retry] : []));
  return {
    items,
    loading: main.loading || watched.loading,
    error: main.error ?? watched.error,
    retry: () => retry.forEach((r) => r()),
    more: more.length === 0 ? null : () => more.forEach((m) => m()),
    fetchingMore: main.fetchingMore || watched.fetchingMore,
  } as const;
}

export function SessionApprovals({ s }: { readonly s: SessionDetail }) {
  const a = d.approvals;
  const [show, setShow] = useState<Show>('all');
  const [open, setOpen] = useState<Decision | null>(null);
  const list = useApprovalList(s, show);
  const v = s.session.verdicts;
  const watching = s.watching;
  const count: Readonly<Record<Show, number>> = { all: v.review + v.deny + (watching ?? 0), deny: v.deny, review: v.review, watching: watching ?? 0 };
  const filters: readonly Show[] = watching === undefined ? ['all', 'deny', 'review'] : ['all', 'deny', 'review', 'watching'];
  return (
    <>
      <dl className={`ss-kp ${watching === undefined ? 'ss-kp-4' : 'ss-kp-5'}`}>
        <div>
          <dt>{a.total}</dt>
          <dd>{formatCount(s.session.calls)}</dd>
        </div>
        <div>
          <dt>{a.allowed}</dt>
          <dd className="allow">{formatCount(v.allow + v.defer)}</dd>
        </div>
        <div>
          <dt>{a.denied}</dt>
          <dd className="deny">{formatCount(v.deny)}</dd>
          <dd className="ss-kpem">{a.neverRan}</dd>
        </div>
        <div>
          <dt>{a.held}</dt>
          <dd>{formatCount(v.review)}</dd>
        </div>
        {watching !== undefined && (
          <div>
            <dt>{a.watching}</dt>
            <dd>{formatCount(watching)}</dd>
            <dd className="ss-kpem">{a.wouldStop}</dd>
          </div>
        )}
      </dl>
      <div className="ss-seg">
        <div role="group" aria-label={a.filterLabel}>
          {filters.map((k) => (
            <button key={k} type="button" aria-pressed={show === k} onClick={() => setShow(k)}>
              {a.filter[k]}
              <em>{formatCount(count[k])}</em>
            </button>
          ))}
        </div>
        <span className="ss-meta">{a.plainAllows}</span>
      </div>
      {list.error !== null ? (
        <ErrorState error={list.error} onRetry={list.retry} />
      ) : list.loading ? (
        <LoadingRows rows={4} />
      ) : list.items.length === 0 ? (
        <p className="ss-nt">{a.none}</p>
      ) : (
        <ol className="ss-tlx" aria-label={a.list}>
          {list.items.map((e) => {
            const verdict: Stopped = e.verdict === 'deny' ? 'deny' : 'review';
            const watched = watchOf(e);
            const why = watched === null ? whyOf(e) : a.watchedWhy;
            const status = watched !== null ? a.recordedOnly : verdict === 'deny' ? a.blocked : null;
            return (
              <li key={e.id} className={watched === null ? verdict : 'watch'}>
                <span className="ss-tlx-dot" aria-hidden="true" />
                <div className="ss-tlx-c">
                  <div className="ss-tlx-h">
                    <span className="ss-tag">{watched === null ? a.tag[verdict] : a.wouldTag[watched.would === 'deny' ? 'deny' : 'review']}</span>
                    <code>{callLabel(e.call, e.toolKind)}</code>
                    <time dateTime={new Date(e.at).toISOString()}>{formatClock(e.at)}</time>
                  </div>
                  <dl className="ss-tlx-f">
                    <div>
                      <dt>{a.rule}</dt>
                      <dd>{watched === null ? `${ruleOf(e)} · ${a.ruleVerdict[verdict]}` : `${shadowRule(watched)} · ${a.ruleVerdict.watching}`}</dd>
                    </div>
                    <div>
                      <dt>{a.target}</dt>
                      <dd>{d.target[e.toolKind]}</dd>
                    </div>
                    {status !== null && (
                      <div>
                        <dt>{a.status}</dt>
                        <dd>{status}</dd>
                      </div>
                    )}
                  </dl>
                  <div className="ss-tlx-r">
                    {why !== null && (
                      <dl>
                        <div>
                          <dt>{a.reason}</dt>
                          <dd>{why}</dd>
                        </div>
                      </dl>
                    )}
                    <Button variant="secondary" onClick={() => setOpen(e)}>
                      {a.inspect}
                    </Button>
                  </div>
                </div>
              </li>
            );
          })}
        </ol>
      )}
      {list.more !== null && (
        <Button variant="secondary" pending={list.fetchingMore} onClick={list.more}>
          {c.more}
        </Button>
      )}
      {open !== null && <Evidence e={open} s={s} onClose={() => setOpen(null)} />}
    </>
  );
}
