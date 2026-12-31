// Policy rollout (ADR-155): the stages that decide which machines are offered a published
// serial, and what each says became of it: accepted, fetched and pending acceptance, not
// fetched, drifted, failed, or not reported where it sent no team report. Going back is a
// new serial ("Draft v15 with v12's rules"), signed and published like any other. The host
// carries out both. The console never runs a command on a machine: a drifted or failed
// machine gets the command to run there.

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { Callout, CmdBox, CmdInline, Dialog, LoadingRows, Panel, QuietAction, StateBlock, TopBarActions, identProps } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useRollout } from '../../data/hooks';
import type { RolloutPage as Rollout, RolloutState } from '../../data/types';
import { hostHref, useCan, useConsoleConfig, usePath } from '../../lib/config';
import { formatHm } from '../../lib/format';
import { m as all } from './messages';

const m = all.rollout;
const STATE_TONE: Record<RolloutState, Tone> = { accepted: 'ok', pending: 'info', 'not-fetched': 'grey', 'not-reported': 'grey', drifted: 'warn', failed: 'bad' };
const ORDER: readonly RolloutState[] = ['accepted', 'pending', 'not-fetched', 'not-reported', 'drifted', 'failed'];

function detailOf(r: Rollout['machines'][number], serial: number, key: string): string {
  if (r.reason === 'edited') return m.detail.edited(serial);
  if (r.reason === 'key-not-trusted') return m.detail.keyNotTrusted;
  if (r.state === 'pending') return m.detail.pending(serial, r.at === null ? '' : formatHm(r.at), r.by);
  if (r.state === 'accepted') return m.detail.accepted(r.by, r.at === null ? '' : formatHm(r.at), key);
  if (r.state === 'failed') return m.detail.failed;
  if (r.state === 'not-reported') return m.detail.notReported;
  if (r.has !== null && r.has > serial) return m.detail.newer(r.has, serial);
  return m.detail.notFetched;
}

/** What a person runs on the machine, and what to know first. */
function fixOf(r: Rollout['machines'][number]): { readonly lines: readonly string[]; readonly note: string } {
  if (r.reason === 'key-not-trusted') return { lines: m.changeKey, note: m.fixKey(r.name) };
  if (r.state === 'drifted') return { lines: [m.seeDrift], note: m.fixDrift(r.name) };
  return { lines: [m.from], note: m.fixTitle(r.name) };
}

export default function RolloutPage() {
  const { onAction, links } = useConsoleConfig();
  const teamRules = hostHref(links.teamRules);
  const can = useCan();
  const to = usePath();
  const q = useRollout();
  const [confirming, setConfirming] = useState(false);
  const [fix, setFix] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const page = q.data;
  const b = page?.bundle ?? null;
  const fixing = page?.machines.find((r) => r.id === fix);
  return (
    <div className="page">
      <TopBarActions>
        <QuietAction icon="rule" to={to('policies')}>
          {m.policies}
        </QuietAction>
      </TopBarActions>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
      </div>
      {done !== null && (
        <Callout tone="allow" role="status">
          {done}
        </Callout>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : b === null ? (
        <div className="card flush">
          <StateBlock icon="rollout" title={page.next > 1 ? m.empty.stopped : m.empty.title} body={m.empty.body} action={teamRules === null ? <Link to={to('policies')}>{m.policies}</Link> : <Link to={teamRules}>{m.empty.action}</Link>} />
        </div>
      ) : (
        <>
          <section className="card" aria-label={m.publish(b.name, b.serial)}>
            <div className="row g12 card-actions">
              <span className="col grow g2">
                <span className="st">{m.publish(b.name, b.serial)}</span>
                <span className="meta">{m.publishLine(b.serial, b.keyHint, b.deny, b.review, b.loosened)}</span>
              </span>
              <Link className="btn2" to={to('policies')}>
                {m.editRule}
              </Link>
              {page.previous !== null && can('policies.edit') && (
                <Button variant="secondary" onClick={() => setConfirming(true)}>
                  {m.republish(page.next, page.previous)}
                </Button>
              )}
              {page.stages?.some((s) => !s.available) && can('policies.publish') && (
                <Button onClick={() => onAction({ type: 'rollout-next-stage', serial: b.serial })}>{m.nextStage}</Button>
              )}
            </div>
            <p className="meta note-10">
              {m.note}
            </p>
          </section>
          <span className="lbl">{m.stage.title}</span>
          {page.stages === null ? (
            <section className="card">
              <span className="strong">{m.stage.all}</span>
            </section>
          ) : (
            <div className="cards3">
              {page.stages.map((s, i) => (
                // By place: a group's share may equal a later stage's.
                <section key={i} className="card" aria-label={m.stage.share(s.share)}>
                  <div className="row">
                    <b className="big-num">
                      {m.stage.share(s.share)}
                    </b>
                    <Pill tone={s.available ? 'ok' : 'grey'}>{s.available ? m.stage.available(s.accepted) : m.stage.notYet}</Pill>
                  </div>
                  <span className="meta">
                    {m.stage.machines(s.machines, s.group)}
                    {s.since !== null ? m.stage.since(formatHm(s.since)) : ''}
                  </span>
                </section>
              ))}
            </div>
          )}
          <div className="row wrap">
            {ORDER.map((st) => (
              <Pill key={st} tone={STATE_TONE[st]}>
                {m.counts[st](page.counts[st], b.serial)}
              </Pill>
            ))}
          </div>
          <section className="card" aria-label={m.fetch}>
            <div className="row g12 wrap">
              <span className="meta">{m.fetch}</span>
              <CmdInline command={m.from} />
              <span className="meta">{m.fetchFolder}</span>
              <CmdInline command={m.update} />
            </div>
          </section>
          <Panel title={m.byMachine(page.total, page.machines.length)} flush>
            <table className="tbl dense">
              <caption className="sr-only">{m.caption}</caption>
              <thead>
                <tr>
                  <th scope="col">{m.cols.machine}</th>
                  <th scope="col">{m.cols.group}</th>
                  <th scope="col">{m.cols.has}</th>
                  <th scope="col">{m.cols.state}</th>
                  <th scope="col">{m.cols.detail}</th>
                  <th scope="col" className="row-act">
                    <span className="sr-only">{m.cols.actions}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {page.machines.map((r) => (
                  <tr key={r.id}>
                    <td>
                      <Link {...identProps(r.name, 'cell-link strong')} to={to(`machines/${encodeURIComponent(r.id)}`)}>
                        {r.name}
                      </Link>
                    </td>
                    <td>{r.group ?? ''}</td>
                    <td>{r.has === null ? '' : `v${r.has}`}</td>
                    <td>
                      <Pill tone={STATE_TONE[r.state]}>{m.state[r.state]}</Pill>
                    </td>
                    <td className="meta clip">{detailOf(r, b.serial, b.keyHint)}</td>
                    <td className="row-act">
                      {(r.state === 'drifted' || r.state === 'failed') && (
                        <Button variant="secondary" aria-expanded={fix === r.id} onClick={() => setFix(fix === r.id ? null : r.id)}>
                          {m.showFix}
                        </Button>
                      )}
                      {r.state === 'pending' && r.by !== null && (
                        <Button
                          variant="secondary"
                          onClick={() => {
                            onAction({ type: 'rollout-remind', machine: r.id });
                            setDone(m.reminded(r.by ?? ''));
                          }}
                        >
                          {m.remind(r.by)}
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {fixing !== undefined && (
              <div className="pad16 line-top">
                <CmdBox lines={fixOf(fixing).lines} />
                <p className="meta note-8">{fixOf(fixing).note}</p>
              </div>
            )}
          </Panel>
          {confirming && page.previous !== null && (
            <Dialog
              title={m.confirm.title(page.next, page.previous)}
              onClose={() => setConfirming(false)}
              actions={
                <>
                  <Button variant="secondary" onClick={() => setConfirming(false)} data-autofocus>
                    {m.confirm.cancel}
                  </Button>
                  <Button
                    onClick={() => {
                      onAction({ type: 'rollout-republish', from: page.previous ?? 0 });
                      setConfirming(false);
                    }}
                  >
                    {m.confirm.yes(page.next)}
                  </Button>
                </>
              }
            >
              <p className="m0">{m.confirm.body(page.next, page.previous)}</p>
            </Dialog>
          )}
        </>
      )}
    </div>
  );
}
