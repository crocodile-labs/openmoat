// The inbox (Home-Inbox, Home-Personal): what needs a person now, highest priority
// first, each with the one place it is handled or the one command that fixes it. It is
// the console's first page in both modes; the charts are on Analytics.

import { useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { AnswerControls } from '../../components/AnswerControls';
import { CommandBox } from '../../components/CommandBox';
import { Chips } from '../../components/Filters';
import { PageHeader } from '../../components/PageHeader';
import { Pill, RuleTag } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useBrand } from '../../brand';
import { useInbox, useShellInfo } from '../../data/hooks';
import type { Inbox, InboxCall, InboxItem, Protection } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { docsHref } from '../../lib/href';
import { FIX_COMMAND, MCP_ACCEPT, hexPrefix, keyed, serverLabel } from '../../lib/ids';
import { formatAgo, formatCount, formatCountdown, formatDay, formatDayTime, formatMinSec, formatWeekday } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { SetupCard } from './SetupCard';

const k = m.kind;

const ICON: Record<InboxItem['kind'], { d: string; tone: Tone }> = {
  approvals: { d: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4', tone: 'warn' },
  'mcp-new': { d: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4', tone: 'bad' },
  'mcp-changed': { d: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4', tone: 'warn' },
  'rollout-drift': { d: 'M6 3h9l4 4v14H6zM9 12h7M9 16h5', tone: 'warn' },
  drift: { d: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z', tone: 'warn' },
  silent: { d: 'M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z', tone: 'grey' },
  outdated: { d: 'M12 19V5M5 12l7-7 7 7', tone: 'info' },
  unprotected: { d: 'M12 4l9 16H3zM12 10v4M12 17v.5', tone: 'bad' },
  case: { d: 'M4 7h16v13H4zM9 7V4h6v3M4 12h16', tone: 'grey' },
};

const PRIORITY_TONE = { p1: 'bad', p2: 'warn', p3: 'grey' } as const;

/** The items this console can act on: a case only with Cloud's cases. */
function visible(items: readonly InboxItem[], cases: boolean): InboxItem[] {
  return items.filter((i) => i.kind !== 'case' || cases);
}

function Fix({ command }: { readonly command: string }) {
  return <CommandBox size="compact" lines={[{ command }]} label={m.fixLabel(command)} className="inbox-fix" />;
}

function Mono({ children }: { readonly children: ReactNode }) {
  return <span className="mono">{children}</span>;
}

/** A held call under the approvals item: rule, where, the call's hash, time left, and the answer. */
function CallRow({ call, now }: { readonly call: InboxCall; readonly now: number }) {
  const { capabilities } = useConsoleConfig();
  const to = usePath();
  const left = call.expiresAt - now;
  return (
    <li className="col inbox-call">
      <div className="row inbox-call-head">
        <RuleTag>{call.rule}</RuleTag>
        <span className="small">
          <Mono>{call.machine}</Mono> · {call.agent} · {call.person}
        </span>
        <span className="mono small faint">{keyed('cmd', call.call)}</span>
        <span className={cx('mono small push', left > 0 ? 'review-text' : 'faint')}>{formatCountdown(left)}</span>
        <Link className="btn2 btn-sm" to={to('approvals')}>
          {m.action.review}
        </Link>
      </div>
      {capabilities.answerApprovals && <AnswerControls compact target={{ id: call.id, digest: call.digest, machine: call.machine, person: call.person, expiresAt: call.expiresAt }} now={now} />}
    </li>
  );
}

interface Line {
  readonly count: number;
  readonly title: string;
  readonly sub: ReactNode;
  readonly tools: ReactNode;
  readonly below?: ReactNode;
}

function lineOf(item: InboxItem, ctx: { readonly personal: boolean; readonly now: number; readonly to: (p: string) => string; readonly rolloutLinks: boolean }): Line {
  const { to, now } = ctx;
  switch (item.kind) {
    case 'approvals':
      return {
        count: item.calls.length,
        title: ctx.personal ? k.approvalsPersonal(item.calls.length) : k.approvals(item.calls.length),
        sub: k.approvalsSub,
        tools: (
          <Link className="btn2 btn-sm" to={to('approvals')}>
            {m.action.openApprovals}
          </Link>
        ),
        below: (
          <ul className="plain-list col inbox-calls">
            {item.calls.map((c) => (
              <CallRow key={c.id} call={c} now={now} />
            ))}
          </ul>
        ),
      };
    case 'mcp-new': {
      const s = k.mcpNewSub(item.person, item.machine, item.agent, item.tools);
      return {
        count: 1,
        title: k.mcpNew,
        sub: (
          <>
            <RuleTag>{serverLabel(item.server)}</RuleTag>
            {s.before}
            {s.person}
            {s.on}
            <Mono>{s.machine}</Mono>
            {s.rest}
          </>
        ),
        tools: (
          <Link className="btn2 btn-sm" to={to('mcp')}>
            {m.action.review}
          </Link>
        ),
      };
    }
    case 'mcp-changed': {
      const s = k.mcpChangedSub(keyed('tool', item.tool, 4), hexPrefix(item.pinned), hexPrefix(item.seen));
      const accept = item.server.name === null ? MCP_ACCEPT : `${MCP_ACCEPT} ${item.server.name}`;
      return {
        count: 1,
        title: k.mcpChanged,
        sub: (
          <>
            <RuleTag>{serverLabel(item.server)}</RuleTag> · <Mono>{s.tool}</Mono>
            {s.rest}
          </>
        ),
        tools: (
          <>
            <Link className="btn2 btn-sm" to={to('mcp')}>
              {m.action.compare}
            </Link>
            <Fix command={accept} />
          </>
        ),
      };
    }
    case 'rollout-drift':
      return {
        count: 1,
        title: k.rollout(item.machines.length),
        sub: (
          <>
            {k.rolloutSub(item.bundle, item.serial)}
            {item.machines.map((x, i) => (
              <span key={x}>
                {i > 0 && ', '}
                <Mono>{x}</Mono>
              </span>
            ))}
            {k.rolloutSubEnd(item.serial, item.machines.length)}
          </>
        ),
        tools: ctx.rolloutLinks ? (
          <Link className="btn2 btn-sm" to={to('policy-rollout')}>
            {m.action.seeDrift}
          </Link>
        ) : null,
      };
    case 'drift':
      return {
        count: item.machines.length,
        title: k.drift(item.machines.length),
        sub: (
          <>
            {item.machines.map((x, i) => (
              <span key={x}>
                {i > 0 && ', '}
                <Mono>{x}</Mono>
              </span>
            ))}
            {k.driftSub}
          </>
        ),
        tools: <Fix command={FIX_COMMAND.drift} />,
      };
    case 'silent':
      return {
        count: item.machines.length,
        title: k.silent(item.machines.length),
        sub: (
          <>
            {item.machines.map((x, i) => (
              <span key={x.name}>
                {i > 0 && ', '}
                <Mono>{x.name}</Mono>
                {x.person !== 'CI' && ` (${x.person})`}
              </span>
            ))}
            {k.silentSub(formatDayTime(item.since))}
          </>
        ),
        tools: (
          <>
            <Link className="btn2 btn-sm" to={to('fleet')}>
              {m.action.fleet}
            </Link>
            <Fix command={FIX_COMMAND.silent} />
          </>
        ),
      };
    case 'outdated':
      return {
        count: item.machines.length,
        title: k.outdated(item.machines.length),
        sub: (
          <>
            {k.outdatedSub(item.from, item.to)}
            {item.machines.join(', ')}
            {k.outdatedEnd} ·{' '}
            <Link className="strong" to={to('fleet')}>
              {m.action.fleet}
            </Link>
          </>
        ),
        tools: <Fix command={FIX_COMMAND.outdated} />,
      };
    case 'unprotected':
      return {
        count: item.agents.length,
        title: k.unprotected(item.agents.length),
        sub: (
          <>
            {item.agents.map((a, i) => (
              <span key={`${a.machine}/${a.agent}`}>
                {i > 0 && ', '}
                {a.agent}
                {k.on}
                <Mono>{a.machine}</Mono>
              </span>
            ))}
            {k.unprotectedSub}
          </>
        ),
        tools: (
          <>
            <Link className="btn2 btn-sm" to={to('agents')}>
              {m.action.agents}
            </Link>
            <Fix command={FIX_COMMAND.unprotected} />
          </>
        ),
      };
    case 'case': {
      const e = k.caseEnd(item.machine, item.assignee, formatAgo(item.openedAt, now).replace(' ago', ''));
      return {
        count: 1,
        title: k.case,
        sub: (
          <>
            {k.caseSub(item.caseId)}
            <RuleTag>{item.rule}</RuleTag>
            {e.on}
            <Mono>{e.machine}</Mono>
            {e.rest}
          </>
        ),
        tools: (
          <Link className="btn2 btn-sm" to={to(`cases/${encodeURIComponent(item.caseId)}`)}>
            {m.action.openCase}
          </Link>
        ),
      };
    }
  }
}

function ItemRow({ item, personal, now }: { readonly item: InboxItem; readonly personal: boolean; readonly now: number }) {
  const { capabilities } = useConsoleConfig();
  const to = usePath();
  const line = lineOf(item, { personal, now, to, rolloutLinks: capabilities.rolloutLinks });
  const icon = ICON[item.kind];
  return (
    <li className="col inbox-item" aria-label={`${common.priorityLabel[item.priority]}: ${line.count} ${line.title}`}>
      <div className="row inbox-line">
        <Pill tone={PRIORITY_TONE[item.priority]} className="inbox-priority">
          {common.priority[item.priority]}
        </Pill>
        <span className={cx('inbox-icon', icon.tone)} aria-hidden="true">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
            <path d={icon.d} />
          </svg>
        </span>
        <span className="inbox-count">{formatCount(line.count)}</span>
        <div className="col inbox-text">
          <span className="inbox-title">{line.title}</span>
          <span className="sm">{line.sub}</span>
        </div>
        <div className="row inbox-tools">{line.tools}</div>
      </div>
      {line.below}
    </li>
  );
}

function WeekStrip({ inbox }: { readonly inbox: Inbox }) {
  const w = inbox.week;
  return (
    <section className="card row week-strip" aria-label={m.week.title}>
      <div className="col week-head">
        <span className="lbl">{m.week.title}</span>
        <span className="sm">{m.week.from(`${formatWeekday(w.from)} ${formatDay(w.from)}`)}</span>
      </div>
      <div className="col week-num">
        <span className="week-value">{formatCount(w.stopped)}</span>
        <span className="sm">{m.week.stopped}</span>
      </div>
      <div className="col week-num">
        <span className="week-value">{formatCount(w.answered)}</span>
        <span className="sm">{m.week.answered}</span>
      </div>
      <div className="col week-num">
        <span className="week-value">{w.medianAnswerMs === null ? common.none : formatMinSec(w.medianAnswerMs)}</span>
        <span className="sm">{m.week.median}</span>
      </div>
      <div className="col week-num">
        <span className="week-value">{`${formatCount(w.inPolicy)} / ${formatCount(w.machines)}`}</span>
        <span className="sm">{w.machines === 1 ? m.week.inPolicyOne : m.week.inPolicy}</span>
      </div>
    </section>
  );
}

function AgentPill({ protection }: { readonly protection: Protection }) {
  if (protection === 'none') return <Pill tone="bad">{m.unprotected}</Pill>;
  if (protection === 'hook-only') return <Pill tone="warn">{common.protection['hook-only']}</Pill>;
  return <Pill tone="ok">{m.protected}</Pill>;
}

function YourAgents({ inbox }: { readonly inbox: Inbox }) {
  const to = usePath();
  const machine = inbox.agents[0]?.machine ?? '';
  return (
    <section className="card col" aria-labelledby="om-your-agents">
      <div className="row">
        <h2 className="h2" id="om-your-agents">
          {m.yourAgents(machine)}
        </h2>
        <Link className="push small strong" to={to('agents')}>
          {m.allAgents}
        </Link>
      </div>
      <ul className="plain-list col">
        {inbox.agents.map((a) => (
          <li key={`${a.machine}/${a.name}`} className="row list-row">
            <span className="grow">{a.name}</span>
            <AgentPill protection={a.protection} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function NoMachines() {
  const { mode } = useConsoleConfig();
  const info = useShellInfo();
  const to = usePath();
  const e = m.noMachines;
  const enrol = info.data?.enrolCommand ?? null;
  const guide = docsHref(useBrand().docsUrl, e.guidePage);
  return (
    <section className="card empty empty-hero" aria-labelledby="om-no-machines">
      <span className="state-icon info lg" aria-hidden="true">
        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
          <path d="M3 4h18v12H3zM8 20h8M12 16v4" />
        </svg>
      </span>
      <h2 className="empty-title lg" id="om-no-machines">
        {e.title}
      </h2>
      <p className="sub">{e.body}</p>
      {enrol !== null && <CommandBox label={e.enrol} lines={[{ command: enrol }]} className="empty-command" />}
      <div className="row">
        {mode === 'cloud' && (
          <Link className="btn2" to={to('members')}>
            {e.invite}
          </Link>
        )}
        {guide !== null && (
          <a className="btn" href={guide} target="_blank" rel="noreferrer">
            {e.guide}
          </a>
        )}
      </div>
      <p className="sm faint">
        {e.notInstalled} <span className="mono">{e.install}</span>
      </p>
    </section>
  );
}

export default function InboxPage() {
  const { mode, capabilities } = useConsoleConfig();
  const q = useInbox();
  const now = useNow(1000);
  const to = usePath();
  const [show, setShow] = useState<'all' | 'mine'>('all');
  const [setupHidden, setSetupHidden] = useState(false);
  const inbox = q.data;
  const personal = mode === 'local' || inbox?.workspace === 'personal';
  const items = inbox ? visible(inbox.items, capabilities.cases) : [];
  const shown = show === 'mine' ? items.filter((i) => i.mine) : items;
  const noMachines = inbox !== undefined && inbox.setup.machines === 0;
  // "Get set up" stays until a machine reported a decision and, in a team, someone joined.
  const settingUp = inbox !== undefined && (noMachines || inbox.setup.firstDecisionAt === null || (!personal && inbox.setup.joined === 0));
  const sub = !inbox ? '' : noMachines ? m.subEmpty : mode === 'local' ? m.subLocal(items.length) : personal ? m.subPersonal(items.length) : m.sub(items.length);
  const machine = inbox?.agents[0]?.machine ?? '';

  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={inbox ? sub : <span className="skel short" />}
        help={{ topic: m.help }}
        actions={
          <>
            {mode === 'cloud' && (
              <Link className="btn2" to={to('connect')}>
                {m.protect}
              </Link>
            )}
            {inbox && !personal && !noMachines && (
              <Chips
                label={m.filter}
                value={show}
                onChange={setShow}
                choices={[
                  { value: 'all', label: m.all(items.length) },
                  { value: 'mine', label: m.mine(items.filter((i) => i.mine).length) },
                ]}
              />
            )}
          </>
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <SkeletonBlock lines={2} />
          <SkeletonBlock lines={9} />
        </>
      )}
      {inbox && settingUp && !setupHidden && <SetupCard setup={inbox.setup} personal={personal} now={now} onHide={() => setSetupHidden(true)} />}
      {inbox && noMachines && <NoMachines />}
      {inbox && !noMachines && (
        <>
          <WeekStrip inbox={inbox} />
          <div className={cx('inbox-body', personal && 'with-aside')}>
            <div className="col inbox-main">
              <section className="card inbox-list" aria-label={m.list}>
                {shown.length === 0 ? (
                  <EmptyState
                    icon="shield"
                    tone="ok"
                    title={m.empty.title}
                    body={show === 'mine' && items.length > 0 ? m.empty.mine : personal ? m.empty.personal(machine || common.none) : m.empty.team(inbox.week.machines, inbox.bundle ? `${inbox.bundle.name} v${inbox.bundle.serial}` : null)}
                  />
                ) : (
                  <ul className="plain-list">
                    {shown.map((item) => (
                      <ItemRow key={item.id} item={item} personal={personal} now={now} />
                    ))}
                  </ul>
                )}
              </section>
              {mode === 'cloud' && personal && (
                <section className="card row invite-card">
                  <span className="sm grow">{m.invite}</span>
                  <Link className="btn2" to={to('members')}>
                    {m.inviteButton}
                  </Link>
                </section>
              )}
            </div>
            {personal && inbox.agents.length > 0 && (
              <div className="col inbox-aside">
                <YourAgents inbox={inbox} />
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
}
