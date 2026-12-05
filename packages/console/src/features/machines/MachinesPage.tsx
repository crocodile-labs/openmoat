// Machines (F-5-10; local: this one machine): status, person, OS and kind (CI and server
// count as half a seat), protection, team policy, version. Revoking a token is Cloud only
// (`revokeMachines`), behind a confirming dialog; the machine keeps protecting.

import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { SearchBox } from '../../components/Filters';
import { Menu } from '../../components/Menu';
import { Callout, CmdInline, Dialog, KpiStrip, LoadingRows, Person, QuietAction, StateBlock, TopBarActions } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useMachines, useRevokeMachine } from '../../data/hooks';
import type { Machine, MachineStatus, Protection } from '../../data/types';
import { hostHref, useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo } from '../../lib/format';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { m } from './messages';

export const STATUS_TONE: Record<MachineStatus, Tone> = { reporting: 'ok', silent: 'info', 'lock-drift': 'bad', waiting: 'warn', revoked: 'grey' };
export const PROTECTION_TONE: Record<Protection, Tone> = { 'hook-and-os-sandbox': 'ok', 'openmoat-run': 'ok', 'hook-only': 'warn', none: 'bad' };
const PROTECTIONS: readonly Protection[] = ['hook-and-os-sandbox', 'openmoat-run', 'hook-only', 'none'];

export function TeamPill({ machine }: { readonly machine: Machine }) {
  if (machine.team === null) return <span className="meta">{m.notJoined}</span>;
  if (machine.team.behind > 0) return <Pill tone="warn">{m.behind(machine.team.serial - machine.team.behind)}</Pill>;
  return <Pill tone="ok">{m.team(machine.team.name, machine.team.serial)}</Pill>;
}

/** The confirming dialog before a token is revoked. */
export function RevokeDialog({ machine, onClose }: { readonly machine: Machine; readonly onClose: () => void }) {
  const { workspaceName } = useConsoleConfig();
  const revoke = useRevokeMachine();
  return (
    <Dialog
      title={m.revoke.title(machine.name)}
      onClose={onClose}
      actions={
        <>
          <Button variant="secondary" onClick={onClose} data-autofocus>
            {m.revoke.cancel}
          </Button>
          <Button variant="danger" pending={revoke.isPending} onClick={() => revoke.mutate(machine.id, { onSuccess: onClose })}>
            {m.revoke.yes}
          </Button>
        </>
      }
    >
      <p className="m0">{m.revoke.body(machine.name, workspaceName ?? '')}</p>
      <p className="meta note-8">{m.revoke.back(machine.person)}</p>
      {revoke.isError && (
        <div className="mt8">
          <Callout tone="deny" role="alert">
            {m.revoke.failed}
          </Callout>
        </div>
      )}
    </Dialog>
  );
}

export default function MachinesPage() {
  const { mode, capabilities, links } = useConsoleConfig();
  const can = useCan();
  const p = useProduct();
  const to = usePath();
  const navigate = useNavigate();
  const now = useNow(30_000);
  const [search, setSearch] = useState('');
  const [protection, setProtection] = useState<Protection | 'all'>('all');
  const [status, setStatus] = useState<MachineStatus | 'all'>('all');
  const [revoking, setRevoking] = useState<Machine | null>(null);
  const q = useMachines(search, protection);
  const page = q.data;
  const rows = page?.items.filter((x) => status === 'all' || x.status === status);
  const cloud = mode === 'cloud';
  const tokens = hostHref(links.machineTokens);
  const canRevoke = cloud && capabilities.revokeMachines && can('machines.manage');
  const c = page?.counts;
  const waiting = page?.items.filter((x) => x.status === 'waiting').length ?? 0;

  return (
    <div className="page">
      {cloud && tokens !== null && (
        <TopBarActions>
          <QuietAction icon="lock" to={tokens}>
            {m.tokens}
          </QuietAction>
        </TopBarActions>
      )}
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{cloud ? m.sub : m.subLocal}</p>
        </div>
        {cloud && (
          <Link className="btn" to={to('connect')}>
            <Icon name="shield" size={16} />
            {m.protect}
          </Link>
        )}
      </div>
      {c && cloud && (
        <KpiStrip
          label={m.title}
          cells={[
            { value: c.total, label: m.kpi.machines },
            { value: c.total - c.offPolicy, label: m.kpi.inPolicy, sub: m.kpi.drifted(c.offPolicy) },
            { value: c.silent, label: m.kpi.silent, sub: m.kpi.silentFoot },
            { value: waiting, label: m.kpi.waiting, sub: m.kpi.waitingFoot },
            { value: c.revoked, label: m.kpi.revoked, sub: m.kpi.revokedFoot },
          ]}
        />
      )}
      {cloud && (
        <div className="bar-tools">
          <SearchBox label={m.search} placeholder={m.search} value={search} onChange={setSearch} />
          <label className="sr-only" htmlFor="om-m-status">
            {m.filters.status}
          </label>
          <select id="om-m-status" className="select" value={status} onChange={(e) => setStatus(e.target.value as MachineStatus | 'all')}>
            <option value="all">{m.filters.statusAll}</option>
            {(Object.keys(m.status) as MachineStatus[]).map((s) => (
              <option key={s} value={s}>
                {m.status[s]}
              </option>
            ))}
          </select>
          <label className="sr-only" htmlFor="om-m-prot">
            {m.filters.protection}
          </label>
          <select id="om-m-prot" className="select" value={protection} onChange={(e) => setProtection(e.target.value as Protection | 'all')}>
            <option value="all">{m.filters.protectionAll}</option>
            {PROTECTIONS.map((x) => (
              <option key={x} value={x}>
                {common.protection[x]}
              </option>
            ))}
          </select>
          <span className="grow" />
          <span className="meta row g6">
            {m.offPolicy} <CmdInline command={m.inventoryCheck} />
          </span>
        </div>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : c?.total === 0 ? (
        <div className="card flush">
          <StateBlock icon="machine" title={m.empty.title} body={m.empty.body} action={cloud ? <Link to={to('connect')}>{m.protect}</Link> : undefined} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{m.cols.machine}</th>
                <th scope="col">{m.cols.person}</th>
                <th scope="col">{m.cols.os}</th>
                <th scope="col">{m.cols.agents}</th>
                <th scope="col">{m.cols.protection}</th>
                <th scope="col">{m.cols.team}</th>
                <th scope="col">{m.cols.version(p)}</th>
                <th scope="col">{m.cols.seen}</th>
                <th scope="col">{m.cols.status}</th>
                <th scope="col">
                  <span className="sr-only">{m.cols.actions}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 ? (
                <tr>
                  <td colSpan={10} className="empty-row">
                    {m.noMatch}
                  </td>
                </tr>
              ) : (
                rows.map((x) => (
                  <tr key={x.id}>
                    <td>
                      <Link className="cell-link strong" to={to(`machines/${encodeURIComponent(x.id)}`)}>
                        {x.name}
                      </Link>
                    </td>
                    <td>
                      <Person name={x.person} />
                    </td>
                    <td>
                      <span className="cell-stack">
                        {x.os}
                        <span className="meta">{m.kind[x.kind ?? 'workstation']}</span>
                      </span>
                    </td>
                    <td className="meta clip">{x.agents.length === 0 ? common.none : x.agents.map((a) => (a.unattended ? m.unattended(a.name) : a.name)).join(', ')}</td>
                    <td>
                      <Pill tone={PROTECTION_TONE[x.protection]}>{common.protection[x.protection]}</Pill>
                    </td>
                    <td>
                      <TeamPill machine={x} />
                    </td>
                    <td className="mono small">{x.version}</td>
                    <td className="meta nowrap">{x.status === 'waiting' ? common.none : formatAgo(x.lastReportAt, now)}</td>
                    <td>
                      <Pill tone={STATUS_TONE[x.status]}>{m.status[x.status]}</Pill>
                    </td>
                    <td>
                      <Menu
                        label={m.rowMenu(x.name)}
                        align="end"
                        buttonClassName="icon-btn sm"
                        button={<span aria-label={m.rowMenu(x.name)}>⋯</span>}
                        items={[
                          { key: 'open', label: m.menu.open, onSelect: () => navigate(to(`machines/${encodeURIComponent(x.id)}`)) },
                          { key: 'protection', label: m.menu.protection, onSelect: () => navigate(to(`machines/${encodeURIComponent(x.id)}/protection`)) },
                          { key: 'sessions', label: m.menu.sessions, onSelect: () => navigate(to('sessions')) },
                          ...(canRevoke && x.status !== 'revoked' ? [{ key: 'revoke', label: m.menu.revoke, onSelect: () => setRevoking(x) }] : []),
                        ]}
                      />
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
      {revoking !== null && <RevokeDialog machine={revoking} onClose={() => setRevoking(null)} />}
    </div>
  );
}
