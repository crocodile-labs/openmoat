// One held call with its full context (Approvals-Fast): who, which machine, which agent
// and session, which rule from which bundle, the call (text only from a full-text
// machine), what the machine itself checks, and how the same call went before. The
// answer is `AnswerControls`: exactly this request id and digest, after a second click.

import { useRef } from 'react';
import { AnswerControls } from '../../components/AnswerControls';
import { Button } from '../../components/Button';
import { Pill, RuleTag } from '../../components/Pill';
import type { Approval } from '../../data/types';
import { useConsoleConfig } from '../../lib/config';
import { cx } from '../../lib/cx';
import { keyed } from '../../lib/ids';
import { formatCountdown } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

/** The held call's text, one line per element; a diff's "-" and "+" lines are coloured. Always text, never markup. */
function CallText({ text }: { readonly text: string }) {
  const lines = text.split('\n');
  return (
    <pre className="call-text mono">
      {lines.map((line, i) => (
        <span key={i} className={cx(line.startsWith('- ') && 'diff-del', line.startsWith('+ ') && 'diff-add') || undefined}>
          {line}
          {i < lines.length - 1 ? '\n' : ''}
        </span>
      ))}
    </pre>
  );
}

function initials(name: string): string {
  return name
    .split(/\s+/)
    .map((p) => p[0] ?? '')
    .join('')
    .slice(0, 2)
    .toUpperCase();
}

export function ApprovalCard({ approval, now, onAnswer }: { readonly approval: Approval; readonly now: number; readonly onAnswer: (a: Approval) => void }) {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const caseAfter = useRef(false);
  const left = approval.expiresAt - now;
  const expired = left <= 0;
  const ctx = approval.context;
  const rule = approval.rules[0] ?? '';
  const call = ctx?.call ?? null;
  const given = approval.approvers.given;
  const head = m.headline(approval.agent);
  const remote = m.check.remote(rule);
  const bound = m.check.bound(call === null ? keyed('cmd', approval.digest) : keyed('cmd', call));
  return (
    <article className="card col approval" aria-label={`${approval.machine}: ${approval.rules.join(', ')}`}>
      <div className="row approval-head">
        <Pill tone="warn">{common.verdict.review}</Pill>
        {approval.rules.map((r) => (
          <RuleTag key={r}>{r}</RuleTag>
        ))}
        <span className="strong approval-headline">
          {head.agent}
          {head.on}
          <span className="mono">{approval.machine}</span>
          {head.rest}
        </span>
        <span className={cx('mono small push', expired ? 'faint' : 'review-text')}>{expired ? m.expiredNow : m.left(formatCountdown(left))}</span>
      </div>
      <dl className="kv approval-kv">
        <div>
          <dt>{m.kv.who}</dt>
          <dd className="row">
            <span className="avatar sm" aria-hidden="true">
              {initials(approval.person)}
            </span>
            {approval.person}
            {ctx?.group != null && m.kv.group(ctx.group)}
          </dd>
        </div>
        <div>
          <dt>{m.kv.machine}</dt>
          <dd>
            <span className="mono">{approval.machine}</span>
            {ctx && (ctx.os !== null || ctx.openmoatVersion !== null) && ` · ${m.kv.machineLine(ctx.os, ctx.openmoatVersion)}`}
          </dd>
        </div>
        <div>
          <dt>{m.kv.agent}</dt>
          <dd>
            {approval.agent}
            {ctx?.session != null && (
              <>
                {' · '}
                <span className="mono">{keyed('sess', ctx.session, 4)}</span>
                {m.kv.session(ctx.sessionCalls)}
              </>
            )}
          </dd>
        </div>
        <div>
          <dt>{m.kv.rule}</dt>
          <dd>
            <span className="mono">{approval.rules.join(', ')}</span>
            {ctx?.bundle != null && m.kv.bundle(ctx.bundle.name, ctx.bundle.serial)}
          </dd>
        </div>
        <div>
          <dt>{m.kv.call}</dt>
          <dd>
            <span className="mono">{call === null ? m.toolKind(approval.toolKind) : keyed('cmd', call)}</span> <span className="sm">{call === null ? '' : m.kv.keyedHash}</span>
          </dd>
        </div>
      </dl>
      {approval.text ? (
        <div className="col">
          <div className="row">
            <span className="lbl">{m.fullText}</span>
            <Pill tone="info">{m.fullTextShared(approval.machine)}</Pill>
          </div>
          <CallText text={approval.text.text} />
          {approval.text.cut && <p className="small faint">{m.textCut}</p>}
          {approval.text.redacted && <p className="small faint">{m.textRedacted}</p>}
        </div>
      ) : (
        <div className="bn info">
          <span>
            {m.noText} <span className="mono">{m.toolKind(approval.toolKind)}</span>
          </span>
        </div>
      )}
      {approval.reason !== null && <p className="approval-reason">{approval.reason}</p>}
      <div className="grid2">
        <div className="col">
          <span className="lbl">{m.check.title}</span>
          <ul className="tick">
            <li>
              {remote.before}
              <span className="mono">{remote.rule}</span>
              {remote.after}
            </li>
            <li>
              {bound.before}
              <span className="mono">{bound.call}</span>
              {bound.after}
            </li>
            <li>{m.check.recheck}</li>
          </ul>
        </div>
        <div className="col">
          <span className="lbl">{m.history.title}</span>
          {ctx?.history ? (
            <div className="row">
              <span>
                <b>{ctx.history.approved}</b> <span className="sm">{m.history.approved}</span>
              </span>
              <span>
                <b>{ctx.history.declined}</b> <span className="sm">{m.history.declined}</span>
              </span>
            </div>
          ) : (
            <span className="sm">{m.history.none}</span>
          )}
        </div>
      </div>
      {capabilities.answerApprovals ? (
        <AnswerControls
          key={approval.id}
          target={approval}
          now={now}
          shortcuts
          onSent={() => onAnswer(approval)}
          onAsk={() => {
            caseAfter.current = false;
          }}
          onDeclined={() => {
            // The case opens only once the machine took the decline the person confirmed.
            if (caseAfter.current) onAction({ type: 'open-case', from: { approval: approval.id } });
          }}
          extra={
            capabilities.cases
              ? (ask, busy) => (
                  <Button
                    variant="secondary"
                    disabled={busy}
                    onClick={() => {
                      ask('decline');
                      caseAfter.current = true;
                    }}
                  >
                    {m.declineAndCase}
                  </Button>
                )
              : undefined
          }
          note={<span className="sm push">{mode === 'cloud' ? m.firstWins : m.firstWinsLocal}</span>}
        />
      ) : (
        <span className="small faint">
          {m.answerOnMachine} <span className="mono">{m.allowLast}</span>
        </span>
      )}
      <span className="small faint">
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
    </article>
  );
}
