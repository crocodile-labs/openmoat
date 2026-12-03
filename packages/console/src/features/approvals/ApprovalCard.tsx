// One held call (Console-Approvals). An answer names exactly this request id and this
// call digest, read from the card's own data when it was drawn, and nothing else; the
// machine checks it (ADR-152 §7). Approving or declining takes a second, confirming
// click on a button in a different place, so one stray or hijacked click cannot answer.

import { useEffect, useRef, useState } from 'react';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { Pill, RuleTag } from '../../components/Pill';
import { useAnswerApproval } from '../../data/hooks';
import type { Approval, ApprovalOutcome } from '../../data/types';
import { useConsoleConfig } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatCountdown } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

/** The held call's text, one line per element; a diff's "-" and "+" lines are coloured. Always text, never markup. */
function CallText({ text }: { readonly text: string }) {
  const lines = text.split('\n');
  return (
    <pre className="call-text mono">
      {lines.map((line, i) => (
        <span key={i} className={cx('call-line', line.startsWith('- ') && 'diff-del', line.startsWith('+ ') && 'diff-add')}>
          {line}
          {i < lines.length - 1 ? '\n' : ''}
        </span>
      ))}
    </pre>
  );
}

function outcomeText(o: ApprovalOutcome, answer: 'approve' | 'decline', a: Approval): { tone: 'ok' | 'bad'; strong?: string; text: string } {
  const r = m.result;
  if (o.status === 'accepted') {
    if (answer === 'decline') return { tone: 'ok', text: r.declined(a.machine) };
    if (o.approvers.given < o.approvers.required) return { tone: 'ok', text: r.partial(o.approvers.given, o.approvers.required) };
    return { tone: 'ok', text: r.approved(a.machine) };
  }
  const why = (() => {
    switch (o.reason) {
      case 'rule-not-remote':
        return r.ruleNotRemote(o.machine, o.remoteRules.join(', '), o.heldBy.join(', '), o.person);
      case 'expired':
        return r.expired(o.person);
      case 'used':
        return r.used;
      case 'approver-not-allowed':
        return r.approverNotAllowed(o.machine, o.person);
      case 'digest-mismatch':
        return r.digestMismatch(o.person);
    }
  })();
  return { tone: 'bad', strong: r.notAccepted, text: why };
}

export function ApprovalCard({ approval, now, onAnswer }: { readonly approval: Approval; readonly now: number; readonly onAnswer: (a: Approval) => void }) {
  const { capabilities } = useConsoleConfig();
  const answer = useAnswerApproval();
  const [confirming, setConfirming] = useState<'approve' | 'decline' | null>(null);
  const [sent, setSent] = useState<'approve' | 'decline' | null>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (confirming !== null) confirmRef.current?.focus();
  }, [confirming]);
  const left = approval.expiresAt - now;
  const expired = left <= 0;
  const meta = m.meta(approval.machine, approval.agent, approval.person);
  const given = approval.approvers.given;

  const send = (choice: 'approve' | 'decline'): void => {
    setConfirming(null);
    setSent(choice);
    onAnswer(approval);
    answer.mutate({ id: approval.id, digest: approval.digest, answer: choice });
  };

  const result = sent && answer.data ? outcomeText(answer.data, sent, approval) : null;
  const done = answer.data?.status === 'accepted' || answer.data?.status === 'refused';

  return (
    <article className="card col approval" aria-label={`${approval.machine}: ${approval.rules.join(', ')}`}>
      <div className="row approval-head">
        <Pill tone="warn" className="pill-strong">
          {common.verdict.review}
        </Pill>
        {approval.rules.map((r) => (
          <RuleTag key={r}>{r}</RuleTag>
        ))}
        <span className="small muted">
          <span className="mono ink">{meta.machine}</span>
          {meta.rest}
        </span>
        <span className={cx('mono small push', expired ? 'muted' : 'review-text')}>{expired ? m.expiredNow : m.expiresIn(formatCountdown(left))}</span>
      </div>
      {approval.text ? (
        <>
          <CallText text={approval.text.text} />
          {approval.text.cut && <p className="small muted">{m.textCut}</p>}
          {approval.text.redacted && <p className="small muted">{m.textRedacted}</p>}
        </>
      ) : (
        <div className="bn info">
          <span>
            {m.noText} <span className="mono">{m.toolKind(approval.toolKind)}</span>
          </span>
        </div>
      )}
      {approval.reason !== null && <p className="approval-reason">{approval.reason}</p>}
      {confirming !== null && (
        <div className="bn warn approval-confirm" role="alertdialog" aria-label={confirming === 'approve' ? m.approve : m.decline}>
          <span>{confirming === 'approve' ? m.confirm.question(approval.machine, formatCountdown(left)) : m.confirm.declineQuestion(approval.machine)}</span>
          <span className="row push">
            <Button variant="secondary" onClick={() => setConfirming(null)}>
              {m.confirm.cancel}
            </Button>
            <Button ref={confirmRef} variant={confirming === 'approve' ? 'primary' : 'danger'} onClick={() => send(confirming)}>
              {confirming === 'approve' ? m.confirm.approve : m.confirm.decline}
            </Button>
          </span>
        </div>
      )}
      {result && (
        <Banner tone={result.tone} role="alert">
          <span>
            {result.strong !== undefined && <strong>{result.strong}</strong>}
            {result.text}
          </span>
        </Banner>
      )}
      {answer.isError && (
        <Banner tone="bad" role="alert">
          <span>{m.result.failed}</span>
        </Banner>
      )}
      <div className="row">
        {capabilities.answerApprovals ? (
          <>
            <Button pending={answer.isPending && sent === 'approve'} disabled={expired || answer.isPending || done || confirming !== null} onClick={() => setConfirming('approve')}>
              {m.approve}
            </Button>
            <Button variant="secondary" className="decline" pending={answer.isPending && sent === 'decline'} disabled={expired || answer.isPending || done || confirming !== null} onClick={() => setConfirming('decline')}>
              {m.decline}
            </Button>
          </>
        ) : (
          <span className="small muted">
            {m.answerOnMachine} <span className="mono">{m.allowLast}</span>
          </span>
        )}
        <span className="small muted push">
          {approval.approvers.required <= 1 ? (
            m.oneApprover(approval.machine)
          ) : (
            <>
              {m.approvers(approval.machine, approval.approvers.required)}
              <strong className="ink">{m.approversGiven(given.length, approval.approvers.required)}</strong>
              {given.length > 0 && m.approvedBy(given.join(', '))}
            </>
          )}
        </span>
      </div>
    </article>
  );
}
