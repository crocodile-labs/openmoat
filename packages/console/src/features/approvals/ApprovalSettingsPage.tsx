// Approval settings (F-5-4, ADR-152 §7): who may answer held calls, the safeguards that
// always hold (never your own call; signed, one call, once; a deny is never relayed), the
// team's minimum of approvers, and what each machine allows (set on the machine, shown
// read-only). Cloud only, behind `approvalSettings`; the page needs `org.settings.manage`.

import { useState } from 'react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { Callout, LoadingRows, Seg, useTrail } from '../../components/Parts';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { ErrorState } from '../../components/States';
import { conflictOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useApprovalSettings, useReloadApprovalSettings, useSaveApprovalSettings } from '../../data/hooks';
import type { ApprovalSettings, ApproverRole } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { shell } from '../../shell/messages';
import { m as approvals } from './messages';

const m = approvals.settings;

function Check({ on, label, sub, locked = false, onToggle }: { readonly on: boolean; readonly label: string; readonly sub: ReactNode; readonly locked?: boolean; readonly onToggle?: () => void }) {
  return (
    <label className="row top g10">
      {locked ? (
        <span className="faint mt2" aria-hidden="true">
          <Icon name="lock" size={16} />
        </span>
      ) : null}
      <input type="checkbox" checked={on} disabled={locked || onToggle === undefined} onChange={onToggle} className={locked ? 'sr-only' : 'mt4'} />
      <span className="col g0">
        <span>{label}</span>
        <span className="meta">{sub}</span>
      </span>
    </label>
  );
}

function Section({ title, sub, children }: { readonly title: string; readonly sub: string; readonly children: ReactNode }) {
  return (
    <section className="settings-section" aria-label={title}>
      <h2 className="st">{title}</h2>
      <p className="sub sub-2">
        {sub}
      </p>
      {children}
    </section>
  );
}

function Form({ settings }: { readonly settings: ApprovalSettings }) {
  const { workspaceName, upgradeHref } = useConsoleConfig();
  const to = usePath();
  const now = useNow(30_000);
  const save = useSaveApprovalSettings();
  const [roles, setRoles] = useState<Record<ApproverRole, boolean>>(() => ({
    admin: settings.roles.find((r) => r.role === 'admin')?.on ?? false,
    approver: settings.roles.find((r) => r.role === 'approver')?.on ?? false,
  }));
  const [groups, setGroups] = useState(settings.groups?.on ?? false);
  const [min, setMin] = useState<'1' | '2'>(String(settings.minApprovers) as '1' | '2');
  const [key] = useState(newIdempotencyKey);
  const conflict = conflictOf(save.error);
  const reload = useReloadApprovalSettings();
  const submit = (): void => save.mutate({ input: { roles, groups, minApprovers: min === '2' ? 2 : 1 }, ifVersion: settings.version, idempotencyKey: key });
  return (
    <>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(workspaceName ?? '')}</p>
        </div>
        <Button pending={save.isPending} onClick={submit}>
          {m.save}
        </Button>
      </div>
      {save.isSuccess && (
        <Callout tone="allow" role="status">
          {m.saved}
        </Callout>
      )}
      {conflict !== null && (
        <ConflictNotice
          conflict={conflict}
          now={now}
          onReview={() => {
            save.reset();
            void reload();
          }}
          onKeepMine={() => save.mutate({ input: { roles, groups, minApprovers: min === '2' ? 2 : 1 }, ifVersion: conflict.version ?? settings.version, idempotencyKey: newIdempotencyKey() })}
          pending={save.isPending}
        />
      )}
      <div>
        <Section title={m.who.title} sub={m.who.sub}>
          <div className="col g10">
            {settings.roles.map((r) => (
              <Check key={r.role} on={roles[r.role]} label={m.role[r.role]} sub={r.people.join(', ') || common.none} onToggle={() => setRoles((x) => ({ ...x, [r.role]: !x[r.role] }))} />
            ))}
            {settings.groups === null ? (
              <Check
                on={false}
                label={m.groups}
                sub={
                  <>
                    {m.groupsPlan}{' '}
                    {upgradeHref !== null && <Link to={upgradeHref}>{m.compare}</Link>}
                  </>
                }
              />
            ) : (
              <Check on={groups} label={m.groups} sub="" onToggle={() => setGroups((g) => !g)} />
            )}
          </div>
        </Section>
        <Section title={m.always.title} sub={m.always.sub}>
          <div className="col g10">
            {m.never.map((n) => (
              <Check key={n.label} on locked label={n.label} sub={n.sub} />
            ))}
          </div>
        </Section>
        <Section title={m.count.title} sub={m.count.sub}>
          <div className="row g12">
            <Seg
              label={m.count.title}
              value={min}
              onChange={setMin}
              choices={[
                { value: '1', label: m.count.one },
                { value: '2', label: m.count.two },
              ]}
            />
            <span className="meta">{m.count.note}</span>
          </div>
        </Section>
        <Section title={m.machines.title} sub={m.machines.sub}>
          <div className="card flush">
            <table className="tbl dense">
              <caption className="sr-only">{m.caption}</caption>
              <thead>
                <tr>
                  <th scope="col">{m.cols.machine}</th>
                  <th scope="col">{m.cols.rules}</th>
                  <th scope="col">{m.cols.approvers}</th>
                  <th scope="col">{m.cols.set}</th>
                </tr>
              </thead>
              <tbody>
                {settings.machines.map((x) => (
                  <tr key={x.id}>
                    <td>
                      <Link className="cell-link strong" to={to(`machines/${encodeURIComponent(x.id)}`)}>
                        {x.machine}
                      </Link>
                    </td>
                    <td>{x.remoteRules.length === 0 ? <span className="meta">{m.none}</span> : <span className="mono small">{x.remoteRules.join(', ')}</span>}</td>
                    <td className="num">{x.approvers ?? common.none}</td>
                    <td>
                      <span className="meta">{m.onMachine}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Section>
      </div>
    </>
  );
}

export default function ApprovalSettingsPage() {
  const q = useApprovalSettings();
  const to = usePath();
  useTrail([{ text: shell.nav.approvals, to: to('approvals') }, { text: m.crumb }]);
  return (
    <div className="page doc">
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : q.data ? (
        <Form settings={q.data} />
      ) : (
        <>
          <div className="page-top">
            <h1 className="h1">{m.title}</h1>
          </div>
          <div className="card flush">
            <LoadingRows rows={5} />
          </div>
        </>
      )}
    </div>
  );
}
