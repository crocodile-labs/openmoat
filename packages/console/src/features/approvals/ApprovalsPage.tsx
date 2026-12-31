// Approvals: answer a held call with its full context. The console
// relays an answer only where the relay is on and the call's machine takes it (ADR-152
// §7, PLANNED, `canRelay`), with a second confirming click; every other call shows its
// machine's own command for exactly that call, `openmoat allow <call-id>`. A deny never
// waits, so it is never here.

import { useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { AnswerControls, canRelay } from '../../components/AnswerControls';
import { Callout, CmdBox, Kv, LoadingRows, Panel, Person, QuietAction, Seg, StateBlock, TopBarActions } from '../../components/Parts';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useApprovals } from '../../data/hooks';
import type { AnsweredApproval, Approval } from '../../data/types';
import { hostHref, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatCountdown, formatHm } from '../../lib/format';
import { allowCommand, callCode, keyed } from '../../lib/ids';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { m } from './messages';

type View = 'waiting' | 'answered' | 'expired';

function ListItem({ a, on, now, onPick }: { readonly a: Approval; readonly on: boolean; readonly now: number; readonly onPick: () => void }) {
  const { capabilities } = useConsoleConfig();
  const relay = canRelay(capabilities.answerApprovals, a);
  // The call's code, as `openmoat allow <call-id>` takes it at the machine.
  const code = relay ? null : callCode(a.id);
  return (
    <li>
      <button type="button" className="approval-item" aria-current={on || undefined} onClick={onPick}>
        <span className="row">
          <span className="mono strong">{a.rules[0] ?? common.none}</span>
          <span className="grow" />
          <span className="meta num review-text">{formatCountdown(a.expiresAt - now)}</span>
        </span>
        <span className="meta">{`${a.machine} · ${a.agent}`}</span>
        <span className="row g6">
          <span className="meta grow">{a.person}</span>
          {code !== null && (
            <span className="mono meta" title={allowCommand(a.id)}>
              {code}
            </span>
          )}
          {relay ? <Pill tone="info">{m.relay}</Pill> : <Pill tone="grey">{m.atMachine}</Pill>}
        </span>
      </button>
    </li>
  );
}

function Channels({ telegram }: { readonly telegram: number }) {
  const { mode, capabilities, links } = useConsoleConfig();
  const c = m.channels;
  const local = mode === 'local';
  const slack = hostHref(links.slack);
  const rows: [ReactNode, ReactNode][] = local
    ? [
        [c.terminalLocal, <Pill key="t" tone="ok">{c.on}</Pill>],
        [c.telegram, <span key="g" className="meta">{c.telegramLocal}</span>],
        [c.console, <span key="c" className="meta">{c.readOnly}</span>],
      ]
    : [
        [c.terminal, <span key="t" className="meta">{c.on}</span>],
        [c.agent, <span key="a" className="meta">{c.on}</span>],
        [c.telegram, <span key="g" className="meta">{telegram > 0 ? c.onMachines(telegram) : c.notConnected}</span>],
        [c.console, <span key="c" className="meta">{c.whenSupported}</span>],
        [
          slack === null ? c.slack : <Link key="l" to={slack}>{c.slack}</Link>,
          <span key="s" className="meta">{capabilities.slack ? c.connected : c.notConnected}</span>,
        ],
      ];
  return (
    <Panel title={c.title}>
      <Kv keyWidth={local ? 120 : 170} rows={rows} />
    </Panel>
  );
}

/** The detail of one held call, with how it is answered. */
function Detail({ a, now }: { readonly a: Approval; readonly now: number }) {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const p = useProduct();
  const to = usePath();
  const local = mode === 'local';
  const ctx = a.context;
  const rule = a.rules[0] ?? common.none;
  const call = ctx?.call ? keyed('cmd', ctx.call) : keyed('cmd', a.digest);
  const session = ctx?.session ? keyed('sess', ctx.session, 4) : null;
  const relay = canRelay(capabilities.answerApprovals, a);
  // "Decline and open case": the case opens once the decline is accepted, and not for a plain one.
  const caseAfter = useRef(false);
  const sessionLink = ctx?.session ? to(`sessions/${ctx.session}`) : null;
  return (
    <section className="card panel-pad" aria-labelledby={`om-held-${a.id}`}>
      <div className="row">
        <VerdictPill verdict="review" />
        <span className="mono strong">{rule}</span>
        <span className="grow" />
        <span className="meta row g4 review-text">
          <Icon name="clock" size={14} />
          <span className="num">{m.left(formatCountdown(a.expiresAt - now))}</span>
        </span>
      </div>
      <h2 className="st title-dialog mt8 mb8" id={`om-held-${a.id}`}>
        {m.headline(a.agent, a.machine)}
      </h2>
      <Kv
        rows={[
          ...(local ? [] : ([[m.kv.who, <Person key="w" name={a.person} {...(ctx?.group ? { sub: m.kv.group(ctx.group) } : {})} />]] as const)),
          [m.kv.machine, m.kv.machineLine(a.machine, ctx?.os ?? null, ctx?.openmoatVersion ?? null, p)],
          [m.kv.agent, m.kv.session(a.agent, session ?? common.none, ctx?.sessionCalls ?? null)],
          [
            m.kv.rule,
            <>
              <span className="mono">{rule}</span>
              {ctx?.bundle ? m.kv.bundle(ctx.bundle.name, ctx.bundle.serial) : ''}
            </>,
          ],
          [
            m.kv.call,
            <>
              <span className="mono">{call}</span> <span className="meta">{local ? m.kv.toolKind(common.toolKind[a.toolKind]) : m.kv.keyedHash}</span>
            </>,
          ],
        ]}
      />
      {a.text !== null ? (
        <div className="mt16">
          <div className="row mb8">
            <span className="lbl">{m.fullText}</span>
            <span className="meta">{m.fullTextShared(a.machine)}</span>
          </div>
          <pre className="diff-box pre-wrap">
            {a.text.text}
          </pre>
          {a.text.cut && <p className="meta">{m.textCut}</p>}
          {a.text.redacted && <p className="meta">{m.textRedacted}</p>}
        </div>
      ) : (
        <p className="meta note-8">{local ? m.noText : m.noTextCloud}</p>
      )}
      {!local && (
        <div className="row g16 stretch mt16">
          <div className="card grow">
            <span className="lbl">{m.check.title}</span>
            <ul className="small check-list">
              {relay && <li>{m.check.remote(rule)}</li>}
              <li>{m.check.bound(call)}</li>
              <li>{m.check.recheck}</li>
            </ul>
          </div>
          <div className="card approval-side">
            <span className="lbl">{m.history.title}</span>
            {!ctx?.history ? (
              <p className="meta">{m.history.unknown}</p>
            ) : ctx.history.approved + ctx.history.declined === 0 ? (
              <p className="meta">{m.history.none}</p>
            ) : (
              <div className="row g16 mt6">
                <span>
                  <b className="num">{ctx.history.approved}</b> <span className="meta">{m.history.approved}</span>
                </span>
                <span>
                  <b className="num">{ctx.history.declined}</b> <span className="meta">{m.history.declined}</span>
                </span>
              </div>
            )}
          </div>
        </div>
      )}
      {local ? (
        <div className="col answer-local">
          <span className="strong">{m.fallback.local}</span>
          <CmdBox lines={[allowCommand(a.id)]} />
          <span className="meta">{m.fallback.localNote}</span>
        </div>
      ) : a.own === true ? (
        <div className="mt16">
          <Callout icon="lock">{m.own}</Callout>
        </div>
      ) : relay ? (
        <div className="mt16">
          <AnswerControls
            target={{ id: a.id, digest: a.digest, machine: a.machine, person: a.person, expiresAt: a.expiresAt }}
            now={now}
            shortcuts
            onAsk={() => {
              caseAfter.current = false;
            }}
            onDeclined={() => {
              if (caseAfter.current) onAction({ type: 'open-case', from: { approval: a.id } });
            }}
            extra={
              capabilities.openCases
                ? (ask: (choice: 'approve' | 'decline') => void, busy: boolean) => (
                    <button
                      type="button"
                      className="btn2 quiet"
                      disabled={busy}
                      onClick={() => {
                        ask('decline');
                        caseAfter.current = true;
                      }}
                    >
                      {m.declineAndCase}
                    </button>
                  )
                : undefined
            }
            note={<p className="meta m0">{m.keys}</p>}
          />
        </div>
      ) : (
        <div className="answer-at-machine">
          <h3 className="st title-sm">{m.fallback.title(a.machine)}</h3>
          <p className="sub sub-2">{m.fallback.body(a.machine, a.agent)}</p>
          <CmdBox lines={[allowCommand(a.id)]} />
          <div className="row mt14">
            {sessionLink !== null && (
              <Link className="btn2" to={sessionLink}>
                {m.openSession}
              </Link>
            )}
            {capabilities.openCases && (
              <button type="button" className="btn2" onClick={() => onAction({ type: 'open-case', from: { approval: a.id } })}>
                {m.openCase}
              </button>
            )}
            <span className="grow" />
            <span className="meta">{m.fallback.declining}</span>
          </div>
        </div>
      )}
    </section>
  );
}

function AnsweredList({ items, expiredOnly }: { readonly items: readonly AnsweredApproval[]; readonly expiredOnly: boolean }) {
  const shown = items.filter((x) => (expiredOnly ? x.outcome === 'expired' : x.outcome !== 'expired'));
  if (shown.length === 0) return <p className="meta m0 pad-row">{m.empty.answered}</p>;
  return (
    <ul className="rows">
      {shown.map((x) => (
        <li key={x.id} className="mid">
          <span className="meta num">{formatHm(x.at)}</span>
          <span className="grow trunc mono small">{x.text ?? common.toolKind[x.toolKind]}</span>
          <Pill tone={x.outcome === 'approved' ? 'ok' : 'grey'}>{m.answered[x.outcome]}</Pill>
          {x.outcome !== 'expired' && <span className="meta">{m.answered.by(x.by, m.answered.channel[x.channel])}</span>}
        </li>
      ))}
    </ul>
  );
}

export default function ApprovalsPage() {
  const { mode, capabilities } = useConsoleConfig();
  const q = useApprovals();
  const now = useNow(1000);
  const to = usePath();
  const [view, setView] = useState<View>('waiting');
  const [picked, setPicked] = useState<string | null>(null);
  const page = q.data;
  const local = mode === 'local';
  const waiting = page?.waiting ?? [];
  const total = Math.max(page?.waitingTotal ?? 0, waiting.length);
  const current = waiting.find((a) => a.id === picked) ?? waiting[0];

  const empty = (
    <div className="card flush">
      <StateBlock icon="approvals" title={m.empty.title} body={local ? m.empty.bodyLocal : m.empty.body} />
    </div>
  );

  const header = (
    <div className="page-top">
      <div className="col grow">
        <h1 className="h1">{m.title}</h1>
        <p className="sub">{m.sub}</p>
      </div>
    </div>
  );
  const settings = !local && capabilities.approvalSettings && (
    <TopBarActions>
      <QuietAction icon="settings" to={to('approvals/settings')}>
        {m.settingsAction}
      </QuietAction>
    </TopBarActions>
  );

  if (q.isError) {
    return (
      <div className="page">
        {header}
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  }
  if (!page) {
    return (
      <div className="page">
        {settings}
        {header}
        <div className="card flush">
          <LoadingRows rows={4} />
        </div>
      </div>
    );
  }

  if (local) {
    return (
      <div className="page">
        {header}
        <div>
          <Seg
            label={m.list}
            value={view}
            onChange={setView}
            choices={[
              { value: 'waiting', label: m.waiting, count: total },
              { value: 'answered', label: m.answeredToday },
              { value: 'expired', label: m.expired },
            ]}
          />
        </div>
        {view === 'waiting' ? (waiting.length === 0 ? empty : waiting.map((a) => <Detail key={a.id} a={a} now={now} />)) : (
          <div className="card flush">
            {view === 'expired' && page.expired > 0 && (
              <div className="pad16">
                <Callout icon="clock">{m.expiredNote(page.expired)}</Callout>
              </div>
            )}
            <AnsweredList items={page.answered} expiredOnly={view === 'expired'} />
          </div>
        )}
        <Channels telegram={page.telegramMachines} />
      </div>
    );
  }

  return (
    <div className="page">
      {settings}
      {header}
      <div className="split">
        <div className="split-side">
          {/* No heading beside the tabs: it repeated "Waiting" and wrapped in the 320px
              column. The count sits in the tab, as the Inbox's All and Mine do. */}
          <section className="card flush" aria-label={m.heldCalls}>
            <div className="card-head">
              <Seg
                label={m.list}
                value={view === 'expired' ? 'answered' : view}
                onChange={setView}
                choices={[
                  { value: 'waiting', label: m.waiting, count: total },
                  { value: 'answered', label: m.answeredToday },
                ]}
              />
            </div>
            {view === 'waiting' ? (
              waiting.length === 0 ? (
                <p className="meta m0 pad-row">
                  {m.empty.title}
                </p>
              ) : (
                <>
                  {total > waiting.length && <p className="meta m0 pad-row">{m.showing(waiting.length, total)}</p>}
                  <ul className="plain-list approval-list">
                    {waiting.map((a) => (
                      <ListItem key={a.id} a={a} now={now} on={a.id === current?.id} onPick={() => setPicked(a.id)} />
                    ))}
                  </ul>
                </>
              )
            ) : (
              <>
                {page.expired > 0 && (
                  <div className="pad12">
                    <Callout icon="clock">{m.expiredNote(page.expired)}</Callout>
                  </div>
                )}
                <AnsweredList items={page.answered} expiredOnly={false} />
              </>
            )}
          </section>
          <Channels telegram={page.telegramMachines} />
        </div>
        <div className="split-main">
          {current === undefined ? empty : <Detail key={current.id} a={current} now={now} />}
          <p className="meta">{m.denyNote}</p>
        </div>
      </div>
    </div>
  );
}
