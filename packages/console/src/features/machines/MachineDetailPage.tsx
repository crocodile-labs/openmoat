// One machine (local: `machines/local`): its agents and their protection, its
// policy, lock and bundle serial, its MCP servers, what it shares and with which key, and
// its last report. Revoking its token is Cloud only, in the last card, behind a
// confirming dialog. Its
// Protection tab is ProtectionPage.

import { useId, useState } from 'react';
import { Link, useParams } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { PlannedButton } from '../../components/Planned';
import { Callout, CmdBox, Kv, LoadingRows, Panel, StateBlock, TabsLine, useTrail } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { errorKind } from '../../data/ConsoleData';
import { useInventory, useMachine } from '../../data/hooks';
import type { Machine, MachineDetail } from '../../data/types';
import { useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo, formatDay } from '../../lib/format';
import { serverLabel } from '../../lib/ids';
import { common, parts } from '../../messages';
import { shell } from '../../shell/messages';
import { LATEST_RELEASE } from '../../lib/release';
import { Icon } from '../../shell/icons';
import { MachineStatusCell, PROTECTION_TONE, RevokeDialog } from './MachinesPage';
import { m } from './messages';

const d = m.detail;

/** The tabs of a machine's pages (Overview · Protection · MCP servers · Sessions). */
export function MachineTabs({ id, current }: { readonly id: string; readonly current: 'overview' | 'protection' }) {
  const to = usePath();
  const base = `machines/${encodeURIComponent(id)}`;
  return (
    <TabsLine
      label={d.tabs}
      current={current}
      items={[
        { id: 'overview', label: d.tab.overview, to: to(base) },
        { id: 'protection', label: d.tab.protection, to: to(`${base}/protection`) },
        { id: 'mcp', label: d.tab.mcp, to: to('mcp') },
        { id: 'sessions', label: d.tab.sessions, to: to('sessions') },
      ]}
    />
  );
}

/** The header of a machine's pages: its mark, its name, its status and line, and Sessions. */
export function MachineHead({ detail }: { readonly detail: MachineDetail }) {
  const p = useProduct();
  const to = usePath();
  const now = useNow(30_000);
  const x = detail.machine;
  const latest = x.version === LATEST_RELEASE ? null : LATEST_RELEASE;
  return (
    <div className="page-top machine-head">
      <span className="head-mark" aria-hidden="true">
        <Icon name="machine" size={22} />
      </span>
      <div className="col grow">
        <h1 className="h1">{x.name}</h1>
        <div className="row g10 wrap">
          <MachineStatusCell machine={x} now={now} />
          <p className="sub m0">{d.sub(x.person, x.os, m.kind[x.kind ?? 'workstation'], p, x.version, latest, formatAgo(x.lastReportAt, now))}</p>
        </div>
      </div>
      <Link className="btn2" to={to('sessions')}>
        {d.sessions}
      </Link>
    </div>
  );
}

/** Revoking the token, last on the page: what it does, and the button (or Planned). */
function RevokeCard({ onRevoke, planned }: { readonly onRevoke?: () => void; readonly planned: boolean }) {
  const { workspaceName } = useConsoleConfig();
  const id = useId();
  return (
    <section className="card row g16 revoke-card" aria-labelledby={id}>
      <div className="col grow g4">
        <h2 className="st" id={id}>
          {d.revokeTitle}
        </h2>
        <p className="sub m0">{d.revokeBody(workspaceName ?? '')}</p>
      </div>
      {onRevoke !== undefined ? (
        <Button variant="danger-outline" onClick={onRevoke}>
          {d.revoke}
        </Button>
      ) : (
        planned && <PlannedButton label={d.revoke} variant="danger-outline" />
      )}
    </section>
  );
}

/** A machine's page frame: the trail, loading, not found and errors. */
export function useMachinePage(): { readonly id: string; readonly q: ReturnType<typeof useMachine> } {
  const { machineId = '' } = useParams();
  const q = useMachine(machineId);
  const to = usePath();
  useTrail([{ text: shell.nav.machines, to: to('machines') }, { text: q.data?.machine.name ?? machineId }]);
  return { id: machineId, q };
}

export function MachineNotFound() {
  const { workspaceName } = useConsoleConfig();
  const to = usePath();
  return (
    <div className="card flush">
      <StateBlock icon="search" title={d.notFound.title(workspaceName ?? '')} body={d.notFound.body} action={<Link to={to('machines')}>{d.notFound.all}</Link>} />
    </div>
  );
}

function Agents({ machine }: { readonly machine: Machine }) {
  const inv = useInventory();
  const rows = inv.data?.items.filter((r) => r.machine === machine.name);
  return (
    <Panel title={d.agents} flush>
      {!rows ? (
        <LoadingRows rows={2} />
      ) : (
        <table className="tbl dense">
          <caption className="sr-only">{d.agents}</caption>
          <thead>
            <tr>
              <th scope="col">{d.agentCols.agent}</th>
              <th scope="col">{d.agentCols.protection}</th>
              <th scope="col" className="n">{d.agentCols.score}</th>
              <th scope="col">{d.agentCols.hook}</th>
              <th scope="col" className="n">{d.agentCols.other}</th>
              <th scope="col" className="n">{d.agentCols.mcp}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.id}>
                <td className="strong">{r.version === null ? r.agent : `${r.agent} ${r.version}`}</td>
                <td>
                  <Pill tone={PROTECTION_TONE[r.protection]}>{common.protection[r.protection]}</Pill>
                </td>
                <td className="n">{r.score ?? common.none}</td>
                <td>
                  <Pill tone={r.hook === 'pinned' ? 'ok' : r.hook === 'missing' ? 'bad' : 'warn'}>{common.hook[r.hook]}</Pill>
                </td>
                <td className="n">{r.otherHooks}</td>
                <td className="n">{r.mcp.servers}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Panel>
  );
}

function Overview({ detail }: { readonly detail: MachineDetail }) {
  const to = usePath();
  const now = useNow(30_000);
  const x = detail.machine;
  const pol = detail.policy;
  const sh = detail.shares;
  return (
    <div className="split side-400">
      <div className="split-main">
        <Agents machine={x} />
        {detail.mcp !== undefined && (
          <Panel title={d.mcp} flush aside={<Link className="meta" to={to('mcp')}>{d.governance}</Link>}>
            <table className="tbl dense">
              <caption className="sr-only">{d.mcp}</caption>
              <thead>
                <tr>
                  <th scope="col">{d.mcpCols.server}</th>
                  <th scope="col">{d.mcpCols.pin}</th>
                  <th scope="col" className="n">{d.mcpCols.tools}</th>
                  <th scope="col">{d.mcpCols.state}</th>
                </tr>
              </thead>
              <tbody>
                {detail.mcp.map((s) => (
                  <tr key={s.server.id}>
                    <td className="mono small strong">{serverLabel(s.server)}</td>
                    <td className="mono small">{s.pin === null ? <span className="meta">{d.builtIn}</span> : `${s.pin.slice(0, 13)}…`}</td>
                    <td className="n">{s.tools ?? common.none}</td>
                    <td>{s.changed > 0 ? <Pill tone="warn">{d.changed(s.changed)}</Pill> : <Pill tone="ok">{d.matches}</Pill>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Panel>
        )}
        {x.status === 'silent' && (
          <Panel title={d.check}>
            <Callout tone="info">{d.silentNote}</Callout>
            <div className="mt12">
              <CmdBox lines={d.commands} />
            </div>
          </Panel>
        )}
      </div>
      <div className="split-side">
        <Panel title={d.policy}>
          <Kv
            rows={[
              [d.teamPolicy, pol?.bundle ? <>{`${pol.bundle.name} v${pol.bundle.serial}`} <Pill tone={pol.bundle.accepted ? 'ok' : 'warn'}>{pol.bundle.accepted ? d.accepted : d.pending}</Pill></> : common.none],
              [d.serial, pol?.bundle ? d.serialLine(pol.bundle.serial, pol.bundle.keyHint) : common.none],
              [d.lock, pol?.lock === undefined || pol.lock === null ? <span className="meta">{parts.notReportedMachine}</span> : <Pill tone={pol.lock === 'matches' ? 'ok' : 'bad'}>{pol.lock === 'matches' ? d.lockMatches : d.lockDrift}</Pill>],
              [d.machinePolicy, pol?.localAllows === undefined || pol.localAllows === null ? common.none : d.localAllows(pol.localAllows)],
            ]}
          />
        </Panel>
        <Panel title={d.shares}>
          <Kv
            rows={[
              [d.fullText, sh === undefined ? <Pill tone={x.fullText ? 'info' : 'grey'}>{x.fullText ? d.on : d.off}</Pill> : sh.fullText ? <><Pill tone="info">{d.on}</Pill> <span className="meta">{d.fullTextOn}</span></> : <Pill tone="grey">{d.off}</Pill>],
              ...(sh === undefined ? [] : ([[d.groups, sh.groups.join(' · ')], [d.usage, sh.usage ? d.on : <span key="u" className="meta">{d.usageOff}</span>]] as const)),
              ...(detail.keyMode === undefined || detail.keyMode === null ? [] : ([[d.keyMode, d.keys[detail.keyMode]]] as const)),
              [d.lastReport, d.lastReportLine(formatAgo(x.lastReportAt, now), detail.token.hint)],
            ]}
          />
        </Panel>
      </div>
    </div>
  );
}

export default function MachineDetailPage() {
  const { mode, capabilities } = useConsoleConfig();
  const can = useCan();
  const { id, q } = useMachinePage();
  const [revoking, setRevoking] = useState(false);
  const detail = q.data;
  if (q.isError) {
    return <div className="page">{errorKind(q.error) === 'not-found' ? <MachineNotFound /> : <ErrorState error={q.error} onRetry={() => void q.refetch()} />}</div>;
  }
  if (!detail) {
    return (
      <div className="page">
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      </div>
    );
  }
  const canRevoke = mode === 'cloud' && capabilities.revokeMachines && can('machines.manage') && detail.token.valid;
  // The host turned revoking off: the button stays, disabled and tagged Planned.
  const revokePlanned = mode === 'cloud' && !capabilities.revokeMachines && can('machines.manage') && detail.token.valid;
  const revoked = detail.revoked ?? null;
  return (
    <div className="page">
      <MachineHead detail={detail} />
      <MachineTabs id={id} current="overview" />
      {revoked !== null && (
        <Callout icon="lock">{d.revoked(revoked.by, formatDay(revoked.at))}</Callout>
      )}
      <Overview detail={detail} />
      {(canRevoke || revokePlanned) && <RevokeCard planned={revokePlanned} {...(canRevoke ? { onRevoke: () => setRevoking(true) } : {})} />}
      {revoking && <RevokeDialog machine={detail.machine} onClose={() => setRevoking(false)} />}
    </div>
  );
}
