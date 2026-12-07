// Machines (F-5-10; local: this one machine): status, person, OS and kind (CI and server
// count as half a seat), protection, team policy, version. Revoking a token is Cloud only
// (`revokeMachines`), behind a confirming dialog; the machine keeps protecting.

import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { FilterSelect, SearchBox, plainOptions } from '../../components/Filters';
import { Menu } from '../../components/Menu';
import { Callout, CmdInline, CmdText, Dialog, Ident, KpiStrip, LoadingRows, Person, QuietAction, StateBlock, TopBarActions, identProps } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { distinct, filterMachines } from '../../data/filters';
import { useMachines, useRevokeMachine, useShellInfo } from '../../data/hooks';
import type { Machine, MachineKind, MachineStatus, Protection } from '../../data/types';
import { hostHref, useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { useUrlFilters } from '../../lib/urlState';
import { formatAgo, formatWhen } from '../../lib/format';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { m } from './messages';

export const STATUS_TONE: Record<MachineStatus, Tone> = { reporting: 'ok', silent: 'info', 'lock-drift': 'bad', waiting: 'warn', enrolled: 'warn', revoked: 'grey' };
export const PROTECTION_TONE: Record<Protection, Tone> = { 'hook-and-os-sandbox': 'ok', 'openmoat-run': 'ok', 'hook-only': 'warn', none: 'bad' };
const PROTECTIONS: readonly Protection[] = ['hook-and-os-sandbox', 'openmoat-run', 'hook-only', 'none'];
const STATUSES: readonly MachineStatus[] = ['reporting', 'silent', 'lock-drift', 'waiting', 'enrolled', 'revoked'];
const KINDS: readonly MachineKind[] = ['workstation', 'ci', 'server'];

/** The page's filters in the address (`?status=silent&kind=ci&os=macOS%2015`). */
const FILTERS = {
  search: { key: 'q', fallback: '' as string },
  status: { key: 'status', fallback: 'all' as MachineStatus | 'all', allowed: ['all', ...STATUSES] },
  kind: { key: 'kind', fallback: 'all' as MachineKind | 'all', allowed: ['all', ...KINDS] },
  os: { key: 'os', fallback: 'all' as string },
  protection: { key: 'protection', fallback: 'all' as Protection | 'all', allowed: ['all', ...PROTECTIONS] },
} as const;

export function TeamPill({ machine }: { readonly machine: Machine }) {
  if (machine.team === null) return <span className="meta">{m.notJoined}</span>;
  if (machine.team.behind > 0) return <Pill tone="warn">{m.behind(machine.team.serial - machine.team.behind)}</Pill>;
  return <Pill tone="ok">{m.team(machine.team.name, machine.team.serial)}</Pill>;
}

/** The workspace's enrol command, one line: the host's, or its form with a placeholder. */
function enrolLine(enrol: string | null): string {
  const first = enrol?.split('\n')[0]?.trim() ?? '';
  return first.startsWith('openmoat cloud enrol') ? first : m.revoke.enrolFallback;
}

/**
 * A machine's status; a revoked one says who revoked its token and when, where the host
 * says (F-11-5: "Token revoked · by Lena W. · 14:32").
 */
export function MachineStatusCell({ machine, now }: { readonly machine: Machine; readonly now: number }) {
  const r = machine.status === 'revoked' ? (machine.revoked ?? null) : null;
  if (r === null) return <Pill tone={STATUS_TONE[machine.status]}>{m.status[machine.status]}</Pill>;
  return (
    <span className="cell-stack">
      <Pill tone={STATUS_TONE.revoked}>{m.tokenRevoked}</Pill>
      <span className="meta nowrap">{m.revokedBy(r.by, formatWhen(r.at, now))}</span>
    </span>
  );
}

/** The confirming dialog before a token is revoked. */
export function RevokeDialog({ machine, onClose }: { readonly machine: Machine; readonly onClose: () => void }) {
  const { workspaceName } = useConsoleConfig();
  const revoke = useRevokeMachine();
  const enrol = useShellInfo().data?.enrolCommand ?? null;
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
      <p className="meta note-8">
        {m.revoke.backStart(machine.person)} <CmdText>{m.revoke.leave}</CmdText>
        {m.revoke.then} <CmdText>{enrolLine(enrol)}</CmdText>.
      </p>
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

/** F-3-5: every machine enrolled and none reporting yet: what happens next for each. */
function Enrolling({ machines, now }: { readonly machines: readonly Machine[]; readonly now: number }) {
  const { capabilities } = useConsoleConfig();
  const can = useCan();
  const to = usePath();
  const e = m.enrolling;
  const approvals = capabilities.machineApprovals && can('machines.manage');
  return (
    <div className="card flush">
      <table className="tbl">
        <caption className="sr-only">{m.caption}</caption>
        <thead>
          <tr>
            <th scope="col">{m.cols.machine}</th>
            <th scope="col">{m.cols.person}</th>
            <th scope="col">{m.cols.status}</th>
            <th scope="col">{e.next}</th>
          </tr>
        </thead>
        <tbody>
          {machines.map((x) => (
            <tr key={x.id}>
              <td>
                <span className="row g8">
                  <span className="faint row">
                    <Icon name="machine" size={16} />
                  </span>
                  <Ident value={x.name} className="row-title" />
                </span>
              </td>
              <td>{x.person}</td>
              <td>
                <Pill tone={x.status === 'enrolled' ? 'warn' : 'grey'}>{m.status[x.status]}</Pill>
              </td>
              <td className="sm-quiet">
                {x.status === 'enrolled' ? (
                  <>
                    {e.enrolled(formatAgo(x.lastReportAt, now), x.name)}
                    <CmdText>{m.acceptCommand}</CmdText>
                    {e.enrolledAfter}
                  </>
                ) : (
                  <>
                    {e.waiting}
                    {approvals && (
                      <>
                        {' '}
                        <Link to={to('machine-approvals')}>{e.approvals}</Link>
                      </>
                    )}
                  </>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function MachinesPage() {
  const { mode, capabilities, links } = useConsoleConfig();
  const can = useCan();
  const p = useProduct();
  const to = usePath();
  const navigate = useNavigate();
  const now = useNow(30_000);
  const [f, setF] = useUrlFilters(FILTERS);
  const [revoking, setRevoking] = useState<Machine | null>(null);
  const filter = { search: f.search, protection: f.protection, status: f.status, kind: f.kind, os: f.os };
  const q = useMachines(filter);
  const page = q.data;
  // The page applies every filter again, for an implementation that does not know one.
  const rows = page ? filterMachines(page.items, filter) : undefined;
  const osChoices = page?.facets?.os ?? distinct((page?.items ?? []).map((x) => x.os));
  const cloud = mode === 'cloud';
  const tokens = hostHref(links.machineTokens);
  const canRevoke = cloud && capabilities.revokeMachines && can('machines.manage');
  const c = page?.counts;
  const waiting = page?.items.filter((x) => x.status === 'waiting').length ?? 0;
  const unfiltered = f.search === '' && f.status === 'all' && f.kind === 'all' && f.os === 'all' && f.protection === 'all';
  // F-3-5: machines enrolled, none reporting yet: each row says what happens next.
  const enrolling = cloud && unfiltered && page !== undefined && page.items.length > 0 && page.items.every((x) => x.status === 'enrolled' || x.status === 'waiting');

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
          <p className="sub">{enrolling ? m.enrolling.sub(page.items.length) : cloud ? m.sub : m.subLocal}</p>
        </div>
        {cloud && (
          <Link className="btn" to={to('connect')}>
            <Icon name="shield" size={16} />
            {m.protect}
          </Link>
        )}
      </div>
      {c && cloud && !enrolling && (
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
      {cloud && !enrolling && (
        <div className="bar-tools">
          <SearchBox label={m.search} placeholder={m.search} value={f.search} onChange={(v) => setF({ search: v })} />
          <FilterSelect label={m.filters.status} allLabel={m.filters.statusAll} value={f.status} onChange={(v) => setF({ status: v })} options={STATUSES.map((s) => ({ value: s, label: m.status[s] }))} />
          <FilterSelect label={m.filters.kind} allLabel={m.filters.kindAll} value={f.kind} onChange={(v) => setF({ kind: v })} options={KINDS.map((k) => ({ value: k, label: m.kindFilter[k] }))} />
          <FilterSelect label={m.filters.os} allLabel={m.filters.osAll} value={f.os} onChange={(v) => setF({ os: v })} options={plainOptions(osChoices)} />
          <FilterSelect label={m.filters.protection} allLabel={m.filters.protectionAll} value={f.protection} onChange={(v) => setF({ protection: v })} options={PROTECTIONS.map((x) => ({ value: x, label: common.protection[x] }))} />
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
      ) : enrolling ? (
        <Enrolling machines={page.items} now={now} />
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
                <th scope="col" className="row-act">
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
                      <Link {...identProps(x.name, 'cell-link strong')} to={to(`machines/${encodeURIComponent(x.id)}`)}>
                        {x.name}
                      </Link>
                    </td>
                    <td>
                      <Person name={x.person} />
                    </td>
                    <td>
                      {/* the OS and its version on one line, the kind under it */}
                      <span className="cell-stack">
                        <span className="nowrap">{x.os}</span>
                        <span className="meta nowrap">{m.kind[x.kind ?? 'workstation']}</span>
                      </span>
                    </td>
                    {/* the agents wrap under each other as the board draws them, so the row fits the card */}
                    <td className="meta">{x.agents.length === 0 ? common.none : x.agents.map((a) => (a.unattended ? m.unattended(a.name) : a.name)).join(', ')}</td>
                    <td>
                      <Pill tone={PROTECTION_TONE[x.protection]}>{common.protection[x.protection]}</Pill>
                    </td>
                    <td>
                      <TeamPill machine={x} />
                    </td>
                    <td className="mono small">{x.version}</td>
                    <td className="meta nowrap">{x.status === 'waiting' ? common.none : formatAgo(x.lastReportAt, now)}</td>
                    <td>
                      <MachineStatusCell machine={x} now={now} />
                    </td>
                    <td className="row-act">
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
