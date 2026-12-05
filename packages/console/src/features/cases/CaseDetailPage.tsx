// A case (F-5-26): its timeline (machines' decisions and answers as metadata, and people's
// notes), owner, assignee, the log entries it cites with their chain links, and Resolve
// (Fixed, Benign, Accepted risk), sent against the version the person saw. Notes and
// resolving need `cases.manage`; everyone else reads.

import { useState } from 'react';
import type { FormEvent, ReactNode } from 'react';
import { Link, useParams } from 'react-router';
import { Button } from '../../components/Button';
import { ConflictNotice } from '../../components/ConflictNotice';
import { Callout, Kv, LoadingRows, Panel, Person, Seg, StateBlock, useTrail } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { conflictOf, errorKind } from '../../data/ConsoleData';
import { newIdempotencyKey, useAddCaseNote, useCase, useResolveCase } from '../../data/hooks';
import type { CaseDetail, CaseEvent, CaseResolution } from '../../data/types';
import { useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatDuration, formatDurationWords, formatHm, formatWeekday } from '../../lib/format';
import { shell } from '../../shell/messages';
import { SEVERITY_TONE, STATUS_TONE } from './CasesPage';
import { m } from './messages';

const d = m.detail;
const e = d.event;

function Event({ ev }: { readonly ev: CaseEvent }) {
  const to = usePath();
  let head: string;
  let sub: ReactNode;
  switch (ev.kind) {
    case 'decision':
      head = e.decision(ev.verdict, ev.rule);
      sub = (
        <>
          {e.decisionSub(ev.agent, ev.machine, ev.call)}
          {ev.session !== null && (
            <>
              {' · '}
              <Link to={to(`sessions/${ev.session}`)}>{e.openSession}</Link>
            </>
          )}
        </>
      );
      break;
    case 'answer':
      head = e.answer(d.outcome[ev.outcome]);
      sub = e.answerSub(ev.call, ev.by, d.outcome[ev.outcome], d.channel[ev.channel], formatDuration(ev.afterMs));
      break;
    case 'opened':
      head = e.opened;
      sub = e.openedSub(ev.by, m.severity[ev.severity], ev.owner);
      break;
    case 'assigned':
      head = e.assigned(ev.to);
      sub = ev.note ?? '';
      break;
    case 'note':
      head = e.note(ev.by);
      sub = ev.text;
      break;
    case 'rule-change':
      head = e.ruleChange;
      sub = e.ruleChangeSub(ev.rule, ev.bundle, ev.serial);
      break;
  }
  return (
    <li className="row timeline-row">
      <span className="meta num timeline-when">{`${formatWeekday(ev.at)} ${formatHm(ev.at)}`}</span>
      <span className="col g0">
        <span className="strong">{head}</span>
        <span className="meta">{sub}</span>
      </span>
    </li>
  );
}

function Note({ id }: { readonly id: string }) {
  const add = useAddCaseNote(id);
  const [text, setText] = useState('');
  const [key, setKey] = useState(newIdempotencyKey);
  const submit = (ev: FormEvent): void => {
    ev.preventDefault();
    if (text.trim() === '' || add.isPending) return;
    add.mutate(
      { text: text.trim(), idempotencyKey: key },
      {
        onSuccess: () => {
          setText('');
          setKey(newIdempotencyKey());
        },
      },
    );
  };
  return (
    <form className="row mt12" onSubmit={submit}>
      <label className="sr-only" htmlFor={`om-note-${id}`}>
        {d.note}
      </label>
      <input id={`om-note-${id}`} className="in grow" placeholder={d.notePlaceholder} value={text} onChange={(x) => setText(x.target.value)} />
      <Button type="submit" variant="secondary" pending={add.isPending}>
        {d.addNote}
      </Button>
    </form>
  );
}

function Resolve({ c }: { readonly c: CaseDetail }) {
  const resolve = useResolveCase();
  const now = useNow(30_000);
  const [kind, setKind] = useState<CaseResolution>('fixed');
  const [note, setNote] = useState('');
  const [missing, setMissing] = useState(false);
  const [key] = useState(newIdempotencyKey);
  const conflict = conflictOf(resolve.error);
  const send = (version: number): void => {
    if (note.trim() === '') {
      setMissing(true);
      return;
    }
    setMissing(false);
    resolve.mutate({ input: { id: c.case.id, resolution: kind, note: note.trim() }, ifVersion: version, idempotencyKey: `${key}:${version}` });
  };
  return (
    <Panel title={d.resolve}>
      <Seg label={d.resolution} value={kind} onChange={setKind} choices={(['fixed', 'benign', 'accepted-risk'] as const).map((r) => ({ value: r, label: d.resolutions[r] }))} />
      <div className="mt10">
        <label className="sr-only" htmlFor="om-resolution">
          {d.resolutionNote}
        </label>
        <input id="om-resolution" className="in" value={note} onChange={(x) => setNote(x.target.value)} aria-invalid={missing || undefined} />
        {missing && <span className="field-error">{d.noteMissing}</span>}
      </div>
      {conflict !== null && (
        <div className="mt10">
          <ConflictNotice conflict={conflict} now={now} onReview={() => resolve.reset()} onKeepMine={() => send(conflict.version ?? c.version)} pending={resolve.isPending} />
        </div>
      )}
      <div className="mt10">
        <Button className="btn-block" pending={resolve.isPending} onClick={() => send(c.version)}>
          {d.resolveButton}
        </Button>
      </div>
    </Panel>
  );
}

export default function CaseDetailPage() {
  const { caseId = '' } = useParams();
  const { capabilities } = useConsoleConfig();
  const can = useCan();
  const to = usePath();
  const now = useNow(60_000);
  const q = useCase(caseId);
  useTrail([{ text: shell.nav.cases, to: to('cases') }, { text: caseId }]);
  const c = q.data;
  if (q.isError) {
    return (
      <div className="page">
        {errorKind(q.error) === 'not-found' ? (
          <div className="card flush">
            <StateBlock icon="search" title={d.notFound.title} body={d.notFound.body} action={<Link to={to('cases')}>{d.notFound.all}</Link>} />
          </div>
        ) : (
          <ErrorState error={q.error} onRetry={() => void q.refetch()} />
        )}
      </div>
    );
  }
  if (!c) {
    return (
      <div className="page">
        <div className="card flush">
          <LoadingRows rows={7} />
        </div>
      </div>
    );
  }
  const r = c.case;
  const manage = can('cases.manage');
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{r.title}</h1>
          <p className="sub">{d.sub(r.id, formatDurationWords(now - r.openedAt), r.machines[0] ?? '', r.rule)}</p>
        </div>
        {capabilities.evidence && (
          <Link className="btn2" to={to('evidence')}>
            {d.export}
          </Link>
        )}
      </div>
      {c.resolution !== null && (
        <Callout tone="allow" role="status">
          {d.resolved(r.id, d.resolutions[c.resolution.kind], c.resolution.by)}
        </Callout>
      )}
      <div className="split side-340">
        <div className="split-main">
          <Panel title={d.timeline} aside={<span className="meta">{d.timelineAside}</span>}>
            <ul className="plain-list">
              {c.timeline.map((ev, i) => (
                <Event key={i} ev={ev} />
              ))}
            </ul>
            {manage && <Note id={r.id} />}
          </Panel>
        </div>
        <div className="split-side">
          <section className="card" aria-label={d.owner}>
            <Kv
              keyWidth={80}
              rows={[
                [d.owner, <Person key="o" name={r.owner} />],
                [d.assignee, c.assignee === null ? <span key="a" className="meta">{d.nobody}</span> : <Person key="a" name={c.assignee} />],
                [d.severity, <Pill key="s" tone={SEVERITY_TONE[r.severity]}>{m.severity[r.severity]}</Pill>],
                [d.status, <Pill key="t" tone={STATUS_TONE[r.status]}>{m.statusWord[r.status]}</Pill>],
              ]}
            />
          </section>
          {c.evidence.length > 0 && (
            <Panel title={d.evidence(c.evidence.length)}>
              {c.evidence.map((x) => (
                <div key={x.entry} className="row">
                  <span className="mono small strong">{`#${x.entry.toLocaleString('en')}`}</span>
                  <span className="meta">{d.prev}</span>
                  <span className="mono small">{`${x.prev}… → ${x.hash}…`}</span>
                </div>
              ))}
              <div className="mt8">{c.chainVerified === true ? <Pill tone="ok">{d.chainVerified}</Pill> : <span className="meta">{d.chainNotChecked}</span>}</div>
            </Panel>
          )}
          {manage && c.resolution === null && <Resolve c={c} />}
        </div>
      </div>
    </div>
  );
}
