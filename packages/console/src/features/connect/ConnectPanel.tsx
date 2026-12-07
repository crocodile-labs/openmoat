// "Connect your first machine" (F-3-1) and "… is connected" (F-4-15): the enrol
// command, then the first decisions as they arrive.
// The panel asks ConsoleData.enrolment() again every two seconds until a machine is
// connected. Cloud's setup flow shows it on its own page; the console has it at /connect,
// where the connected state draws the setup steps itself (`ConnectedPanel`'s `steps`).

import { Link } from 'react-router';
import { useBrand } from '../../brand';
import { AcceptNote } from '../../components/AcceptNote';
import { CommandBox } from '../../components/CommandBox';
import { CmdText } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useEnrolment } from '../../data/hooks';
import type { Decision } from '../../data/types';
import { VERDICT_TONE, callLabel, pathWithheld, toolLabel } from '../../lib/calls';
import { usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { docsHref } from '../../lib/href';
import { formatClock } from '../../lib/format';
import { common, parts } from '../../messages';
import { Icon } from '../../shell/icons';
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
  if (connected !== null) {
    return <ConnectedPanel machine={connected.machine} agents={connected.agents} first={e?.first ?? []} home={home ?? to('')} steps />;
  }
  const lines = e ? commandLines(e.command) : [];
  return (
    <div className="connect-page">
      <section className="connect-card col" aria-labelledby="om-connect" aria-busy={q.isPending || undefined}>
        <Steps connected={false} />
        <div className="connect-titles">
          <h1 className="connect-title" id="om-connect" tabIndex={-1}>
            {m.title}
          </h1>
          <p className="connect-sub">{m.sub}</p>
          {/* The accept line is a step of its own: say why before it is pasted. */}
          {lines.includes(parts.acceptNote.command) && <AcceptNote className="connect-sub" />}
        </div>
        {e ? <CommandBox size="large" copy="primary" label={m.command} lines={lines.map((command) => ({ command }))} /> : <span className="skel connect-skel" />}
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
          {m.noOpenMoat} <CmdText>{m.install}</CmdText>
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
  /**
   * Draw the three setup steps (Sign up, Connect a machine, Done) above the panel. Off by
   * default: on F-4-15 the steps sit in the setup page's own header, which the host
   * draws. The console's own /connect page, which has no such header, turns it on.
   */
  readonly steps?: boolean;
}

/** One first decision as F-4-15's table row: time, verdict, agent, tool, call, rule. */
function FirstRow({ d, fresh }: { readonly d: Decision; readonly fresh: boolean }) {
  return (
    <tr className={fresh ? 'row-fresh' : undefined}>
      <td className="connected-time">{formatClock(d.at)}</td>
      <td>
        <Pill tone={VERDICT_TONE[d.verdict]}>{common.verdictWord[d.verdict]}</Pill>
      </td>
      <td>{d.agent}</td>
      <td>{toolLabel(d)}</td>
      <td>{pathWithheld(d.call, d.toolKind) ? <span className="meta">{common.pathNotSent}</span> : <span className="mono small">{callLabel(d.call, d.toolKind)}</span>}</td>
      <td>
        <span className="mono small">{d.rules.join(', ') || common.none}</span>
      </td>
    </tr>
  );
}

/**
 * F-4-15's "… is connected", as the board draws it in the setup page's main column: a
 * tick and the 28/36 title, the agents line ("metadata only · each call decided on the
 * machine"), the "First decisions, live" card with its six-column table, then "Go to the
 * console ›" and the invite hint.
 */
function ConnectedContent({ machine, agents, first, home }: Omit<ConnectedProps, 'steps'>) {
  return (
    <>
      <div className="row connected-head">
        <span className="connected-tick">
          <Icon name="check" size={24} strokeWidth={2} />
        </span>
        <h1 className="h1 connected-title" id="om-connect" tabIndex={-1}>
          {m.connected(machine)}
        </h1>
      </div>
      <p className="sub connected-sub">{m.connectedSub(m.and(agents))}</p>
      <section className="card flush" aria-labelledby="om-first">
        <div className="card-head">
          <h2 className="st grow" id="om-first">
            {m.firstTitle}
          </h2>
          <span className="row connected-live">
            <span aria-hidden="true">●</span>
            {m.streaming}
          </span>
        </div>
        <table className="tbl">
          <caption className="sr-only">{m.firstCaption}</caption>
          <thead>
            <tr>
              <th scope="col">{m.cols.time}</th>
              <th scope="col">{m.cols.verdict}</th>
              <th scope="col">{m.cols.agent}</th>
              <th scope="col">{m.cols.tool}</th>
              <th scope="col">{m.cols.call}</th>
              <th scope="col">{m.cols.rule}</th>
            </tr>
          </thead>
          <tbody>
            {first.map((d, i) => (
              <FirstRow key={d.id} d={d} fresh={i === 0} />
            ))}
          </tbody>
        </table>
      </section>
      <div className="row connected-next">
        <Link className="btn lg" to={home}>
          {m.goToConsole}
        </Link>
        <span className="meta connected-hint">{m.inviteLater}</span>
      </div>
    </>
  );
}

/**
 * F-4-15's "Connected" on its own, for a host's setup flow (Cloud mounts it in its setup
 * page's main column with what its enrolment returned). It reads no data; render it
 * inside a React Router. `steps` adds the setup steps for a page without its own header.
 */
export function ConnectedPanel({ steps = false, ...props }: ConnectedProps) {
  return (
    <section className="connected" aria-labelledby="om-connect">
      {steps && (
        <div className="connected-steps">
          <Steps connected />
        </div>
      )}
      <ConnectedContent {...props} />
    </section>
  );
}

export default function ConnectPage() {
  return <ConnectPanel />;
}
