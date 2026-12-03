// One session (Console-SessionDetail): its decisions, and why it got stricter.

import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Button } from '../../components/Button';
import { DefinitionList } from '../../components/DefinitionList';
import { Tabs } from '../../components/Filters';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useSession } from '../../data/hooks';
import type { Decision, SessionDetail } from '../../data/types';
import { callLabel, toolLabel } from '../../lib/calls';
import { copyText } from '../../lib/clipboard';
import { useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatCount, formatDuration, formatHm } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { TAINT_TONE } from './SessionsPage';

type Tab = 'timeline' | 'calls' | 'files' | 'network' | 'mcp' | 'approvals';
const d = m.detail;

/** `openmoat why` for the newest deny or review of the session, by its time in UTC. */
function whyCommand(events: readonly Decision[]): string {
  const stopped = events.find((e) => e.verdict === 'deny' || e.verdict === 'review');
  return stopped ? d.whyCommand(new Date(stopped.at).toISOString().slice(11, 19)) : d.whyLast;
}

function Timeline({ s }: { readonly s: SessionDetail }) {
  const v = s.verdicts;
  return (
    <div className="grid-detail">
      <section className="card card-flush col-fill" aria-labelledby="om-tl">
        <div className="row card-bar">
          <h2 className="h2" id="om-tl">
            {d.decisions}
          </h2>
          <span className="mono small muted push">{d.verdictLine(formatCount(v.allow), formatCount(v.defer), formatCount(v.review), formatCount(v.deny))}</span>
        </div>
        <ul className="event-list" aria-label={d.decisionsCaption}>
          {s.events.map((e) => (
            <li key={e.id} className="row event-row">
              <span className="mono small muted event-time">{formatHm(e.at)}</span>
              <VerdictPill verdict={e.verdict} fixed />
              <span className="mono small event-tool">{toolLabel(e)}</span>
              <span className="mono small clip event-call">{callLabel(e.call, e.toolKind)}</span>
              <span className="mono small muted">{e.rules.join(', ')}</span>
            </li>
          ))}
        </ul>
      </section>
      <section className="card col" aria-labelledby="om-taint">
        <h2 className="h2" id="om-taint">
          {d.stricter}
        </h2>
        <p className="sm">{d.stricterSub}</p>
        {s.taint.length === 0 ? (
          <p className="sm">{d.noTaint}</p>
        ) : (
          <ol className="taint-list">
            {s.taint.map((t, i) => (
              <li key={i} className={cx('taint-step', `taint-${t.tone}`)}>
                <span className="taint-dot" aria-hidden="true" />
                <span className="small muted">{t.at === null ? d.now : formatHm(t.at)}</span>
                <span className="taint-title">{t.title}</span>
                <span className="sm">
                  {t.rule !== null && <span className="mono">{t.rule}</span>}
                  {t.rule !== null && ': '}
                  {t.detail}
                </span>
              </li>
            ))}
          </ol>
        )}
      </section>
    </div>
  );
}

export default function SessionDetailPage() {
  const { sessionId = '' } = useParams();
  const q = useSession(sessionId);
  const now = useNow(30_000);
  const to = usePath();
  const [tab, setTab] = useState<Tab>('timeline');
  const [copied, setCopied] = useState(false);
  const back = (
    <Link className="back-link" to={to('sessions')}>
      {d.back}
    </Link>
  );
  if (q.isError) {
    return (
      <div className="page page-tight">
        {back}
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  }
  const s = q.data;
  if (!s) {
    return (
      <div className="page page-tight">
        {back}
        <SkeletonBlock lines={3} />
        <div className="grid-detail">
          <SkeletonBlock lines={8} />
          <SkeletonBlock lines={5} />
        </div>
      </div>
    );
  }
  const row = s.session;
  const title = row.person === 'CI' ? d.headingCi(row.agent, row.machine) : d.heading(row.person, row.agent, row.machine);
  const copyWhy = (): void => {
    void copyText(whyCommand(s.events)).then((ok) => setCopied(ok));
  };
  return (
    <div className="page page-tight">
      {back}
      <Tabs
        label={d.tabs}
        value={tab}
        onChange={setTab}
        choices={[
          { value: 'timeline', label: d.timeline },
          { value: 'calls', label: d.callsTab, count: formatCount(row.calls) },
          { value: 'files', label: d.files, count: formatCount(s.counts.files) },
          { value: 'network', label: d.network, count: formatCount(s.counts.network) },
          { value: 'mcp', label: d.mcp, count: formatCount(s.counts.mcp) },
          { value: 'approvals', label: d.approvals, count: formatCount(s.counts.approvals) },
        ]}
      />
      <section className="card col session-head">
        <div className="row">
          <h1 className="h1 session-title" tabIndex={-1}>
            {title}
          </h1>
          {row.live && <Pill tone="ok">{common.live}</Pill>}
          <Button variant="secondary" className="push" onClick={copyWhy} aria-live="polite">
            {copied ? d.copied : d.copyWhy}
          </Button>
        </div>
        <div className="row pills-row">
          {row.denied > 0 && <Pill tone="bad">{d.deniedPill(row.denied)}</Pill>}
          {row.held > 0 && <Pill tone="warn">{d.heldPill(row.held)}</Pill>}
          {row.taint !== 'clean' && <Pill tone={TAINT_TONE[row.taint]}>{d.taintPill(common.taint[row.taint])}</Pill>}
          <span className="mono small muted">{row.id}</span>
        </div>
        <DefinitionList
          layout="columns"
          items={[
            { term: d.person, detail: row.person },
            { term: d.machine, detail: row.machine, mono: true },
            { term: d.agent, detail: `${row.agent} ${s.agentVersion}`.trim() },
            { term: d.protection, detail: common.protection[s.protection] },
            { term: d.policy, detail: s.policy },
            { term: d.startedAt, detail: `${formatHm(row.startedAt)} · ${formatDuration((row.live ? now : row.lastCallAt) - row.startedAt)}` },
            { term: d.calls, detail: formatCount(row.calls), mono: true },
          ]}
        />
      </section>
      {tab === 'timeline' ? (
        <Timeline s={s} />
      ) : (
        <section className="card">
          <p className="sm">
            {d.otherTab} <span className="mono">{d.otherCommand}</span>
          </p>
        </section>
      )}
    </div>
  );
}
