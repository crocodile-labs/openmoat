// A machine's protection (F-5-18): the agents' OS sandbox, sandboxed start (confine),
// strict mode, managed hooks, the proxy service, decoys, the second-factor gate and the
// Windows agent account. Each "off" shows the one command that turns it on, run on the
// machine; the console runs nothing. A row the machine did not report reads "not
// reported by this machine" (Cloud) or "not recorded on this machine" (local), never off.

import type { ReactNode } from 'react';
import { CmdInline, LoadingRows, Panel, RowsCard } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { errorKind } from '../../data/ConsoleData';
import { useMachineProtection } from '../../data/hooks';
import type { MachineProtection, ProxyState, Switch } from '../../data/types';
import { useConsoleConfig } from '../../lib/config';
import { parts } from '../../messages';
import { MachineHead, MachineNotFound, MachineTabs, useMachinePage } from './MachineDetailPage';
import { m } from './messages';

const t = m.protection;
const PROXY_TONE: Record<ProxyState | 'not-installed', 'ok' | 'grey' | 'warn' | 'bad'> = { running: 'ok', stopped: 'grey', 'drift-blocked': 'warn', crashlooping: 'bad', 'not-installed': 'grey' };

interface Line {
  readonly key: string;
  readonly name: string;
  readonly state: Switch;
  readonly on: string;
  readonly off: string;
  /** The command that turns it on; only shown while it is off. */
  readonly command: string | null;
}

/** The rows of the page, in the board's order. */
export function protectionLines(p: MachineProtection): readonly Line[] {
  const sandbox: Switch = p.sandbox === null ? null : p.sandbox.on.length > 0 ? 'on' : 'off';
  return [
    { key: 'sandbox', name: t.sandbox, state: sandbox, on: t.sandboxOn(p.sandbox?.on.join(' and ') ?? ''), off: t.sandboxOff, command: null },
    { key: 'start', name: t.start, state: p.sandboxedStart, on: '', off: t.startOff, command: t.commands.start },
    { key: 'strict', name: t.strict, state: p.strict, on: '', off: t.strictOff, command: t.commands.strict },
    { key: 'managed', name: t.managed, state: p.managedHooks, on: '', off: t.managedOff, command: t.commands.managed },
    {
      key: 'proxy',
      name: t.proxy,
      state: p.proxy === null ? null : p.proxy.state === 'not-installed' ? 'off' : 'on',
      on: p.proxy === null ? '' : t.proxyLine(t.states[p.proxy.state], p.proxy.caTrusted),
      off: t.states['not-installed'],
      command: t.commands.proxy,
    },
    { key: 'decoys', name: t.decoys, state: p.decoys, on: t.decoysOn, off: '', command: t.commands.decoys },
    { key: 'gate', name: t.gate, state: p.gate, on: '', off: t.gateOff, command: t.commands.gate },
    { key: 'account', name: t.account, state: p.agentAccount, on: '', off: '', command: t.commands.account },
  ];
}

function StatePill({ state }: { readonly state: Switch }) {
  if (state === 'on') return <Pill tone="ok">{t.on}</Pill>;
  if (state === 'off') return <Pill tone="grey">{t.off}</Pill>;
  return <Pill tone="grey">{t.na}</Pill>;
}

function Row({ line, notReported, os }: { readonly line: Line; readonly notReported: string; readonly os: string | null }) {
  let sub: ReactNode;
  if (line.state === null) sub = notReported;
  else if (line.state === 'not-applicable') sub = t.accountNa(os);
  else sub = line.state === 'on' ? line.on : line.off;
  return (
    <li className="tall">
      <span className="row-main">
        <span className="strong">{line.name}</span>
        <span className="meta">{sub}</span>
      </span>
      {line.state === 'off' && line.command !== null && <CmdInline command={line.command} />}
      {line.state !== null && <StatePill state={line.state} />}
    </li>
  );
}

export default function ProtectionPage() {
  const { mode } = useConsoleConfig();
  const { id, q: machine } = useMachinePage();
  const q = useMachineProtection(id);
  const local = mode === 'local';
  const nr = local ? parts.notRecorded : parts.notReportedMachine;
  if (machine.isError) {
    return <div className="page">{errorKind(machine.error) === 'not-found' ? <MachineNotFound /> : <ErrorState error={machine.error} onRetry={() => void machine.refetch()} />}</div>;
  }
  const name = machine.data?.machine.name ?? id;
  return (
    <div className="page">
      {machine.data ? <MachineHead detail={machine.data} /> : <h1 className="h1">{name}</h1>}
      <MachineTabs id={id} current="protection" />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !q.data ? (
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      ) : (
        <div className="split">
          <div className="split-main">
            <RowsCard label={t.title(name)}>
              {protectionLines(q.data).map((l) => (
                <Row key={l.key} line={l} notReported={nr} os={machine.data?.machine.os ?? null} />
              ))}
            </RowsCard>
            <p className="meta m0">{t.note}</p>
            {local && (
              <p className="meta m0">
                {t.localNote} <CmdInline command={t.statusCommand} />
              </p>
            )}
          </div>
          <div className="split-side">
            <Panel title={t.states.title}>
              <div className="row wrap">
                {(['running', 'stopped', 'drift-blocked', 'crashlooping'] as const).map((s) => (
                  <Pill key={s} tone={PROXY_TONE[s]}>
                    {t.states[s]}
                  </Pill>
                ))}
              </div>
              <p className="meta note-10">
                {t.statesNote} <CmdInline command={t.commands.proxy} />
              </p>
            </Panel>
          </div>
        </div>
      )}
    </div>
  );
}
