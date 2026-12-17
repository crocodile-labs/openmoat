// A session (boards 88 to 95): who ran which agent where, its risk and time, then its tabs:
// Overview, Calls, Approvals & policy, MCP calls, Files written and Tokens. The tab is in
// the address (`?tab=calls`). What the machine did not send shows as "—" or as the board's
// own "not reported" sentence, never as a zero.

import { Link, useParams } from 'react-router';
import { PlannedButton } from '../../components/Planned';
import { LoadingRows, TabsFilter, useCopied, useTrail } from '../../components/Parts';
import { ErrorState } from '../../components/States';
import { riskOf } from '../../data/filters';
import { useSession } from '../../data/hooks';
import type { SessionDetail } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatCount, formatDay, formatHm, formatHoursMinutes } from '../../lib/format';
import { isModelName, keyed } from '../../lib/ids';
import { useUrlFilters } from '../../lib/urlState';
import { common } from '../../messages';
import { shell } from '../../shell/messages';
import { m } from './messages';
import { SessionApprovals, SessionCalls } from './SessionCalls';
import { SessionOverview } from './SessionOverview';
import { SessionFiles, SessionMcp, SessionTokens } from './SessionUses';
import { filesOf, mcpCallsOf } from './uses';

const d = m.detail;
const TABS = ['overview', 'calls', 'approvals', 'mcp', 'files', 'tokens'] as const;
type Tab = (typeof TABS)[number];
const FILTERS = { tab: { key: 'tab', fallback: 'overview' as Tab, allowed: TABS } } as const;
/** How often a live session's length is redrawn. */
const TICK_MS = 30_000;

function Header({ s }: { readonly s: SessionDetail }) {
  const { capabilities } = useConsoleConfig();
  const to = usePath();
  const now = useNow(TICK_MS);
  const [copied, copy] = useCopied();
  const r = s.session;
  const risk = riskOf(r);
  // An ended session is over, whatever the row says; its span ends where the host saw it end.
  const ended = s.ended ?? null;
  const live = r.live && ended === null;
  const start = s.started?.at ?? r.startedAt;
  const end = ended?.at ?? (live ? now : r.lastCallAt);
  const cause = s.started?.cause ?? null;
  const span = [
    d.span(formatDay(start), formatHm(start), live ? d.now : formatHm(end), formatHoursMinutes(end - start)),
    ...(cause === null ? [] : [d.started[cause]]),
    ...(ended === null ? [] : [d.ended[ended.cause]]),
  ].join(' · ');
  return (
    <div className="ss-dhead">
      <div className="ss-dtitle">
        <h1 className="ss-h1">
          {d.heading(r.ci === true ? null : r.person, r.agent, r.machine)}
          {live && (
            <span className="ss-live">
              <i aria-hidden="true" />
              {m.live}
            </span>
          )}
        </h1>
        <span className="ss-dsub">
          <span className={`ss-rk ${risk}`}>{d.riskPill(m.risk[risk])}</span>
          {span}
          <span aria-hidden="true">·</span>
          <span className="mono">{keyed('sess', r.id, 4)}</span>
          <button type="button" className="link-button" aria-label={d.copyIdLabel} aria-live="polite" onClick={() => copy(r.id)}>
            {copied ? common.copied : d.copyId}
          </button>
        </span>
      </div>
      {capabilities.evidence ? (
        <Link className="btn2" to={to('evidence')}>
          {d.export}
        </Link>
      ) : (
        <PlannedButton label={d.export} />
      )}
    </div>
  );
}

/** Every model the session used (the usage's split, else the row's model), shapes checked; `null` when none. */
function modelsOf(s: SessionDetail): string | null {
  const split = s.usage?.byModel ?? [];
  const names = (split.length > 0 ? split.map((u) => u.model) : [s.session.model]).filter((n): n is string => n !== null && isModelName(n));
  return names.length === 0 ? null : names.join(', ');
}

/** The protection's label, and strict mode when the session started under it; `null` when neither is known. */
function protectionOf(s: SessionDetail): string | null {
  const parts = [s.protection === null ? null : common.protection[s.protection], s.strict === true ? d.strict : null].filter((p) => p !== null);
  return parts.length === 0 ? null : parts.join(' · ');
}

function Facts({ s }: { readonly s: SessionDetail }) {
  const r = s.session;
  const none = common.none;
  const facts: readonly (readonly [string, string])[] = [
    [d.person, r.ci === true ? m.ci : (r.person ?? none)],
    [d.machine, s.os === '' ? r.machine : `${r.machine} · ${s.os}`],
    [d.agent, s.agentVersion === null || s.agentVersion === '' ? r.agent : `${r.agent} ${s.agentVersion}`],
    [d.protection, protectionOf(s) ?? none],
    [d.models, modelsOf(s) ?? none],
    [d.repository, s.repository === null ? none : (s.repository.name ?? keyed('repo', s.repository.hash))],
  ];
  return (
    <section className="ss-cd" aria-label={d.facts}>
      <dl className="ss-info">
        {facts.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p className="ss-cdfoot">
        {s.fullText ? d.fullTextOn(r.machine) : d.fullTextOff(r.machine)} {d.optIn}
      </p>
    </section>
  );
}

function Body({ s, tab }: { readonly s: SessionDetail; readonly tab: Tab }) {
  switch (tab) {
    case 'overview':
      return <SessionOverview s={s} />;
    case 'calls':
      return <SessionCalls s={s} />;
    case 'approvals':
      return <SessionApprovals s={s} />;
    case 'mcp':
      return <SessionMcp s={s} />;
    case 'files':
      return <SessionFiles s={s} />;
    case 'tokens':
      return <SessionTokens s={s} />;
  }
}

function Session({ s }: { readonly s: SessionDetail }) {
  const [f, setF] = useUrlFilters(FILTERS);
  const v = s.session.verdicts;
  const count: Readonly<Record<Tab, number | undefined>> = {
    overview: undefined,
    calls: s.session.calls,
    approvals: v.review + v.deny + (s.watching ?? 0),
    mcp: mcpCallsOf(s),
    files: filesOf(s),
    tokens: undefined,
  };
  return (
    <>
      <Header s={s} />
      <Facts s={s} />
      <TabsFilter label={d.tabsLabel} value={f.tab} onChange={(t) => setF({ tab: t })} choices={TABS.map((t) => ({ value: t, label: d.tabs[t], count: count[t] === undefined ? undefined : formatCount(count[t]) }))} />
      <Body s={s} tab={f.tab} />
    </>
  );
}

export default function SessionDetailPage() {
  const { sessionId = '' } = useParams();
  const to = usePath();
  const q = useSession(sessionId);
  useTrail([{ text: shell.nav.sessions, to: to('sessions') }, { text: keyed('sess', sessionId, 4) }]);
  return (
    <div className="page ss-page">
      <Link className="ss-back" to={to('sessions')}>
        ← {d.back}
      </Link>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !q.data ? (
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      ) : (
        <Session s={q.data} />
      )}
    </div>
  );
}
