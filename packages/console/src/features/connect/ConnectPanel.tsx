// "Connect your first machine" (F-3-1) and "… is connected" (F-4-15): the enrol
// command, then the first decisions as they arrive.
// The panel asks ConsoleData.enrolment() again every two seconds until a machine is
// connected. Cloud's setup flow shows it on its own page; the console has it at /connect.

import { Link } from 'react-router';
import { useBrand } from '../../brand';
import { CommandBox } from '../../components/CommandBox';
import { RuleTag, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useEnrolment } from '../../data/hooks';
import type { Decision } from '../../data/types';
import { callLabel, toolLabel } from '../../lib/calls';
import { usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { docsHref } from '../../lib/href';
import { formatClock } from '../../lib/format';
import { m } from './messages';

/**
 * The enrol command, one command per line. A `&&` chain is split too: `openmoat cloud
 * enrol` exits 0 after a "no" at its privacy screen, so a chained `openmoat doctor
 * --accept` would then re-pin any other pending change without the person reading it.
 */
function commandLines(command: string): string[] {
  return command
    .split(/\n|\s&&\s/)
    .map((line) => line.trim())
    .filter((line) => line !== '');
}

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

/** The panel; `home` is where "Go to the console" leads (the console's Inbox by default). */
export function ConnectPanel({ home }: { readonly home?: string }) {
  const q = useEnrolment();
  const guide = docsHref(useBrand().docsUrl);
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
            {e ? <CommandBox size="large" copy="primary" label={m.command} lines={commandLines(e.command).map((command) => ({ command }))} /> : <span className="skel connect-skel" />}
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
              {m.noOpenMoat} <span className="mono">{m.install}</span>
              {guide !== null && (
                <>
                  {' '}
                  {m.otherSystems}{' '}
                  <a href={guide} target="_blank" rel="noreferrer">
                    {m.installGuide}
                  </a>
                </>
              )}
            </span>
          </>
        ) : (
          <ConnectedContent machine={connected.machine} agents={connected.agents} first={e?.first ?? []} home={home ?? to('')} />
        )}
      </section>
    </div>
  );
}

export interface ConnectedProps {
  /** The machine that connected ("maya-mbp"). */
  readonly machine: string;
  /** Its agents, as the machine named them ("Claude Code", "Codex"). */
  readonly agents: readonly string[];
  /** Its first decisions, newest first: keyed hashes, "path not sent" for file tools. */
  readonly first: readonly Decision[];
  /** Where "Go to the console ›" leads: the workspace's Inbox (F-5-1, Personal F-5-2). */
  readonly home: string;
}

/**
 * F-4-15's "… is connected" without its frame: the agents line ("metadata only · each
 * call decided on the machine"), "First decisions, live", "Go to the console ›" and the
 * invite hint. Inside the card's `aria-labelledby="om-connect"`.
 */
function ConnectedContent({ machine, agents, first, home }: ConnectedProps) {
  return (
    <>
      <span className="connect-done" aria-hidden="true">
        ✓
      </span>
      <div className="connect-titles">
        <h1 className="connect-title" id="om-connect" tabIndex={-1}>
          {m.connected(machine)}
        </h1>
        <p className="connect-sub">{m.connectedSub(m.and(agents))}</p>
      </div>
      <section className="connect-feed" aria-label={m.firstTitle}>
        <div className="row connect-feed-head">
          <b>{m.firstTitle}</b>
          <span className="pill ok">{m.streaming}</span>
        </div>
        <ul className="plain-list" aria-label={m.firstCaption}>
          {first.map((d, i) => (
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
      <Link className="btn" to={home}>
        {m.goToConsole}
      </Link>
      <span className="sm">{m.inviteLater}</span>
    </>
  );
}

/**
 * F-4-15's "Connected" card on its own, for a host's setup flow (Cloud mounts it on its
 * own page with what its enrolment returned): the three steps, all done, and the
 * connected content. It reads no data; render it inside a React Router.
 */
export function ConnectedPanel(props: ConnectedProps) {
  return (
    <div className="connect-page">
      <section className="connect-card col" aria-labelledby="om-connect">
        <Steps connected />
        <ConnectedContent {...props} />
      </section>
    </div>
  );
}

export default function ConnectPage() {
  return <ConnectPanel />;
}
