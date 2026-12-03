// Approvals (Console-Approvals, and Console-States' empty and refused states).

import { useState } from 'react';
import { Tabs } from '../../components/Filters';
import { PageHeader } from '../../components/PageHeader';
import { Pill, ToBuild } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useApprovals } from '../../data/hooks';
import type { AnsweredApproval, Approval } from '../../data/types';
import { useConsoleConfig, useNow } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatCount, formatHm } from '../../lib/format';
import { ApprovalCard } from './ApprovalCard';
import { m } from './messages';

type Tab = 'waiting' | 'answered' | 'expired';

function AnsweredRow({ a }: { readonly a: AnsweredApproval }) {
  const approved = a.outcome === 'approved';
  return (
    <li className="row list-row">
      <span className={cx('mark-strong', approved ? 'allow-text' : 'deny-text')} role="img" aria-label={approved ? m.answered.approvedLabel : m.answered.declinedLabel}>
        {approved ? m.answered.approved : m.answered.declined}
      </span>
      <span className="mono small grow clip">{a.text ?? a.toolKind}</span>
      <span className="small muted">{m.answered.by(a.channel === 'terminal' ? m.answered.terminal : a.by, formatHm(a.at))}</span>
    </li>
  );
}

export default function ApprovalsPage() {
  const { capabilities } = useConsoleConfig();
  const q = useApprovals();
  const now = useNow(1000);
  const [tab, setTab] = useState<Tab>('waiting');
  // Cards answered here stay on screen with their result after the list reloads.
  const [kept, setKept] = useState<readonly Approval[]>([]);
  const page = q.data;
  const waiting = page ? [...page.waiting, ...kept.filter((k) => !page.waiting.some((w) => w.id === k.id))] : [];
  const keep = (a: Approval): void => setKept((list) => (list.some((x) => x.id === a.id) ? list : [...list, a]));
  const c = m.channels;

  return (
    <div className="page">
      <PageHeader title={m.title} sub={m.sub} help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }} />
      <Tabs
        label={m.tabs}
        value={tab}
        onChange={setTab}
        choices={[
          { value: 'waiting', label: m.waiting, count: page ? <span className="pill warn tab-pill">{formatCount(page.waiting.length)}</span> : undefined },
          { value: 'answered', label: m.answeredToday, count: page ? formatCount(page.answeredToday) : undefined },
          { value: 'expired', label: m.expired, count: page ? formatCount(page.expired) : undefined },
        ]}
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="grid-approvals">
          <div className="col">
            <SkeletonBlock lines={5} />
            <SkeletonBlock lines={5} />
          </div>
          <SkeletonBlock lines={6} />
        </div>
      )}
      {page && (
        <div className="grid-approvals">
          <div className="col">
            {tab === 'waiting' &&
              (waiting.length === 0 ? (
                <section className="card">
                  <EmptyState
                    dashed
                    icon="shield"
                    tone="ok"
                    title={m.empty.title}
                    body={m.empty.body}
                    action={
                      <button type="button" className="link-button strong" onClick={() => setTab('answered')}>
                        {m.empty.link}
                      </button>
                    }
                  />
                </section>
              ) : (
                waiting.map((a) => <ApprovalCard key={a.id} approval={a} now={now} onAnswer={keep} />)
              ))}
            {tab === 'answered' && (
              <section className="card" aria-label={m.answered.title}>
                {page.answered.length === 0 ? (
                  <p className="sm">{m.answered.none}</p>
                ) : (
                  <ul className="plain-list">
                    {page.answered.map((a) => (
                      <AnsweredRow key={a.id} a={a} />
                    ))}
                  </ul>
                )}
              </section>
            )}
            {tab === 'expired' && (
              <section className="card">
                <p className="sm">{m.expiredBody(page.expired)}</p>
              </section>
            )}
          </div>
          <div className="col">
            <section className="card" aria-labelledby="om-channels">
              <h2 className="h2 card-title-gap" id="om-channels">
                {c.title}
              </h2>
              <ul className="plain-list">
                <li className="row list-row">
                  <span className="grow">{c.terminal}</span>
                  <span className="mono small muted">{m.allowLast}</span>
                </li>
                <li className="row list-row">
                  <span className="grow">{c.telegram}</span>
                  {page.telegramMachines > 0 ? <Pill tone="ok">{c.telegramOn(page.telegramMachines)}</Pill> : <ToBuild />}
                </li>
                <li className="row list-row">
                  <span className="grow">{c.console}</span>
                  {capabilities.answerApprovals ? <Pill tone="ok">{c.consoleOn}</Pill> : <ToBuild />}
                </li>
                <li className="row list-row">
                  <span className="grow">{c.slack}</span>
                  {capabilities.slack ? <Pill tone="ok">{c.consoleOn}</Pill> : <ToBuild />}
                </li>
              </ul>
            </section>
            <section className="card" aria-labelledby="om-answered">
              <h2 className="h2 card-title-gap" id="om-answered">
                {m.answered.title}
              </h2>
              {page.answered.length === 0 ? (
                <p className="sm">{m.answered.none}</p>
              ) : (
                <ul className="plain-list">
                  {page.answered.slice(0, 3).map((a) => (
                    <AnsweredRow key={a.id} a={a} />
                  ))}
                </ul>
              )}
            </section>
            <p className="sm footnote">{m.footnote}</p>
          </div>
        </div>
      )}
    </div>
  );
}
