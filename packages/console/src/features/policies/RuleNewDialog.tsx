// A new rule for the team bundle's draft (Rule-New), over the Policies page. A rule can
// narrow an allow, hold a call for review, or deny it: there is no allow, so a draft only
// gets stricter. It can start as a shadow rule, which records what it would hold and
// holds nothing (ADR-155 §6). It is sent against the draft's version; if someone saved
// the draft first, the conflict notice says who and offers Review or Keep mine
// (Edit-Conflict). Nothing reaches a machine until the draft is signed and rolled out.

import { useEffect, useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { Link, useNavigate } from 'react-router';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { Chips } from '../../components/Filters';
import { Pill } from '../../components/Pill';
import { RadioCards } from '../../components/RadioCards';
import { Toggle } from '../../components/Toggle';
import { conflictOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useAddDraftRule, useReloadPolicies } from '../../data/hooks';
import type { DraftRuleInput, Policies, RuleCategory, RuleEffect, RuleMatchKind } from '../../data/types';
import { useNow, usePath } from '../../lib/config';
import { m } from './messages';

const f = m.newRuleForm;
const CATEGORIES: readonly RuleCategory[] = ['secrets', 'supply-chain', 'injected-input', 'destructive', 'data-leaving', 'mcp', 'openmoat'];
const MATCHES: readonly RuleMatchKind[] = ['command', 'path', 'host', 'mcp-tool', 'ai-service'];
/** What a matching call gets. Deliberately no allow: a draft rule only makes machines stricter. */
export const EFFECTS: readonly RuleEffect[] = ['narrow', 'review', 'deny'];

export function RuleNewDialog({ draft, bundle }: { readonly draft: NonNullable<Policies['draft']>; readonly bundle: string }) {
  const navigate = useNavigate();
  const to = usePath();
  const now = useNow(30_000);
  const add = useAddDraftRule();
  const reload = useReloadPolicies();
  const titleId = useId();
  const nameRef = useRef<HTMLInputElement>(null);
  const [name, setName] = useState('');
  const [category, setCategory] = useState<RuleCategory>('data-leaving');
  const [matchKind, setMatchKind] = useState<RuleMatchKind>('host');
  const [patterns, setPatterns] = useState('');
  const [effect, setEffect] = useState<RuleEffect>('review');
  const [why, setWhy] = useState('');
  const [shadow, setShadow] = useState(true);
  const [missing, setMissing] = useState(false);
  // One key per rule the person means to add, reused by a retry; a send against a newer version is a new request.
  const [key] = useState(newIdempotencyKey);
  const conflict = conflictOf(add.error);

  const close = (): void => {
    void navigate(to('policies'));
  };
  const closeRef = useRef(close);
  useEffect(() => {
    closeRef.current = close;
  });
  // Focus the first field once, when the dialog opens; Escape closes it.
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

  const rule = (): DraftRuleInput | null => {
    const list = patterns
      .split(',')
      .map((p) => p.trim())
      .filter((p) => p !== '');
    if (name.trim() === '' || list.length === 0 || why.trim() === '') return null;
    return { name: name.trim(), category, match: { kind: matchKind, patterns: list }, effect, why: why.trim(), shadow };
  };
  const send = (ifVersion: number): void => {
    const r = rule();
    if (r === null) {
      setMissing(true);
      return;
    }
    setMissing(false);
    add.mutate(
      { rule: r, ifVersion, idempotencyKey: `${key}:${ifVersion}` },
      { onSuccess: (res) => void navigate(to('policies'), { state: { added: f.added(r.name, res.serial) } }) },
    );
  };
  const onSubmit = (e: FormEvent): void => {
    e.preventDefault();
    // A pending send or an open conflict answers a second submit with nothing.
    if (add.isPending || conflict !== null) return;
    send(draft.version);
  };

  return (
    <div className="modal-backdrop">
      <form className="card col modal" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={onSubmit} noValidate>
        <div className="row">
          <div className="col">
            <span className="lbl">{f.eyebrow(bundle, draft.serial)}</span>
            <h2 className="h2 modal-title" id={titleId}>
              {f.dialog}
            </h2>
          </div>
          <button type="button" className="icon-btn outline push" aria-label={f.close} onClick={close}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
              <path d="M6 6l12 12M18 6L6 18" />
            </svg>
          </button>
        </div>
        <div className="grid2">
          <label className="field">
            <span className="label">{f.name}</span>
            <input ref={nameRef} className="in" value={name} placeholder={f.namePlaceholder} onChange={(e) => setName(e.target.value)} required />
          </label>
          <div className="field">
            <span className="label">{f.category}</span>
            <Chips label={f.category} size="small" value={category} onChange={setCategory} choices={CATEGORIES.map((c) => ({ value: c, label: f.categories[c] }))} />
            <span className="field-hint">{f.categoryHint}</span>
          </div>
        </div>
        <div className="field">
          <span className="label">{f.matchBy}</span>
          <Chips label={f.matchBy} size="small" value={matchKind} onChange={setMatchKind} choices={MATCHES.map((x) => ({ value: x, label: f.match[x] }))} />
          <label className="sr-only" htmlFor={`${titleId}-patterns`}>
            {f.patterns}
          </label>
          <input id={`${titleId}-patterns`} className="in mono" value={patterns} placeholder={f.patternsPlaceholder} onChange={(e) => setPatterns(e.target.value)} />
        </div>
        <div className="field">
          <span className="label">{f.when}</span>
          <RadioCards
            label={f.when}
            className="effect-cards"
            value={effect}
            onChange={setEffect}
            options={EFFECTS.map((x) => ({
              value: x,
              label: (
                <>
                  <Pill tone={x === 'deny' ? 'bad' : x === 'review' ? 'warn' : 'grey'}>{f.effect[x].tag}</Pill> {f.effect[x].title}
                </>
              ),
              detail: f.effect[x].detail,
            }))}
          />
        </div>
        <label className="field">
          <span className="label">{f.why}</span>
          <input className="in" value={why} placeholder={f.whyPlaceholder} onChange={(e) => setWhy(e.target.value)} />
        </label>
        <div className="row shadow-row">
          <Toggle label={f.shadow} checked={shadow} onChange={setShadow} />
          <span className="sm grow">{f.shadowDetail}</span>
          <Pill tone="ok">{f.stricterOnly}</Pill>
        </div>
        <Banner tone="info">
          <span>{f.prompts}</span>
        </Banner>
        {missing && (
          <Banner tone="warn" role="alert">
            <span>{f.required}</span>
          </Banner>
        )}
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
        {add.isError && !conflict && (
          <Banner tone="bad" role="alert">
            <span>{f.failed}</span>
          </Banner>
        )}
        <div className="row">
          <Link className="sm" to={to('prompt-checks')}>
            {f.checkPrompts}
          </Link>
          <span className="row push">
            <Button variant="secondary" onClick={close}>
              {f.cancel}
            </Button>
            <Button type="submit" pending={add.isPending} disabled={conflict !== null}>
              {f.add(draft.serial)}
            </Button>
          </span>
        </div>
      </form>
    </div>
  );
}
