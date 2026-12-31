// A new rule for the team bundle's draft, over the Policies page. A rule can
// hold a call for review or deny it: there is no allow, so a draft only gets stricter.
// Narrowing an allow, matching an AI service and shadow rules (ADR-155 §6) are PLANNED: no
// bundle carries them yet, so they are shown off. It is sent against the draft's version; if someone saved
// the draft first, the conflict notice says who and offers Review or Keep mine.
// Nothing reaches a machine until the draft is signed and published.

import { useEffect, useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { Link, useNavigate } from 'react-router';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { Callout, Seg, Select } from '../../components/Parts';
import { PlannedTag } from '../../components/Planned';
import { conflictOf, errorKind, reasonOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useAddDraftRule, useReloadPolicies } from '../../data/hooks';
import type { DraftRuleInput, Policies, RuleCategory, RuleEffect, RuleMatchKind } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { RULE_CATEGORIES } from '../../lib/rules';
import { common } from '../../messages';
import { m } from './messages';

const f = m.newRuleForm;
/** What no team bundle carries yet. */
const PLANNED_MATCH: RuleMatchKind = 'ai-service';
const PLANNED_EFFECT: RuleEffect = 'narrow';
const MATCHES: readonly RuleMatchKind[] = ['command', 'path', 'host', 'mcp-tool', 'ai-service'];
/** What a matching call gets. Deliberately no allow: a draft rule only makes machines stricter. */
export const EFFECTS: readonly RuleEffect[] = ['narrow', 'review', 'deny'];

/** What is missing before a rule can be added; empty when it is whole. */
export function missingOf(name: string, patterns: readonly string[], why: string): string[] {
  const out: string[] = [];
  if (name.trim() === '') out.push(f.nameMissing);
  if (patterns.length === 0) out.push(f.patternsMissing);
  if (why.trim() === '') out.push(f.whyMissing);
  return out;
}

export function RuleNewDialog({ draft, bundle }: { readonly draft: NonNullable<Policies['draft']>; readonly bundle: string }) {
  const navigate = useNavigate();
  const to = usePath();
  const now = useNow(30_000);
  const add = useAddDraftRule();
  const reload = useReloadPolicies();
  const titleId = useId();
  const nameRef = useRef<HTMLInputElement>(null);
  const [name, setName] = useState('');
  const [category, setCategory] = useState<RuleCategory>('exfiltration');
  const [matchKind, setMatchKind] = useState<RuleMatchKind>('host');
  const [patterns, setPatterns] = useState('');
  const [effect, setEffect] = useState<RuleEffect>('deny');
  const [why, setWhy] = useState('');
  const [missing, setMissing] = useState<string[]>([]);
  // One key per rule the person means to add, reused by a retry; a send against a newer version is a new request.
  const [key] = useState(newIdempotencyKey);
  const conflict = conflictOf(add.error);
  // The session ended while the form was open. The form stays as it is; the host
  // signs the person in again over it, and "Add" sends the same rule after.
  const onSessionExpired = useConsoleConfig().onSessionExpired ?? null;
  const signedOut = add.isError && errorKind(add.error) === 'unauthorised';
  const toldHost = useRef<unknown>(null);
  useEffect(() => {
    if (!signedOut || toldHost.current === add.error) return;
    toldHost.current = add.error;
    onSessionExpired?.();
  }, [signedOut, add.error, onSessionExpired]);

  const close = (): void => {
    void navigate(to('policies'));
  };
  const closeRef = useRef(close);
  useEffect(() => {
    closeRef.current = close;
  });
  useEffect(() => {
    nameRef.current?.focus();
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') {
        e.preventDefault();
        closeRef.current();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);

  const list = patterns
    .split(',')
    .map((p) => p.trim())
    .filter((p) => p !== '');
  const send = (ifVersion: number): void => {
    const gaps = missingOf(name, list, why);
    setMissing(gaps);
    if (gaps.length > 0) return;
    const r: DraftRuleInput = { name: name.trim(), category, match: { kind: matchKind, patterns: list }, effect, why: why.trim(), shadow: false };
    add.mutate({ rule: r, ifVersion, idempotencyKey: `${key}:${ifVersion}` }, { onSuccess: (res) => void navigate(to('policies'), { state: { added: f.added(r.name, res.serial) } }) });
  };
  const onSubmit = (e: FormEvent): void => {
    e.preventDefault();
    // A pending send or an open conflict answers a second submit with nothing.
    if (add.isPending || conflict !== null) return;
    send(draft.version);
  };

  return (
    <div className="modal-backdrop">
      <form className="dialog wide col g16" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={onSubmit} noValidate>
        <div>
          <h2 className="st title-dialog" id={titleId}>
            {f.dialog}
          </h2>
          <p className="sub">{f.sub(bundle, draft.serial)}</p>
        </div>
        <label className="field">
          <span className="l">{f.name}</span>
          <input ref={nameRef} className="in" value={name} placeholder={f.namePlaceholder} aria-invalid={missing.includes(f.nameMissing) || undefined} onChange={(e) => setName(e.target.value)} />
          {missing.includes(f.nameMissing) && <span className="field-error">{f.nameMissing}</span>}
        </label>
        <label className="field">
          <span className="l">{f.category}</span>
          <Select value={category} onChange={(e) => setCategory(e.target.value as RuleCategory)}>
            {RULE_CATEGORIES.map((c) => (
              <option key={c} value={c}>
                {f.categories[c]}
              </option>
            ))}
          </Select>
          <span className="field-hint">{f.categoryHint}</span>
        </label>
        <div className="field">
          <span className="l">{f.matchBy}</span>
          <Seg label={f.matchBy} value={matchKind} onChange={setMatchKind} choices={MATCHES.map((x) => ({ value: x, label: f.match[x], ...(x === PLANNED_MATCH ? { off: common.planned } : {}) }))} />
          <label className="sr-only" htmlFor={`${titleId}-patterns`}>
            {f.patterns}
          </label>
          <input id={`${titleId}-patterns`} className="in" value={patterns} placeholder={f.patternsPlaceholder} onChange={(e) => setPatterns(e.target.value)} />
          {missing.includes(f.patternsMissing) && <span className="field-error">{f.patternsMissing}</span>}
        </div>
        <fieldset className="field plain-fieldset">
          <legend className="l">{f.when}</legend>
          <div className="cards3">
            {EFFECTS.map((x) => (
              <label key={x} className={effect === x ? 'radio on top' : 'radio top'} aria-label={f.effect[x].title}>
                <input type="radio" name={`${titleId}-effect`} value={x} checked={effect === x} disabled={x === PLANNED_EFFECT} onChange={() => setEffect(x)} />
                <span className="col g0">
                  <span className="strong">
                    {f.effect[x].title} {x === PLANNED_EFFECT && <PlannedTag />}
                  </span>
                  <span className="meta">{f.effect[x].detail}</span>
                </span>
              </label>
            ))}
          </div>
        </fieldset>
        <label className="field">
          <span className="l">{f.why}</span>
          <input className="in" value={why} placeholder={f.whyPlaceholder} onChange={(e) => setWhy(e.target.value)} />
          {missing.includes(f.whyMissing) && <span className="field-error">{f.whyMissing}</span>}
        </label>
        <label className="row top g10" aria-label={f.shadow}>
          <input type="checkbox" className="mt4" checked={false} disabled readOnly />
          <span className="col g0">
            <span>
              {f.shadow} <PlannedTag />
            </span>
            <span className="meta">{f.shadowDetail}</span>
          </span>
        </label>
        <span className="meta">
          {f.prompts} <Link to={to('prompt-checks')}>{f.checkPrompts}</Link>
        </span>
        {conflict && (
          <ConflictNotice
            conflict={conflict}
            now={now}
            pending={add.isPending}
            onReview={() => {
              add.reset();
              void reload();
            }}
            onKeepMine={() => send(conflict.version ?? draft.version)}
          />
        )}
        {signedOut && (
          <Callout tone="review" role="alert">
            {f.signedOut}
            {onSessionExpired !== null && (
              <>
                {' '}
                <Button variant="secondary" className="btn-sm" onClick={onSessionExpired}>
                  {f.signIn}
                </Button>
              </>
            )}
          </Callout>
        )}
        {add.isError && !conflict && !signedOut && (
          <Callout tone="deny" role="alert">
            {f.failed} {reasonOf(add.error)}
          </Callout>
        )}
        <div className="dialog-actions">
          <Button variant="secondary" onClick={close}>
            {f.cancel}
          </Button>
          <Button type="submit" pending={add.isPending} disabled={conflict !== null}>
            {f.add(draft.serial)}
          </Button>
        </div>
      </form>
    </div>
  );
}
