// Approvals (Approvals-Fast): the waiting held calls on the left, the chosen one with its
// full context in the middle, and on the right either the Slack preview of the same
// request (only when the host says Slack is connected) or where else calls are answered.

import { useState } from 'react';
import { Link } from 'react-router';
import { Tabs } from '../../components/Filters';
import { PageHeader } from '../../components/PageHeader';
import { Pill, ToBuild } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useApprovals } from '../../data/hooks';
import type { AnsweredApproval, Approval, ApprovalsPage as Page } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { keyed } from '../../lib/ids';
import { formatCount, formatCountdown, formatHm } from '../../lib/format';
import { ApprovalCard } from './ApprovalCard';
import { m } from './messages';

type Tab = 'waiting' | 'answered' | 'expired';

function AnsweredRow({ a }: { readonly a: AnsweredApproval }) {
  const approved = a.outcome === 'approved';
  return (
    <li className="row list-row">
      <span className={cx('strong', approved ? 'allow-text' : 'deny-text')} role="img" aria-label={approved ? m.answered.approvedLabel : m.answered.declinedLabel}>
        {approved ? m.answered.approved : m.answered.declined}
      </span>
      <span className="mono small grow clip">{a.text ?? a.toolKind}</span>
      <span className="small faint">{m.answered.by(a.channel === 'terminal' ? m.answered.terminal : a.by, formatHm(a.at))}</span>
    </li>
  );
}

/** The left column: each waiting call, its rule, time left and where; one is chosen. */
function WaitingList({ waiting, chosen, onChoose, now }: { readonly waiting: readonly Approval[]; readonly chosen: string | null; readonly onChoose: (id: string) => void; readonly now: number }) {
  return (
    <nav className="col waiting-list" aria-label={m.list}>
      <span className="lbl">{m.waitingCount(waiting.length)}</span>
      <ul className="plain-list col">
        {waiting.map((a) => {
          const left = a.expiresAt - now;
          return (
            <li key={a.id}>
              <button type="button" className={cx('waiting-item col', a.id === chosen && 'on')} aria-current={a.id === chosen || undefined} onClick={() => onChoose(a.id)}>
                <span className="row">
                  <span className="mono strong">{a.rules.join(', ')}</span>
                  <span className={cx('mono small push', left > 0 ? 'review-text' : 'faint')}>{left > 0 ? formatCountdown(left) : m.expiredNow}</span>
                </span>
                <span className="small">
                  <span className="mono">{a.machine}</span> · {a.agent}
                </span>
                <span className="sm">{a.person}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}

/** What the same request looks like in Slack: a picture of the message, never a second place to click. */
function SlackPreview({ a }: { readonly a: Approval }) {
  const { workspaceName } = useConsoleConfig();
  const s = m.slack;
  const call = a.context?.call ?? null;
  const rc = s.ruleCall(a.rules.join(', '), call === null ? m.toolKind(a.toolKind) : keyed('cmd', call));
  return (
    <>
      <section className="col" aria-label={s.title}>
        <div className="row">
          <span className="lbl">{s.title}</span>
          <Pill tone="info">{s.relayed}</Pill>
        </div>
        <figure className="slack-preview col" aria-label={s.previewLabel}>
          <div className="row slack-channel">
            {s.channel}
            {workspaceName !== null && <span className="sm">{workspaceName}</span>}
          </div>
          <div className="col slack-message">
            <div className="row">
              <b>{s.app}</b>
              <span className="slack-tag">{s.appTag}</span>
              <span className="sm">{formatHm(a.createdAt)}</span>
            </div>
            <span>
              <b>{s.held}</b>
              {s.heldLine(a.agent)}
              <span className="mono">{a.machine}</span>
              {s.heldPerson(a.person)}
            </span>
            <span className="slack-quote sm">
              <span>
                <span className="mono">{rc.rule}</span> · <span className="mono">{rc.call}</span>
              </span>{' '}
              <span>{s.expires(formatHm(a.expiresAt))}</span>
            </span>
            <span className="row" aria-hidden="true">
              <span className="btn btn-sm inert">{s.approve}</span>
              <span className="btn2 btn-sm inert">{s.decline}</span>
              <span className="btn2 btn-sm inert">{s.open}</span>
            </span>
            <span className="sm">{s.fine}</span>
          </div>
        </figure>
      </section>
      <section className="card col" aria-label={s.never}>
        <span className="lbl">{s.never}</span>
        <ul className="tick xl">
          <li>{s.neverText}</li>
          <li>{s.neverPower}</li>
        </ul>
      </section>
    </>
  );
}

function Channels({ page }: { readonly page: Page }) {
  const { capabilities } = useConsoleConfig();
  const c = m.channels;
  return (
    <>
      <section className="card col side-card" aria-labelledby="om-channels">
        <h2 className="h2" id="om-channels">
          {c.title}
        </h2>
        <ul className="plain-list">
          <li className="row list-row">
            <span className="grow">{c.terminal}</span>
            <span className="mono small faint">{m.allowLast}</span>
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
      <section className="card col side-card" aria-labelledby="om-answered">
        <h2 className="h2" id="om-answered">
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
      <p className="sm">{m.footnote}</p>
    </>
  );
}

export default function ApprovalsPage() {
  const { mode, capabilities } = useConsoleConfig();
  const q = useApprovals();
  const now = useNow(1000);
  const to = usePath();
  const [tab, setTab] = useState<Tab>('waiting');
  const [chosen, setChosen] = useState<string | null>(null);
  // Calls answered here stay on screen with their result after the list reloads.
  const [kept, setKept] = useState<readonly Approval[]>([]);
  const page = q.data;
  const waiting = page ? [...page.waiting, ...kept.filter((k) => !page.waiting.some((w) => w.id === k.id))] : [];
  const keep = (a: Approval): void => setKept((list) => (list.some((x) => x.id === a.id) ? list : [...list, a]));
  const current = waiting.find((a) => a.id === chosen) ?? waiting[0] ?? null;

  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          mode === 'cloud' ? (
            <Link className="btn2" to={to('organisation')}>
              {m.whoCanApprove}
            </Link>
          ) : undefined
        }
      />
      <Tabs
        label={m.tabs}
        value={tab}
        onChange={setTab}
        choices={[
          { value: 'waiting', label: m.waiting, count: page ? <span className="pill warn xs">{formatCount(page.waiting.length)}</span> : undefined },
          { value: 'answered', label: m.answeredToday, count: page ? formatCount(page.answeredToday) : undefined },
          { value: 'expired', label: m.expired, count: page ? formatCount(page.expired) : undefined },
        ]}
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="grid-fast">
          <SkeletonBlock lines={6} />
          <SkeletonBlock lines={10} />
          <SkeletonBlock lines={6} />
        </div>
      )}
      {page && tab === 'waiting' && (
        <div className="grid-fast">
          {current === null ? (
            <section className="card fast-empty">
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
            <>
              <WaitingList waiting={waiting} chosen={current.id} onChoose={setChosen} now={now} />
              <ApprovalCard key={current.id} approval={current} now={now} onAnswer={keep} />
            </>
          )}
          <div className="col">{capabilities.slack && current !== null ? <SlackPreview a={current} /> : <Channels page={page} />}</div>
        </div>
      )}
      {page && tab === 'answered' && (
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
      {page && tab === 'expired' && (
        <section className="card">
          <p className="sm">{m.expiredBody(page.expired)}</p>
        </section>
      )}
    </div>
  );
}
