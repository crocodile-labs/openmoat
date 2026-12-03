// One machine (Console-States, middle card): its state, and for a silent machine what
// that means and how to check delivery on it. In Cloud mode: e-mail its person (the
// host does it, through onAction) and revoke its token, after a confirming click.

import { useEffect, useRef, useState } from 'react';
import { Link, useParams } from 'react-router';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { CommandBox } from '../../components/CommandBox';
import { DefinitionList } from '../../components/DefinitionList';
import { Pill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useMachine, useRevokeMachine } from '../../data/hooks';
import type { MachineDetail } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatDuration, formatWhen } from '../../lib/format';
import { common } from '../../messages';
import { PROTECTION_TONE, STATUS_TONE, TeamCell } from './MachinesPage';
import { m } from './messages';

const d = m.detail;

function CloudActions({ detail }: { readonly detail: MachineDetail }) {
  const { capabilities, onAction } = useConsoleConfig();
  const revoke = useRevokeMachine();
  const [confirming, setConfirming] = useState(false);
  const yes = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (confirming) yes.current?.focus();
  }, [confirming]);
  const { machine, token } = detail;
  const canRevoke = capabilities.revokeMachines && token.valid && !revoke.isSuccess;
  return (
    <>
      {confirming && (
        <div className="bn bad" role="alertdialog" aria-label={d.revoke}>
          <span className="grow">{d.revokeQuestion(machine.name)}</span>
          <Button variant="secondary" onClick={() => setConfirming(false)}>
            {d.cancel}
          </Button>
          <Button
            ref={yes}
            variant="danger"
            onClick={() => {
              setConfirming(false);
              revoke.mutate(machine.id);
            }}
          >
            {d.revokeYes}
          </Button>
        </div>
      )}
      {revoke.isSuccess && (
        <Banner tone="ok" role="status">
          <span>{d.revoked(machine.name)}</span>
        </Banner>
      )}
      {revoke.isError && (
        <Banner tone="bad" role="alert">
          <span>{d.revokeFailed}</span>
        </Banner>
      )}
      <div className="row">
        {machine.person !== 'CI' && (
          <Button variant="secondary" onClick={() => onAction({ type: 'email-person', machine: machine.id, person: machine.person })}>
            {d.email(machine.person)}
          </Button>
        )}
        {canRevoke && (
          <Button variant="danger-outline" pending={revoke.isPending} disabled={confirming} onClick={() => setConfirming(true)}>
            {d.revoke}
          </Button>
        )}
      </div>
    </>
  );
}

export default function MachineDetailPage() {
  const { machineId = '' } = useParams();
  const { mode } = useConsoleConfig();
  const q = useMachine(machineId);
  const now = useNow(30_000);
  const to = usePath();
  const back = (
    <Link className="back" to={to('machines')}>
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
            <div className="bn info prose">{d.silentNote}</div>
            <p className="small">{d.check}</p>
            <CommandBox lines={d.commands.map((command) => ({ command }))} />
          </>
        )}
        {mode === 'cloud' && <CloudActions detail={q.data} />}
      </section>
    </div>
  );
}
