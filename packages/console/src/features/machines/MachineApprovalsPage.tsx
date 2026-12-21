// Machine approvals (migration 0018): an optional team setting, off by default.
// A waiting machine is protected now (it enforces from its first call); approval only
// decides when it starts reporting. SSO, a verified domain and an enrol key are
// pre-approved. Cloud only (`machineApprovals`); the page needs `machines.manage`.

import { useState } from 'react';
import { Callout, Ident, LoadingRows, Panel, Person, StateBlock } from '../../components/Parts';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { Pill } from '../../components/Pill';
import { PlannedTag } from '../../components/Planned';
import { ErrorState } from '../../components/States';
import { conflictOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useDecideMachine, useMachineApprovals, useSetMachineApproval } from '../../data/hooks';
import type { MachineApprovals } from '../../data/types';
import { useConsoleConfig, useNow } from '../../lib/config';
import { m as all } from './messages';

const m = all.approvals;

function Setting({ page }: { readonly page: MachineApprovals }) {
  const set = useSetMachineApproval();
  const now = useNow(30_000);
  const conflict = conflictOf(set.error);
  const choose = (required: boolean, version = page.version): void => {
    if (required !== page.required || version !== page.version) set.mutate({ required, ifVersion: version, idempotencyKey: newIdempotencyKey() });
  };
  return (
    <Panel title={m.setting} aside={<span className="meta">{m.personalNever}</span>}>
      {conflict !== null && <ConflictNotice conflict={conflict} now={now} onReview={() => set.reset()} onKeepMine={() => choose(set.variables?.required ?? page.required, conflict.version ?? page.version)} pending={set.isPending} />}
      <div role="radiogroup" aria-label={m.setting} className="col g10">
        {([false, true] as const).map((on) => {
          const t = on ? m.on : m.off;
          const checked = page.required === on;
          return (
            <label key={String(on)} className={checked ? 'radio on top' : 'radio top'} aria-label={t.label}>
              <input type="radio" name="om-machine-approval" checked={checked} onChange={() => choose(on)} />
              <span className="col g0">
                <span className="strong">{t.label}</span>
                <span className="meta">
                  {t.sub}
                  {on && (
                    <>
                      {' '}
                      <span data-testid="enrol-key-basis">
                        {m.enrolKeyBasis} <PlannedTag />
                      </span>
                    </>
                  )}
                </span>
              </span>
            </label>
          );
        })}
      </div>
    </Panel>
  );
}

export default function MachineApprovalsPage() {
  const { workspaceName } = useConsoleConfig();
  const q = useMachineApprovals();
  const decide = useDecideMachine();
  const [done, setDone] = useState<{ name: string; decision: 'approve' | 'reject' } | null>(null);
  const [failed, setFailed] = useState<{ name: string; decision: 'approve' | 'reject' } | null>(null);
  const page = q.data;
  const send = (w: { readonly id: string; readonly name: string }, decision: 'approve' | 'reject'): void => {
    setFailed(null);
    decide.mutate({ id: w.id, decision }, { onSuccess: () => setDone({ name: w.name, decision }), onError: () => setFailed({ name: w.name, decision }) });
  };
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(workspaceName ?? '')}</p>
        </div>
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={5} />
        </div>
      ) : (
        <>
          <Setting page={page} />
          {done !== null && (
            <Callout tone={done.decision === 'approve' ? 'allow' : 'grey'} role="status">
              {done.decision === 'approve' ? m.approved(done.name) : m.rejected(done.name)}
            </Callout>
          )}
          {failed !== null && (
            <Callout tone="deny" role="alert">
              {m.failed(failed.name, failed.decision)}
            </Callout>
          )}
          {!page.required && page.waiting.length === 0 ? (
            <div className="card flush">
              <StateBlock icon="machine" title={m.offState.title} body={m.offState.body} />
            </div>
          ) : (
            <Panel title={m.waiting(page.waiting.length)} flush aside={<span className="meta">{m.enforcing(page.waiting.length)}</span>}>
              <table className="tbl">
                <caption className="sr-only">{m.caption}</caption>
                <thead>
                  <tr>
                    <th scope="col">{m.cols.name}</th>
                    <th scope="col">{m.cols.person}</th>
                    <th scope="col">{m.cols.os}</th>
                    <th scope="col">{m.cols.why}</th>
                    <th scope="col">{m.cols.protection}</th>
                    <th scope="col" className="row-act">
                      <span className="sr-only">{m.cols.actions}</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {page.waiting.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="empty-row">
                        {m.noneWaiting}
                      </td>
                    </tr>
                  ) : (
                    page.waiting.map((w, i) => (
                      <tr key={w.id}>
                        <td className="strong">
                          <Ident value={w.name} />
                        </td>
                        <td>
                          <Person name={w.person} />
                        </td>
                        <td className="nowrap">{w.os}</td>
                        <td>{m.why[w.reason]}</td>
                        <td>
                          <Pill tone="ok">{m.protectedNow}</Pill>
                        </td>
                        <td className="row-act">
                          <span className="row">
                            <Button
                              variant={i === 0 ? 'primary' : 'secondary'}
                              pending={decide.isPending && decide.variables?.id === w.id && decide.variables.decision === 'approve'}
                              onClick={() => send(w, 'approve')}
                            >
                              {m.approve}
                            </Button>
                            <Button
                              variant="secondary"
                              pending={decide.isPending && decide.variables?.id === w.id && decide.variables.decision === 'reject'}
                              onClick={() => send(w, 'reject')}
                            >
                              {m.reject}
                            </Button>
                          </span>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </Panel>
          )}
          {page.recent.length > 0 && (
            <Panel title={m.recent} flush>
              <table className="tbl dense">
                <caption className="sr-only">{m.recentCaption}</caption>
                <thead>
                  <tr>
                    <th scope="col">{m.cols.name}</th>
                    <th scope="col">{m.cols.person}</th>
                    <th scope="col">{m.cols.state}</th>
                    <th scope="col">{m.cols.how}</th>
                  </tr>
                </thead>
                <tbody>
                  {page.recent.map((r) => (
                    <tr key={r.id}>
                      <td>
                        <Ident value={r.name} />
                      </td>
                      <td>{r.person === null ? <span className="meta">{m.unknown}</span> : r.person.includes(' ') ? <Person name={r.person} /> : r.person}</td>
                      <td>
                        <Pill tone={r.outcome === 'rejected' ? 'grey' : 'ok'}>{m.outcome[r.outcome]}</Pill>
                      </td>
                      <td>
                        {r.how !== null ? m.how[r.how] : r.by !== null ? (r.outcome === 'rejected' ? m.by(r.by) : m.approvedBy(r.by)) : ''}
                        {/* Enrol keys are planned: a host that reports one still sees it tagged. */}
                        {r.how === 'enrol-key' && (
                          <>
                            {' '}
                            <PlannedTag />
                          </>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Panel>
          )}
        </>
      )}
    </div>
  );
}
