// One machine (Console-States, middle card): its state, and for a silent machine what
// that means and how to check delivery on it.

import { Link, useParams } from 'react-router';
import type { ReactNode } from 'react';
import { CommandBox } from '../../components/CommandBox';
import { DefinitionList } from '../../components/DefinitionList';
import { Pill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useMachine } from '../../data/hooks';
import { useNow, usePath } from '../../lib/config';
import { formatDuration, formatWhen } from '../../lib/format';
import { common } from '../../messages';
import { PROTECTION_TONE, STATUS_TONE, TeamCell } from './MachinesPage';
import { m } from './messages';

/**
 * `actions`: what a host offers for this machine (Cloud: "E-mail Ravi", "Revoke token"),
 * rendered under the card. The console itself changes no machine.
 */
export default function MachineDetailPage({ actions }: { readonly actions?: ReactNode }) {
  const { machineId = '' } = useParams();
  const q = useMachine(machineId);
  const now = useNow(30_000);
  const to = usePath();
  const d = m.detail;
  const back = (
    <Link className="back-link" to={to('machines')}>
      {d.back}
    </Link>
  );
  if (q.isError) {
    return (
      <div className="page">
        {back}
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  }
  if (!q.data) {
    return (
      <div className="page">
        {back}
        <SkeletonBlock lines={8} className="state-card" />
      </div>
    );
  }
  const { machine, lastEventAt, lastInventoryAt, token } = q.data;
  const silent = machine.status === 'silent';
  return (
    <div className="page">
      {back}
      <section className="card state-card machine-card" aria-labelledby="om-machine">
        <p className="lbl">{d.crumb(machine.name)}</p>
        <div className="row">
          <h1 className="mono machine-name" id="om-machine" tabIndex={-1}>
            {machine.name}
          </h1>
          <Pill tone={STATUS_TONE[machine.status]}>{silent ? d.silentFor(formatDuration(now - machine.lastReportAt)) : m.status[machine.status]}</Pill>
        </div>
        <DefinitionList
          items={[
            { term: d.person, detail: machine.person },
            { term: d.os, detail: machine.os },
            { term: d.agents, detail: machine.agents.map((a) => a.name).join(', ') },
            { term: d.protection, detail: <Pill tone={PROTECTION_TONE[machine.protection]}>{common.protection[machine.protection]}</Pill> },
            { term: d.team, detail: <TeamCell machine={machine} /> },
            { term: d.version, detail: machine.version, mono: true },
            { term: d.lastEvent, detail: lastEventAt === null ? common.none : formatWhen(lastEventAt, now) },
            { term: d.lastInventory, detail: lastInventoryAt === null ? common.none : formatWhen(lastInventoryAt, now) },
            { term: d.token, detail: `${token.hint} · ${token.valid ? d.valid : d.revokedToken}`, mono: true },
          ]}
        />
        {silent && (
          <>
            <div className="bn info note">{d.silentNote}</div>
            <p className="small">{d.check}</p>
            <CommandBox lines={d.commands.map((command) => ({ command }))} />
          </>
        )}
        {actions}
      </section>
    </div>
  );
}
