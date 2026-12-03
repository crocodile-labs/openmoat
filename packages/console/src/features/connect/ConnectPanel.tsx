// "Connect your first machine" (Setup-Easy-2-Connect) and "… is connected"
// (Setup-Easy-3-Connected): the enrol command, then the first decisions as they arrive.
// The panel asks ConsoleData.enrolment() again every two seconds until a machine is
// connected. Cloud's setup flow shows it on its own page; the console has it at /connect.

import { Link } from 'react-router';
import { CommandBox } from '../../components/CommandBox';
import { RuleTag, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useEnrolment } from '../../data/hooks';
import { callLabel, toolLabel } from '../../lib/calls';
import { usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatClock } from '../../lib/format';
import { m } from './messages';

function Steps({ connected }: { readonly connected: boolean }) {
  const step = (label: string, state: 'done' | 'current' | 'todo', n: number) => (
    <li className={cx('connect-step', state)} aria-current={state === 'current' ? 'step' : undefined}>
      <span className="connect-mark" aria-hidden="true">
        {state === 'done' ? '✓' : n}
      </span>
      {label}
    </li>
  );
  return (
    <ol className="row connect-steps" aria-label={m.progress}>
      {step(m.steps.signUp, 'done', 1)}
      <li className="connect-sep" aria-hidden="true" />
      {step(m.steps.connect, connected ? 'done' : 'current', 2)}
      <li className="connect-sep" aria-hidden="true" />
      {step(m.steps.done, connected ? 'current' : 'todo', 3)}
    </ol>
  );
}

/** The panel; `home` is where "Go to the console" leads (the console's Overview by default). */
export function ConnectPanel({ home }: { readonly home?: string }) {
  const q = useEnrolment();
  const to = usePath();
  if (q.isError) return <ErrorState error={q.error} onRetry={() => void q.refetch()} />;
  const e = q.data;
  const connected = e?.connected ?? null;
  return (
    <div className="connect-page">
      <section className="connect-card col" aria-labelledby="om-connect" aria-busy={q.isPending || undefined}>
        <Steps connected={connected !== null} />
        {connected === null ? (
          <>
            <div className="connect-titles">
              <h1 className="connect-title" id="om-connect" tabIndex={-1}>
                {m.title}
              </h1>
              <p className="connect-sub">{m.sub}</p>
            </div>
            {e ? <CommandBox size="large" copy="primary" label={m.command} lines={[{ command: e.command }]} /> : <span className="skel connect-skel" />}
            <div className="grid3 connect-how">
              {m.how.map((h) => (
                <div key={h.n} className="connect-how-item">
                  <b>{h.n}</b> · {h.text}
                </div>
              ))}
            </div>
            <div className="row connect-wait" role="status">
              <span className="spin" aria-hidden="true" />
              <span className="strong">{e?.waitingFor ? m.waiting(e.waitingFor) : m.waitingAny}</span>
              <span className="sm">{m.checking}</span>
            </div>
            <span className="sm">
              {m.noOpenMoat} <span className="mono">{m.install}</span> {m.otherSystems}
            </span>
          </>
        ) : (
          <>
            <span className="connect-done" aria-hidden="true">
              ✓
            </span>
            <div className="connect-titles">
              <h1 className="connect-title" id="om-connect" tabIndex={-1}>
                {m.connected(connected.machine)}
              </h1>
              <p className="connect-sub">{m.connectedSub(m.and(connected.agents))}</p>
            </div>
            <section className="connect-feed" aria-label={m.firstTitle}>
              <div className="row connect-feed-head">
                <b>{m.firstTitle}</b>
                <span className="pill ok">{m.streaming}</span>
              </div>
              <ul className="plain-list" aria-label={m.firstCaption}>
                {(e?.first ?? []).map((d, i) => (
                  <li key={d.id} className={cx('row connect-feed-row', i === 0 && 'row-fresh')}>
                    <span className="mono small faint feed-time">{formatClock(d.at)}</span>
                    <VerdictPill verdict={d.verdict} fixed />
                    <span className="feed-agent">{d.agent}</span>
                    <span className="mono small feed-tool">{toolLabel(d)}</span>
                    <span className="mono small faint grow">{callLabel(d.call, d.toolKind)}</span>
                    <RuleTag>{d.rules.join(', ')}</RuleTag>
                  </li>
                ))}
              </ul>
            </section>
            <Link className="btn" to={home ?? to('')}>
              {m.goToConsole}
            </Link>
            <span className="sm">{m.inviteLater}</span>
          </>
        )}
      </section>
    </div>
  );
}

export default function ConnectPage() {
  return <ConnectPanel />;
}
