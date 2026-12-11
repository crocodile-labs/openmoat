// Inbox: home. What needs a person, highest risk first, for a team, a Personal
// workspace and the local console. Each kind has one place where it is handled; a held call is answered at
// its machine with `openmoat allow <call-id>` until the console can relay an answer
// (ADR-152 §7, `canRelay`). The local console turns every action into a command to copy.
// The items are a list on the left; the open one is drawn in full on the right.

import { createContext, useContext, useId, useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { useBrand, useProduct } from '../../brand';
import { AcceptNote } from '../../components/AcceptNote';
import { AnswerControls, canRelay } from '../../components/AnswerControls';
import { CmdBox, CmdInline, CmdText, IconTile, KpiStrip, LoadingRows, Panel, RowsCard, Seg, StateBlock, TopBarActions, QuietAction } from '../../components/Parts';
import type { PartTone } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useInbox, useShellInfo } from '../../data/hooks';
import type { Inbox, InboxCall, InboxItem, Protection } from '../../data/types';
import { hostHref, hostTemplateHref, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatCount, formatCountdown, formatDayTime, formatDuration, formatMinSec, formatDay, formatAgo, formatWeekday } from '../../lib/format';
import { docsHref } from '../../lib/href';
import { inboxPriority, rankInbox } from '../../lib/priority';
import { allowCommand, hexPrefix, keyed, serverLabel } from '../../lib/ids';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import type { IconName } from '../../shell/icons';
import { SetupCard } from './SetupCard';
import { m } from './messages';

const it = m.item;

const KIND_ICON: Record<InboxItem['kind'], IconName> = {
  approvals: 'approvals',
  'mcp-new': 'mcp',
  'mcp-changed': 'mcp',
  'rollout-drift': 'rollout',
  drift: 'lock',
  silent: 'fleet',
  outdated: 'machine',
  unprotected: 'agents',
  case: 'case',
  'join-request': 'userplus',
  'four-eyes': 'shield',
  enrolled: 'machine',
};

/** Two names, or the first two and how many more. */
function names(list: readonly string[]): string {
  if (list.length <= 2) return list.length === 2 ? it.and(list[0] ?? '', list[1] ?? '') : (list[0] ?? '');
  return `${list.slice(0, 4).join(', ')}${list.length > 4 ? ` +${list.length - 4}` : ''}`;
}

/** Whether a row shows here: a Cloud page's row only with its capability. */
function visible(item: InboxItem, c: { readonly cases: boolean; readonly rolloutLinks: boolean }, local: boolean): boolean {
  if (item.kind === 'case') return c.cases;
  if (item.kind === 'rollout-drift') return c.rolloutLinks;
  if (local) return item.kind !== 'join-request' && item.kind !== 'four-eyes' && item.kind !== 'mcp-new' && item.kind !== 'silent';
  return true;
}

function priorityTone(item: InboxItem): PartTone {
  return inboxPriority(item) === 'p1' ? 'review' : 'grey';
}

/**
 * Where an item is drawn: as a row of the list on the left (its title, one line and its
 * priority; a click opens it), or as the open item on the right (the same title, the
 * details and its one place or fix).
 */
interface ItemView {
  readonly mode: 'list' | 'detail';
  readonly open: string | null;
  readonly onOpen: (id: string) => void;
  readonly detailId: string;
}
const View = createContext<ItemView>({ mode: 'detail', open: null, onOpen: () => undefined, detailId: '' });

function Row({ item, title, meta, action, sub, status }: { readonly item: InboxItem; readonly title: ReactNode; readonly meta: ReactNode; readonly action?: ReactNode; readonly sub?: ReactNode; readonly status?: ReactNode }) {
  const view = useContext(View);
  const priority = inboxPriority(item);
  const pill = (
    <Pill tone={priorityTone(item) === 'review' ? 'warn' : 'grey'}>
      <span aria-label={common.priorityLabel[priority]}>{common.priority[priority]}</span>
    </Pill>
  );
  if (view.mode === 'list') {
    const open = view.open === item.id;
    return (
      <li>
        <button type="button" className="inbox-li" aria-current={open ? 'true' : undefined} aria-controls={view.detailId} onClick={() => view.onOpen(item.id)}>
          <span className="inbox-li-icon" aria-hidden="true">
            <Icon name={KIND_ICON[item.kind]} size={16} />
          </span>
          <span className="inbox-li-text">
            <span className="row-title">
              <span className="trunc">{title}</span>
              {pill}
            </span>
            <span className="meta trunc">{meta}</span>
          </span>
        </button>
      </li>
    );
  }
  return (
    <section className="card inbox-detail" id={view.detailId} aria-labelledby={`${view.detailId}-title`}>
      <div className="row g8">
        {status}
        {pill}
      </div>
      <div className="row g12">
        <IconTile icon={KIND_ICON[item.kind]} />
        <h2 className="title-lg m0" id={`${view.detailId}-title`}>
          {title}
        </h2>
      </div>
      <p className="sub m0">{meta}</p>
      {sub}
      {action !== undefined && <div className="row g8 inbox-actions">{action}</div>}
    </section>
  );
}

/**
 * One held call: where, which agent, its rule and keyed hash, how long it waits, and how
 * to answer it: Approve and Decline where the console relays an answer for this call,
 * otherwise the command to run at its machine. Nothing else answers it.
 */
function HeldCall({ call, now, answer, local = false }: { readonly call: InboxCall; readonly now: number; readonly answer: boolean; readonly local?: boolean }) {
  const { capabilities } = useConsoleConfig();
  const c = it.call;
  return (
    <div className="held-call">
      <div className="row g8">
        <Pill tone="warn">{it.waiting}</Pill>
        {!local && <span className="meta num review-text push">{it.left(formatCountdown(call.expiresAt - now))}</span>}
      </div>
      <dl className="kv held-kv">
        <dt>{c.machine}</dt>
        <dd>{it.machinePerson(call.machine, call.person)}</dd>
        <dt>{c.agent}</dt>
        <dd>{call.agent}</dd>
        <dt>{c.rule}</dt>
        <dd className="mono">{call.rule}</dd>
        <dt>{c.call}</dt>
        <dd className="mono">{keyed('cmd', call.call)}</dd>
      </dl>
      {answer &&
        (canRelay(capabilities.answerApprovals, call) ? (
          <AnswerControls compact now={now} target={{ id: call.id, digest: call.digest, machine: call.machine, person: call.person, expiresAt: call.expiresAt }} />
        ) : (
          <div className="row g8 wrap">
            <span className="meta">{it.answerOn(call.machine)}</span>
            <CmdInline command={allowCommand(call.id)} />
          </div>
        ))}
    </div>
  );
}

function TeamRow({ item, now }: { readonly item: InboxItem; readonly now: number }) {
  const to = usePath();
  const p = useProduct();
  const { links } = useConsoleConfig();
  const a = m.action;
  switch (item.kind) {
    case 'approvals':
      return (
        <Row
          item={item}
          title={it.approvals(item.calls.length)}
          meta={it.approvalsSub}
          action={
            <Link className="btn" to={to('approvals')}>
              {a.openApprovals}
            </Link>
          }
          sub={
            <>
              {item.calls.map((c) => (
                <HeldCall key={c.id} call={c} now={now} answer />
              ))}
              {!item.calls.every((c) => c.relay === true) && <p className="meta m0 mt6">{it.relayNote}</p>}
            </>
          }
        />
      );
    case 'mcp-new':
      return (
        <Row item={item} title={it.mcpNew(1)} meta={it.mcpNewSub(serverLabel(item.server), item.person, item.machine, item.agent, item.tools)} action={<Link className="btn2" to={to('mcp')}>{a.review}</Link>} />
      );
    case 'mcp-changed':
      return (
        <Row
          item={item}
          title={it.mcpChanged(1)}
          meta={it.mcpChangedSub(serverLabel(item.server), keyed('tool', item.tool, 4), hexPrefix(item.pinned), hexPrefix(item.seen), item.holding)}
          action={<Link className="btn2" to={to('mcp?tab=changes')}>{a.compare}</Link>}
        />
      );
    case 'join-request': {
      const href = hostHref(links.joinRequests);
      return <Row item={item} title={it.join(item.person)} meta={it.joinSub(item.email, item.domain, formatAgo(item.at, now))} action={href === null ? undefined : <Link className="btn2" to={href}>{a.answer}</Link>} />;
    }
    case 'rollout-drift':
      return (
        <Row
          item={item}
          title={it.rollout(item.machines.length)}
          meta={it.rolloutSub(item.bundle, item.serial, names(item.machines), item.machines.length)}
          action={<Link className="btn2" to={to('policy-rollout')}>{a.seeDrift}</Link>}
        />
      );
    case 'drift':
      return (
        <Row
          item={item}
          title={it.drift(item.machines.length)}
          meta={it.driftSub(names(item.machines))}
          action={
            <>
              <CmdInline command={m.commands.accept} />
              <CmdInline command={m.commands.teamUpdate} />
            </>
          }
        />
      );
    case 'unprotected':
      return (
        <Row
          item={item}
          title={it.unprotected(item.agents.length)}
          meta={it.unprotectedSub(names(item.agents.map((x) => `${x.agent} on ${x.machine}`)), p)}
          action={<Link className="btn2" to={to('agents')}>{a.seeAgents}</Link>}
        />
      );
    case 'silent':
      return (
        <Row
          item={item}
          title={it.silent(item.machines.length)}
          meta={it.silentSub(names(item.machines.map((x) => (x.person === 'CI' ? x.name : `${x.name} (${x.person})`))), formatDayTime(item.since))}
          action={<Link className="btn2" to={to('fleet')}>{a.seeMachines}</Link>}
        />
      );
    case 'four-eyes': {
      // The change itself when the host can link one; the list otherwise.
      const href = hostTemplateHref(links.pendingChange, item.changeId) ?? hostHref(links.pendingChanges);
      return <Row item={item} title={it.fourEyes(item.by, item.change)} meta={it.fourEyesSub(formatDuration(item.expiresAt - now))} action={href === null ? undefined : <Link className="btn2" to={href}>{a.reviewChange}</Link>} />;
    }
    case 'outdated':
      return <Row item={item} title={it.outdated(item.machines.length, p)} meta={it.outdatedSub(item.from, item.to, names(item.machines))} action={<CmdInline command={m.commands.upgrade} />} />;
    case 'enrolled':
      return <Row item={item} title={it.enrolled(item.machine)} meta={it.enrolledSub(formatAgo(item.enrolledAt, now))} sub={<CmdBox lines={[m.commands.accept]} />} />;
    case 'case':
      return (
        <Row
          item={item}
          title={it.case(1)}
          meta={it.caseSub(item.caseId, item.rule, item.machine, item.assignee, formatDuration(now - item.openedAt))}
          action={<Link className="btn2" to={to(`cases/${encodeURIComponent(item.caseId)}`)}>{a.openCase}</Link>}
        />
      );
  }
}

/** Personal and local: one person, so a held call is always answered at the machine. */
function PersonalRow({ item, now, local }: { readonly item: InboxItem; readonly now: number; readonly local: boolean }) {
  const to = usePath();
  const p = useProduct();
  const { capabilities } = useConsoleConfig();
  const cmd = (command: string, extra?: ReactNode) =>
    local ? (
      <>
        {extra}
        <div className="cmd-col">
          <CmdBox lines={[command]} />
        </div>
      </>
    ) : (
      <>
        {extra}
        <CmdInline command={command} />
      </>
    );
  switch (item.kind) {
    case 'approvals': {
      const first = item.calls[0];
      // The calls' details; the answer is the row's own action (the first call's command).
      const calls = (answer: boolean) => item.calls.map((c) => <HeldCall key={c.id} call={c} now={now} answer={answer} local={local} />);
      const meta = first === undefined ? '' :`${local ? it.approvalsLocal(first.agent) : `${first.agent} on ${first.machine}`} · ${first.rule} · ${keyed('cmd', first.call)}${local ? '' : ` · ${it.left(formatCountdown(first.expiresAt - now))}`}`;
      if (!local && first !== undefined && canRelay(capabilities.answerApprovals, first)) {
        return <Row item={item} title={it.approvalsPersonal(item.calls.length)} meta={meta} sub={calls(true)} action={<Link className="btn" to={to('approvals')}>{m.action.openApprovals}</Link>} />;
      }
      return (
        <Row
          item={item}
          title={local ? it.approvals(item.calls.length) : it.approvalsPersonal(item.calls.length)}
          meta={meta}
          sub={calls(false)}
          action={cmd(allowCommand(first?.id), local ? <Link className="meta nowrap" to={to('approvals')}>{m.action.approvals}</Link> : <span className="meta">{it.answerOn(first?.machine ?? '')}</span>)}
        />
      );
    }
    case 'mcp-changed':
      return local ? (
        <Row item={item} title={it.mcpChangedLocal} meta={it.mcpChangedLocalSub(serverLabel(item.server))} action={cmd(m.commands.mcpAccept)} />
      ) : (
        <Row
          item={item}
          title={it.mcpChanged(1)}
          meta={it.mcpChangedSub(serverLabel(item.server), keyed('tool', item.tool, 4), hexPrefix(item.pinned), hexPrefix(item.seen))}
          action={<Link className="btn2" to={to('mcp?tab=changes')}>{m.action.compare}</Link>}
        />
      );
    case 'drift':
      return <Row item={item} title={local ? it.driftLocal : it.drift(item.machines.length)} meta={local ? it.driftLocalSub : it.driftSub(names(item.machines))} action={cmd(m.commands.accept)} />;
    case 'unprotected':
      return <Row item={item} title={it.unprotected(item.agents.length)} meta={it.unprotectedSub(names(item.agents.map((x) => (local ? x.agent : `${x.agent} on ${x.machine}`))), p)} action={cmd(m.commands.init)} />;
    case 'outdated':
      return <Row item={item} title={it.outdated(item.machines.length, p)} meta={it.outdatedSub(item.from, item.to, names(item.machines))} action={cmd(m.commands.upgrade)} />;
    default:
      return <TeamRow item={item} now={now} />;
  }
}

function WeekStrip({ inbox }: { readonly inbox: Inbox }) {
  const w = inbox.week;
  const cells: { value: string; label: string }[] = [
    { value: formatCount(w.stopped), label: m.week.stopped },
    { value: formatCount(w.answered), label: m.week.answered },
    { value: w.medianAnswerMs === null ? common.none : formatMinSec(w.medianAnswerMs), label: m.week.median },
    { value: `${formatCount(w.inPolicy)} / ${formatCount(w.machines)}`, label: w.machines === 1 ? m.week.inPolicyOne : m.week.inPolicy },
  ];
  // The estimate shows only when an Admin turned it on; the four above are measured.
  if (w.hoursSaved !== undefined && w.hoursSaved !== null) cells.push({ value: m.week.hours(w.hoursSaved), label: m.week.hoursSaved });
  return (
    <KpiStrip
      label={m.week.title}
      valueFirst
      cells={cells}
      head={
        <>
          {/* the label and the dates, each on one line */}
          <h2 className="lbl m0 nowrap">
            {m.week.title}
          </h2>
          <span className="meta push nowrap">{m.week.from(`${formatWeekday(w.from)} ${formatDay(w.from)}`)}</span>
        </>
      }
    />
  );
}

function ProtectionPill({ protection }: { readonly protection: Protection }) {
  return protection === 'none' ? <Pill tone="bad">{m.unprotected}</Pill> : <Pill tone="ok">{m.protected}</Pill>;
}

function YourAgents({ inbox, local }: { readonly inbox: Inbox; readonly local: boolean }) {
  const to = usePath();
  const machine = inbox.agents[0]?.machine ?? '';
  const aside = (
    <Link className="meta" to={to('agents')}>
      {m.allAgents}
    </Link>
  );
  if (local) {
    return (
      <Panel title={m.yourAgents(machine)} aside={aside} flush>
        <table className="tbl dense">
          <caption className="sr-only">{m.yourAgents(machine)}</caption>
          <thead>
            <tr>
              <th scope="col">{m.agentCols.agent}</th>
              <th scope="col">{m.agentCols.protection}</th>
              <th scope="col">
                <span className="sr-only">{m.agentCols.state}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {inbox.agents.map((a) => (
              <tr key={`${a.machine}/${a.name}`}>
                <td>{a.name}</td>
                <td>{common.protection[a.protection]}</td>
                <td>{a.protection === 'none' ? <Pill tone="warn">{m.unprotected}</Pill> : <Pill tone="ok">{m.protected}</Pill>}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
    );
  }
  return (
    <RowsCard label={m.yourAgents(machine)} title={m.yourAgents(machine)} aside={aside}>
      {inbox.agents.map((a) => (
        <li key={`${a.machine}/${a.name}`} className="compact">
          <span className="faint">
            <Icon name="agents" size={16} />
          </span>
          <span className="grow">{a.name}</span>
          <ProtectionPill protection={a.protection} />
        </li>
      ))}
    </RowsCard>
  );
}

/** "No machines yet": the enrol commands, the install command, the guide and an invite. */
function NoMachines({ enrol, invite }: { readonly enrol: string | null; readonly invite: string | null }) {
  const p = useProduct();
  const e = m.noMachines;
  const guide = docsHref(useBrand().docsUrl, e.guidePage);
  return (
    <section className="card" aria-labelledby="om-no-machines">
      <div className="col g12">
        <div className="row g10">
          <IconTile icon="machine" />
          <h2 className="st" id="om-no-machines">
            {e.title}
          </h2>
        </div>
        <p className="m0">{e.body(p)}</p>
        {/* The accept line is a step of its own: say why before it is pasted. */}
        {enrol !== null && <AcceptNote className="meta m0" />}
        {enrol !== null && <CmdBox label={e.enrol} lines={[enrol, m.commands.accept]} />}
        <div className="col g6">
          <span className="row-title">{e.notInstalled(p)}</span>
          <CmdBox label={e.installLabel} lines={[e.install]} />
        </div>
        <div className="row g16">
          {guide !== null && (
            <a href={guide} target="_blank" rel="noreferrer">
              {e.guide}
            </a>
          )}
          {invite !== null && <Link to={invite}>{e.invite}</Link>}
        </div>
      </div>
    </section>
  );
}

/** "Recent decisions" before the first one: where they will appear, and how to watch them live. */
function RecentDecisionsEmpty() {
  const r = m.recent;
  return (
    <Panel title={r.title}>
      <p className="sub">{r.none}</p>
      <p className="meta m0">
        {r.watchBefore}
        <CmdText>{r.watch}</CmdText>
        {r.watchAfter}
      </p>
    </Panel>
  );
}

export default function InboxPage() {
  const { mode, capabilities, links } = useConsoleConfig();
  const q = useInbox();
  const now = useNow(1000);
  const to = usePath();
  const info = useShellInfo();
  const [show, setShow] = useState<'all' | 'mine'>('all');
  const [picked, setPicked] = useState<string | null>(null);
  const detailId = useId();
  const inbox = q.data;
  const enrol = info.data?.enrolCommand ?? null;
  const local = mode === 'local';
  const personal = local || inbox?.workspace === 'personal';
  const items = inbox ? rankInbox(inbox.items.filter((i) => visible(i, capabilities, local))) : [];
  const shown = show === 'mine' ? items.filter((i) => i.mine) : items;
  const noMachines = inbox !== undefined && inbox.setup.machines === 0;
  // "Get set up" stays until a machine reported a decision and, in a team, someone joined.
  const settingUp = !local && inbox !== undefined && (noMachines || inbox.setup.firstDecisionAt === null || (!personal && inbox.setup.joined === 0));
  const sub = !inbox ? '' : noMachines ? m.subEmpty : local ? m.subLocal(items.length) : personal ? m.subPersonal(items.length) : m.sub(items.length);
  const machine = inbox?.agents[0]?.machine ?? '';
  const invite = mode === 'cloud' ? hostHref(links.invite) : null;
  const inviteTeammates = mode === 'cloud' ? (invite ?? to('members')) : null;

  // The open item: the one picked, or the first (highest risk) while none is.
  const openItem = shown.find((i) => i.id === picked) ?? shown[0];
  const draw = (item: InboxItem) => (personal ? <PersonalRow key={item.id} item={item} now={now} local={local} /> : <TeamRow key={item.id} item={item} now={now} />);
  const list = (
    <section className="inbox-split" aria-label={local ? m.listLocal : personal ? m.listPersonal : m.list}>
      {shown.length === 0 || openItem === undefined ? (
        <div className="card inbox-empty">
          <StateBlock
            icon="check"
            tone="allow"
            title={m.empty.title}
            body={show === 'mine' && items.length > 0 ? m.empty.mine : personal ? m.empty.personal(machine || common.none) : m.empty.team(inbox?.week.machines ?? 0, inbox?.bundle ? `${inbox.bundle.name} v${inbox.bundle.serial}` : null)}
          />
        </div>
      ) : (
        <>
          <View.Provider value={{ mode: 'list', open: openItem.id, onOpen: setPicked, detailId }}>
            <ul className="inbox-list" aria-label={m.items}>
              {shown.map(draw)}
            </ul>
          </View.Provider>
          <View.Provider value={{ mode: 'detail', open: openItem.id, onOpen: setPicked, detailId }}>{draw(openItem)}</View.Provider>
        </>
      )}
    </section>
  );

  return (
    <div className="page">
      {mode === 'cloud' && !noMachines && (
        <TopBarActions>
          <QuietAction icon="shield" to={to('connect')}>
            {m.protect}
          </QuietAction>
        </TopBarActions>
      )}
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{inbox ? sub : <span className="skel short" />}</p>
        </div>
        {noMachines && mode === 'cloud' && (
          <Link className="btn" to={to('connect')}>
            <Icon name="shield" size={16} />
            {m.protect}
          </Link>
        )}
        {inbox && !personal && !noMachines && (
          <Seg
            label={m.filter}
            value={show}
            onChange={setShow}
            choices={[
              { value: 'all', label: m.all, count: items.length },
              { value: 'mine', label: m.mine, count: items.filter((i) => i.mine).length },
            ]}
          />
        )}
      </div>
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="card flush">
          <LoadingRows rows={5} />
        </div>
      )}
      {inbox && noMachines && (
        <>
          <div className="split side-400">
            <div className="split-main">
              <NoMachines enrol={enrol} invite={inviteTeammates} />
            </div>
            <div className="split-side">
              {!local && <SetupCard setup={inbox.setup} personal={personal} now={now} enrol={enrol} />}
              <RecentDecisionsEmpty />
            </div>
          </div>
          {personal && invite !== null && (
            <section className="card row g12" aria-label={m.inviteTeam}>
              <span className="accent-text row">
                <Icon name="users" size={18} />
              </span>
              <span className="grow">{m.invite}</span>
              <Link className="btn2" to={invite}>
                {m.inviteTeam}
              </Link>
            </section>
          )}
        </>
      )}
      {inbox && settingUp && !noMachines && <SetupCard setup={inbox.setup} personal={personal} now={now} enrol={enrol} />}
      {inbox && !noMachines && (
        <>
          {!local && <WeekStrip inbox={inbox} />}
          {list}
          {personal && !local && (
            <div className="inbox-below">
              {inbox.agents.length > 0 && <YourAgents inbox={inbox} local={false} />}
                {mode === 'cloud' && (
                  <section className="card">
                    <p className="m0">{m.invite}</p>
                    {invite !== null && (
                      <div className="mt12">
                        <Link className="btn2" to={invite}>
                          <Icon name="userplus" size={16} />
                          {m.inviteButton}
                        </Link>
                      </div>
                    )}
                  </section>
                )}
            </div>
          )}
          {local && inbox.agents.length > 0 && <YourAgents inbox={inbox} local />}
        </>
      )}
    </div>
  );
}
