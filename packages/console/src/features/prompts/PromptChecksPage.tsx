// Prompt checks (F-5-20, ADR-154): the stage per policy (off, monitor, enforce), the four
// rules (prompt-secret, prompt-private-key, prompt-card, prompt-personal-data), each review
// or deny, and the agents' prompt hooks. PLANNED: until a host reports `available`, the
// controls are shown and not editable, and counts stay empty. Counts are verdicts and
// rule ids only; the prompt never leaves the machine.

import { Link } from 'react-router';
import { Callout, LoadingRows, Panel, RowsCard, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { usePromptChecks } from '../../data/hooks';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { m } from './messages';

export default function PromptChecksPage() {
  const { mode } = useConsoleConfig();
  const to = usePath();
  const q = usePromptChecks();
  const s = q.data;
  const stage = s?.status === 'available' ? s.stage : 'off';
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
        <Link className="btn2" to={to('policies')}>
          {m.back}
        </Link>
      </div>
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
                <span className="strong">{m.stage.title}</span>
                <span className="meta">{m.stage.sub}</span>
              </span>
              <Seg label={m.stage.label} value={stage} choices={(['off', 'monitor', 'enforce'] as const).map((v) => ({ value: v, label: m.stage.choice[v] }))} />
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
                <Seg label={m.verdictLabel(r.id)} value={r.verdict} choices={(['review', 'deny'] as const).map((v) => ({ value: v, label: m.verdict[v] }))} />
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
