// Policies (Console-Policies): the team bundle, its draft, and its deny and review rules.

import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { PageHeader } from '../../components/PageHeader';
import { Pill, ToBuild } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { usePolicies } from '../../data/hooks';
import type { PolicyRule } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

function RuleCard({ rule }: { readonly rule: PolicyRule }) {
  return (
    <div className="rule-card col">
      <div className="row">
        <span className="rule-title grow">{rule.title}</span>
        {rule.newInDraft && <Pill tone="ok">{m.newInDraft}</Pill>}
      </div>
      <span className="mono small">{rule.match.join(' · ')}</span>
      <span className="sm rule-why">{rule.why}</span>
      <div className="row rule-foot">
        <span className="lbl rule-id">{rule.id}</span>
        <span className="small muted push">{rule.hits === null ? common.none : m.hits(formatCount(rule.hits))}</span>
      </div>
    </div>
  );
}

function Group({ title, sub, rules }: { readonly title: string; readonly sub: string; readonly rules: readonly PolicyRule[] }) {
  return (
    <section className="card col" aria-label={title}>
      <div>
        <h2 className="h2">{title}</h2>
        <p className="sm card-sub-line">{sub}</p>
      </div>
      {rules.length === 0 ? (
        <p className="sm">{m.noRules}</p>
      ) : (
        <div className="grid3 grid3-tight">
          {rules.map((r) => (
            <RuleCard key={r.id} rule={r} />
          ))}
        </div>
      )}
    </section>
  );
}

export default function PoliciesPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const q = usePolicies();
  const to = usePath();
  const p = q.data;
  const local = mode === 'local';
  return (
    <div className="page page-snug">
      <PageHeader
        title={m.title}
        sub={local ? m.subLocal : m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={
          <>
            {mode === 'cloud' && (
              <Link className="btn2" to={to('policy-library')}>
                {m.library}
              </Link>
            )}
            {capabilities.policyDrafts && <Button onClick={() => onAction({ type: 'policy-new-rule' })}>{m.newRule}</Button>}
          </>
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <SkeletonBlock lines={2} />
          <SkeletonBlock lines={5} />
          <SkeletonBlock lines={5} />
        </>
      )}
      {p && (
        <>
          {p.bundle && (
            <section className="card row bundle-card" aria-label={m.bundle}>
              <div className="col kv-stack">
                <span className="lbl">{m.bundle}</span>
                <span className="bundle-name">{m.bundleValue(p.bundle.name, p.bundle.serial)}</span>
              </div>
              <div className="col kv-stack">
                <span className="lbl">{m.signedBy}</span>
                <span className="mono small">{m.signer(p.bundle.signedBy, p.bundle.keyHint)}</span>
              </div>
              <div className="col kv-stack">
                <span className="lbl">{m.onMachines}</span>
                <span className="strong">{m.current(formatCount(p.bundle.current), formatCount(p.bundle.machines))}</span>
              </div>
              <div className="col kv-stack">
                <span className="lbl">{m.settings}</span>
                <span className="row setting-tags">
                  {p.bundle.settings.map((s) => (
                    <span key={s} className="rule-tag mono">
                      {s}
                    </span>
                  ))}
                </span>
              </div>
              <Pill tone="info" className="push">
                {m.neverHeld}
              </Pill>
            </section>
          )}
          {p.draft && (
            <div className="bn ok draft-bar">
              <span className="strong allow-text">{m.draft(p.draft.serial)}</span>
              <span>
                {m.draftChanges(p.draft.addedDeny, p.draft.addedReview)}
                <strong className={p.draft.stricterOnly ? 'allow-text' : 'deny-text'}>{p.draft.stricterOnly ? m.stricterOnly : m.widens}</strong>
              </span>
              <span className="mono small muted">{m.draftCommand}</span>
              {capabilities.policyDrafts && (
                <span className="row push">
                  <Button variant="secondary" className="btn-sm" onClick={() => onAction({ type: 'policy-view-diff', serial: p.draft?.serial ?? 0 })}>
                    {m.viewDiff}
                  </Button>
                  <Button className="btn-sm" onClick={() => onAction({ type: 'policy-download', serial: p.draft?.serial ?? 0 })}>
                    {m.download}
                  </Button>
                </span>
              )}
            </div>
          )}
          <Group title={m.deny.title} sub={local ? m.deny.subLocal : m.deny.sub} rules={p.deny} />
          <Group title={m.review.title} sub={local ? m.review.subLocal : m.review.sub} rules={p.review} />
          {!local && (
            <p className="sm">
              {m.footnote.hosting} <span className="mono">{m.footnote.command}</span> {m.footnote.are} <ToBuild />
              {m.footnote.rest} <span className="mono">{m.footnote.join}</span> {m.footnote.and} <span className="mono">{m.footnote.update}</span> {m.footnote.end}
            </p>
          )}
        </>
      )}
    </div>
  );
}
