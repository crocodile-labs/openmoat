// Approve or decline one held call (Approvals-Fast, Home-Inbox). An answer names exactly
// this request id and call digest, read from the call it was drawn with, and nothing
// else; the machine checks it (ADR-152 §7). Approving or declining takes a second,
// confirming click on a button in a different place, so one stray or hijacked click
// cannot answer. With `shortcuts`, A and D open the same confirmation; they never answer.

import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useAnswerApproval } from '../data/hooks';
import type { ApprovalOutcome } from '../data/types';
import { cx } from '../lib/cx';
import { formatCountdown } from '../lib/format';
import { answering as m } from '../messages';
import { Banner } from './Banner';
import { Button } from './Button';

/** The held call an answer is for: exactly what the answer will name, and what the result says. */
export interface AnswerTarget {
  readonly id: string;
  readonly digest: string;
  readonly machine: string;
  readonly person: string;
  readonly expiresAt: number;
}

export function outcomeText(o: ApprovalOutcome, answer: 'approve' | 'decline', machine: string): { tone: 'ok' | 'bad'; strong?: string; text: string } {
  const r = m.result;
  if (o.status === 'accepted') {
    if (answer === 'decline') return { tone: 'ok', text: r.declined(machine) };
    if (o.approvers.given < o.approvers.required) return { tone: 'ok', text: r.partial(o.approvers.given, o.approvers.required) };
    return { tone: 'ok', text: r.approved(machine) };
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

/**
 * Whether the console may offer Approve and Decline for a held call: only with the relay
 * on (`answerApprovals`, ADR-152 §7), only for a call whose machine takes a relayed
 * answer, and never for the person's own call. Every other call is answered at its
 * machine, with `openmoat allow <call-id>` (`allowCommand`) or the agent's own prompt.
 */
export function canRelay(relayOn: boolean, call: { readonly relay?: boolean; readonly own?: boolean }): boolean {
  return relayOn && call.relay === true && call.own !== true;
}

export interface AnswerControlsProps {
  readonly target: AnswerTarget;
  readonly now: number;
  /** `compact`: the inbox's small buttons ("Approve", "Decline"). */
  readonly compact?: boolean;
  /** A and D open the confirmation (Approvals-Fast). */
  readonly shortcuts?: boolean;
  /** Told when a confirmation opens, before anything is sent. */
  readonly onAsk?: (choice: 'approve' | 'decline') => void;
  /** Told once an answer is sent, before the machine replies. */
  readonly onSent?: (choice: 'approve' | 'decline') => void;
  /** Told once a decline the person confirmed was accepted (Approvals' "Decline and open case"). */
  readonly onDeclined?: () => void;
  /** More buttons after Approve and Decline. */
  readonly extra?: ((ask: (choice: 'approve' | 'decline') => void, busy: boolean) => ReactNode) | undefined;
  /** Shown after the buttons ("Answered in the console, Slack or the terminal…"). */
  readonly note?: ReactNode;
}

export function AnswerControls({ target, now, compact = false, shortcuts = false, onAsk, onSent, onDeclined, extra, note }: AnswerControlsProps) {
  const answer = useAnswerApproval();
  const [confirming, setConfirming] = useState<'approve' | 'decline' | null>(null);
  const [sent, setSent] = useState<'approve' | 'decline' | null>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);
  const left = target.expiresAt - now;
  const expired = left <= 0;
  const done = answer.data !== undefined;
  const busy = expired || answer.isPending || done || confirming !== null;

  useEffect(() => {
    if (confirming !== null) confirmRef.current?.focus();
  }, [confirming]);

  const ask = (choice: 'approve' | 'decline'): void => {
    if (busy) return;
    onAsk?.(choice);
    setConfirming(choice);
  };
  const askRef = useRef(ask);
  useEffect(() => {
    askRef.current = ask;
  });
  useEffect(() => {
    if (!shortcuts) return undefined;
    const onKey = (e: KeyboardEvent): void => {
      const el = e.target as HTMLElement | null;
      const typing = el !== null && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName));
      if (typing || e.metaKey || e.ctrlKey || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === 'a' || key === 'd') {
        e.preventDefault();
        askRef.current(key === 'a' ? 'approve' : 'decline');
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [shortcuts]);

  const send = (choice: 'approve' | 'decline'): void => {
    setConfirming(null);
    setSent(choice);
    onSent?.(choice);
    // The promise, not `mutate`'s callback: an answered call may leave the page, and these
    // controls with it, before the answer settles. A failure shows by `answer.isError`.
    answer.mutateAsync({ id: target.id, digest: target.digest, answer: choice }).then(
      (o) => (choice === 'decline' && o.status === 'accepted' ? onDeclined?.() : undefined),
      () => undefined,
    );
  };

  const result = sent && answer.data ? outcomeText(answer.data, sent, target.machine) : null;

  return (
    <div className={cx('col answer', compact && 'answer-compact')}>
      {confirming !== null && (
        <div className="bn warn approval-confirm" role="alertdialog" aria-label={confirming === 'approve' ? m.approve : m.decline}>
          <span>{confirming === 'approve' ? m.confirm.question(target.machine, formatCountdown(left)) : m.confirm.declineQuestion(target.machine)}</span>
          <span className="row push">
            <Button variant="secondary" className={cx(compact && 'btn-sm')} onClick={() => setConfirming(null)}>
              {m.confirm.cancel}
            </Button>
            <Button ref={confirmRef} className={cx(compact && 'btn-sm')} variant={confirming === 'approve' ? 'primary' : 'danger'} onClick={() => send(confirming)}>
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
      {!done && (
        <div className="row answer-buttons">
          <Button className={cx(compact && 'btn-sm')} pending={answer.isPending && sent === 'approve'} disabled={busy} onClick={() => ask('approve')} aria-keyshortcuts={shortcuts ? 'A' : undefined}>
            {compact ? m.approveShort : m.approve}
            {shortcuts && (
              <kbd className="kbd-inline mono" aria-hidden="true">
                A
              </kbd>
            )}
          </Button>
          <Button variant="secondary" className={cx('decline', compact && 'btn-sm')} pending={answer.isPending && sent === 'decline'} disabled={busy} onClick={() => ask('decline')} aria-keyshortcuts={shortcuts ? 'D' : undefined}>
            {m.decline}
            {shortcuts && (
              <kbd className="kbd-inline mono" aria-hidden="true">
                D
              </kbd>
            )}
          </Button>
          {extra?.(ask, busy)}
          {note}
        </div>
      )}
    </div>
  );
}
