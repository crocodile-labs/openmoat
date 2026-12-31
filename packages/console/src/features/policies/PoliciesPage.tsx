// Policies (local: read-only): the team bundle in force (serial, signer, lock,
// acceptance), the draft to download and sign, and its deny and review rules. New rule
// opens over it. Machines fetch a bundle with `openmoat team update [<folder>]`;
// `--from <url>` is PLANNED (ADR-155). The flow is Download to sign → Upload signed bundle
// (PLANNED: an upload becomes a draft) → Publish.

import { Link, useLocation } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { PlannedButton } from '../../components/Planned';
import { Callout, CmdInline, CmdText, Kv, LoadingRows, Panel, QuietAction, StateBlock, TopBarActions } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { usePolicies } from '../../data/hooks';
import type { PolicyRule } from '../../data/types';
import { hostHref, useCan, useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { RuleNewDialog } from './RuleNewDialog';

function RuleCard({ rule }: { readonly rule: PolicyRule }) {
  return (
    <section className="card col g4" aria-label={rule.title}>
      <div className="row">
        <span className="strong grow">{rule.title}</span>
        {rule.shadow && <Pill tone="grey">{m.shadowTag}</Pill>}
        {rule.newInDraft && <Pill tone="ok">{m.newInDraft}</Pill>}
      </div>
      <span className="mono small">{rule.match.join(' · ')}</span>
      <p className="meta m0 mb8">
        {rule.why}
      </p>
      <div className="row">
        <span className="mono small">{rule.id}</span>
        <span className="grow" />
        <span className="meta">{rule.hits === null ? common.none : m.hits(formatCount(rule.hits))}</span>
      </div>
    </section>
  );
}

function Group({ title, sub, rules }: { readonly title: string; readonly sub: string; readonly rules: readonly PolicyRule[] }) {
  return (
    <section aria-label={title} className="col g10">
      <div className="row">
        <h2 className="st grow">{title}</h2>
        <span className="meta">{sub}</span>
      </div>
      {rules.length === 0 ? (
        <p className="meta">{m.noRules}</p>
      ) : (
        <div className="cards3">
          {rules.map((r) => (
            <RuleCard key={r.id} rule={r} />
          ))}
        </div>
      )}
    </section>
  );
}

/** The `policies/new` route: Policies with the new-rule dialog open over it. */
export function NewRulePage() {
  return <PoliciesPage newRule />;
}

/** Policies; with `newRule`, the new-rule dialog open over it. */
export default function PoliciesPage({ newRule = false }: { readonly newRule?: boolean }) {
  const { mode, capabilities, onAction, links } = useConsoleConfig();
  const can = useCan();
  const product = useProduct();
  const q = usePolicies();
  const to = usePath();
  const location = useLocation();
  const added = (location.state as { added?: unknown } | null)?.added;
  const p = q.data;
  const local = mode === 'local';
  const canEdit = !local && capabilities.policyDrafts && can('policies.edit');
  const canPublish = !local && capabilities.rolloutLinks && can('policies.publish');
  const draft = p?.draft ?? null;
  // The team's signing key is the host's page; no link without one, and none locally.
  const signingKey = local ? null : hostHref(links.signingKey);
  const publishAt = hostHref(links.teamRules) ?? to('policy-rollout');
  const stage = p?.bundle?.stage ?? null;
  return (
    <div className="page">
      <TopBarActions>
        <QuietAction icon="prompt" to={to('prompt-checks')}>
          {m.promptChecks}
        </QuietAction>
      </TopBarActions>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{local ? m.subLocal(product) : m.sub}</p>
        </div>
        {!local && (
          <div className="row">
            {capabilities.policyLibrary && (
              <Link className="btn2" to={to('policy-library')}>
                {m.browseLibrary}
              </Link>
            )}
            {canEdit && draft !== null && (
              <Link className="btn2" to={to('policies/new')}>
                {m.newRule}
              </Link>
            )}
            {!capabilities.policyDrafts && can('policies.edit') && <PlannedButton label={m.newRule} />}
            {canPublish && draft !== null && (
              <Link className="btn" to={publishAt}>
                {m.publish(draft.serial)}
              </Link>
            )}
          </div>
        )}
      </div>
      {typeof added === 'string' && (
        <Callout tone="allow" role="status">
          {added}
        </Callout>
      )}
      {newRule && p && (draft !== null && canEdit ? <RuleNewDialog draft={draft} bundle={p.bundle?.name ?? ''} /> : <Callout tone="review" role="alert">{m.newRuleForm.noDraft}</Callout>)}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !p ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : p.bundle === null && p.deny.length === 0 && p.review.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="rule" title={m.empty.title} body={m.empty.body(product)} action={capabilities.policyLibrary && !local ? <Link to={to('policy-library')}>{m.browseLibrary}</Link> : undefined} />
        </div>
      ) : (
        <>
          {(p.bundle !== null || draft !== null) && (
            <div className="split side-440 stretch">
              {p.bundle !== null && (
                <div className="split-main">
                  <Panel title={m.inForce} aside={<span className="meta">{m.neverHeld(product)}</span>}>
                    <Kv
                      keyWidth={110}
                      rows={[
                        [m.bundle, <>{m.bundleValue(p.bundle.name, p.bundle.serial)} {stage === null && <Pill tone="ok">{m.inForceTag}</Pill>}</>],
                        ...(stage === null
                          ? []
                          : [
                              [
                                m.offered,
                                <span key="f" className="col g0">
                                  <span>
                                    <Pill tone={stage.paused ? 'warn' : 'info'}>{m.offeredTo(m.stage(stage.share, stage.group), formatCount(stage.machines), formatCount(p.bundle.machines))}</Pill>
                                  </span>
                                  <span className="meta">{m.offeredOthers(stage.paused, stage.others)}</span>
                                </span>,
                              ] as const,
                            ]),
                        [
                          m.signedBy,
                          <span key="s">
                            <span className="mono small">{m.signer(p.bundle.signedBy, p.bundle.keyHint)}</span>
                            {signingKey !== null && (
                              <>
                                {' · '}
                                <Link to={signingKey}>{m.signingKey}</Link>
                              </>
                            )}
                          </span>,
                        ],
                        [
                          m.onMachines,
                          <span key="o">
                            {m.current(formatCount(p.bundle.current), formatCount(p.bundle.machines), p.bundle.serial)}
                            {!local && capabilities.rolloutLinks && (
                              <>
                                {' · '}
                                <Link to={to('policy-rollout')}>{m.rolloutLink}</Link>
                              </>
                            )}
                          </span>,
                        ],
                        [m.settings, <span key="t" className="mono small">{p.bundle.settings.join(' · ')}</span>],
                      ]}
                    />
                  </Panel>
                </div>
              )}
              {draft !== null && !local && (
                <div className="split-side">
                  <Panel title={m.draftTitle}>
                    <div className="row wrap">
                      <span className="strong">{m.draft(draft.serial)}</span>
                      <Pill tone="grey">{m.draftChanges(draft.addedDeny, draft.addedReview)}</Pill>
                      <Pill tone={draft.stricterOnly ? 'ok' : 'bad'}>{draft.stricterOnly ? m.stricterOnly : m.widens}</Pill>
                    </div>
                    {capabilities.policyDrafts && (
                      <div className="row wrap mt10">
                        <Button variant="secondary" onClick={() => onAction({ type: 'policy-view-diff', serial: draft.serial })}>
                          {m.viewDiff}
                        </Button>
                        <Button variant="secondary" onClick={() => onAction({ type: 'policy-download', serial: draft.serial })}>
                          {m.download}
                        </Button>
                        <Button variant="secondary" onClick={() => onAction({ type: 'policy-upload', serial: draft.serial })}>
                          {m.upload}
                        </Button>
                      </div>
                    )}
                    <p className="meta note-10">
                      {m.neverWiden} <CmdText>{m.draftCommand}</CmdText>. {m.signThen}
                    </p>
                  </Panel>
                </div>
              )}
            </div>
          )}
          <Group title={m.deny.title} sub={local ? m.deny.subLocal : m.deny.sub} rules={p.deny} />
          <Group title={m.review.title} sub={local ? m.review.subLocal : m.review.sub} rules={p.review} />
          {p.narrow !== undefined && p.narrow.length > 0 && <Group title={m.narrow.title} sub={m.narrow.sub} rules={p.narrow} />}
          {local ? (
            <p className="meta m0">
              {m.editLocal} <CmdInline command={m.editCommand} />
            </p>
          ) : (
            <p className="meta m0">
              {m.fetch.today} <CmdText>{m.fetch.update}</CmdText> {m.fetch.person} <CmdText>{m.fetch.from}</CmdText>.
            </p>
          )}
        </>
      )}
    </div>
  );
}
