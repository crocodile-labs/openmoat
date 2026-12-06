// Prompt checks (F-5-20, ADR-154): the stage per policy (off, monitor, enforce), the four
// rules (prompt-secret, prompt-private-key, prompt-card, prompt-personal-data), each review
// or deny, and the agents' prompt hooks. PLANNED: until a host reports `available`, the
// controls are shown and not editable, and counts stay empty. Counts are verdicts and
// rule ids only; the prompt never leaves the machine.

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { Callout, LoadingRows, Panel, RowsCard, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { PlannedButton } from '../../components/Planned';
import { ErrorState } from '../../components/States';
import { usePolicies, usePromptChecks } from '../../data/hooks';
import type { PromptCheckRule, PromptCheckStage } from '../../data/types';
import { useCan, useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { m } from './messages';

const DEFAULT_VERDICTS = Object.fromEntries(m.rules.map((r) => [r.id, r.verdict])) as Record<PromptCheckRule, 'review' | 'deny'>;

export default function PromptChecksPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const can = useCan();
  const to = usePath();
  const q = usePromptChecks();
  const s = q.data;
  const cloud = mode === 'cloud';
  // The team draft the stage and verdicts go into (F-5-20: "Add to draft v14").
  const drafting = cloud && capabilities.policyDrafts && can('policies.edit');
  const policies = usePolicies(drafting);
  const draft = policies.data?.draft ?? null;
  const bundle = policies.data?.bundle?.name ?? null;
  // Editable only where the host checks prompts and the person can change the draft;
  // while ADR-154 is planned the controls show what each will set.
  const editable = drafting && s?.status === 'available' && draft !== null;
  const [stage, setStage] = useState<PromptCheckStage | null>(null);
  const [verdicts, setVerdicts] = useState<Record<PromptCheckRule, 'review' | 'deny'>>(DEFAULT_VERDICTS);
  const [added, setAdded] = useState<number | null>(null);
  const shownStage: PromptCheckStage = stage ?? (s?.status === 'available' ? s.stage : 'off');
  const addToDraft = (): void => {
    if (draft === null) return;
    onAction({ type: 'prompt-checks-draft', serial: draft.serial, stage: shownStage, verdicts });
    setAdded(draft.serial);
  };
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
        <div className="row">
          <Link className="btn2" to={to('policies')}>
            {m.back}
          </Link>
          {drafting && draft !== null && s !== undefined && (editable ? <Button onClick={addToDraft}>{m.addToDraft(draft.serial)}</Button> : <PlannedButton label={m.addToDraft(draft.serial)} variant="primary" />)}
        </div>
      </div>
      {added !== null && (
        <Callout tone="allow" role="status">
          {m.added.before(added)} <span className="mono">{m.added.command}</span>.
          {capabilities.rolloutLinks && can('policies.publish') && (
            <>
              {' '}
              <Link to={to('policy-rollout')}>{m.added.rollout}</Link>
            </>
          )}
        </Callout>
      )}
      <Callout tone="allow" icon="lock">
        {mode === 'local' ? m.bannerLocal : m.banner}
      </Callout>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !s ? (
        <div className="card flush">
          <LoadingRows rows={5} />
        </div>
      ) : (
        <>
          {s.status === 'planned' && <Callout icon="info">{m.planned}</Callout>}
          <section className="card" aria-label={m.stage.title}>
            <div className="row g16">
              <span className="col grow g0">
                <span className="strong">{draft !== null && bundle !== null && drafting ? m.stage.forDraft(bundle, draft.serial) : m.stage.title}</span>
                <span className="meta">{m.stage.sub}</span>
              </span>
              <Seg
                label={m.stage.label}
                value={shownStage}
                {...(editable ? { onChange: setStage } : {})}
                choices={(['off', 'monitor', 'enforce'] as const).map((v) => ({ value: v, label: m.stage.choice[v] }))}
              />
            </div>
          </section>
          <RowsCard label={m.what}>
            {m.rules.map((r) => (
              <li key={r.id} className="tall">
                <span className="row-main">
                  <span className="strong">{r.title}</span>
                  <span className="meta">{r.detail}</span>
                </span>
                <span className="mono small">{r.id}</span>
                <Seg
                  label={m.verdictLabel(r.id)}
                  value={verdicts[r.id]}
                  {...(editable ? { onChange: (v: 'review' | 'deny') => setVerdicts((x) => ({ ...x, [r.id]: v })) } : {})}
                  choices={(['review', 'deny'] as const).map((v) => ({ value: v, label: m.verdict[v] }))}
                />
              </li>
            ))}
          </RowsCard>
          <div className="split side-half">
            <div className="split-main">
              <Panel title={m.hooks.title} flush>
                <table className="tbl dense">
                  <caption className="sr-only">{m.hooks.caption}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{m.hooks.agent}</th>
                      <th scope="col">{m.hooks.hook}</th>
                      <th scope="col">{m.hooks.state}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {m.candidates.map((c) => (
                      <tr key={c.agent}>
                        <td>{c.agent}</td>
                        <td className="mono small">{c.hook}</td>
                        <td>
                          <Pill tone="grey">{m.hooks.notWired}</Pill>
                        </td>
                      </tr>
                    ))}
                    <tr>
                      <td>{m.hooks.others}</td>
                      <td>—</td>
                      <td className="meta">{m.hooks.othersNote}</td>
                    </tr>
                  </tbody>
                </table>
              </Panel>
            </div>
            <div className="split-side">
              <Panel title={m.week.title} flush>
                {s.status === 'available' ? (
                  <div className="row g20 panel-pad">
                    <span>
                      <b className="num">{formatCount(s.week.denied)}</b> <span className="meta">{m.week.denied}</span>
                    </span>
                    <span>
                      <b className="num">{formatCount(s.week.warned)}</b> <span className="meta">{m.week.warned}</span>
                    </span>
                  </div>
                ) : (
                  <StateBlock icon="analytics" title={m.week.empty} body={m.week.planned} />
                )}
              </Panel>
            </div>
          </div>
        </>
      )}
    </div>
  );
}
