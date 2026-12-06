// CI runs (F-5-31, ADR-153: PLANNED): the merge check's results from CI runners that share
// them (`share: check_diff`): the repository as a keyed hash, and pass or fail per rule id
// per run. With none yet, the two steps that start it. Cloud only (`ciRuns`), reached from
// Analytics; it has no nav row.

import { useBrand } from '../../brand';
import { CmdBox, LoadingRows, Panel, StateBlock, useTrail } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { PlannedTag } from '../../components/Planned';
import { ErrorState } from '../../components/States';
import { useCiRuns } from '../../data/hooks';
import { usePath, useNow } from '../../lib/config';
import { docsHref } from '../../lib/href';
import { formatWhen } from '../../lib/format';
import { keyed } from '../../lib/ids';
import { shell } from '../../shell/messages';
import { m } from './messages';

export default function CiRunsPage() {
  const to = usePath();
  const now = useNow(60_000);
  const q = useCiRuns();
  const guide = docsHref(useBrand().docsUrl, m.guidePage);
  useTrail([{ text: shell.nav.analytics, to: to('analytics') }, { text: m.title }]);
  const page = q.data;
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
      </div>
      <p className="meta m0 row g6" data-testid="ci-planned">
        <PlannedTag>{m.planned}</PlannedTag>
        <span>{m.plannedLine}</span>
      </p>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={4} />
        </div>
      ) : page.items.length === 0 ? (
        <>
          <div className="card flush">
            <StateBlock icon="rule" title={m.empty.title} body={m.empty.body} />
          </div>
          <Panel title={m.steps.title}>
            <ol className="steps">
              <li>
                <span className="strong">{m.steps.one}</span>
                <p className="meta m0 mb8">{m.steps.oneSub}</p>
                <CmdBox lines={[m.steps.command]} />
              </li>
              <li>
                <span className="strong">{m.steps.two}</span>
                <p className="meta m0">{m.steps.twoSub}</p>
              </li>
            </ol>
            {guide !== null && (
              <div className="row mt16">
                <a className="btn2" href={guide} target="_blank" rel="noreferrer">
                  {m.steps.how}
                </a>
              </div>
            )}
          </Panel>
        </>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{m.cols.repo}</th>
                <th scope="col">{m.cols.when}</th>
                <th scope="col">{m.cols.result}</th>
                <th scope="col">{m.cols.rules}</th>
              </tr>
            </thead>
            <tbody>
              {page.items.map((r) => {
                const failed = r.rules.filter((x) => x.result === 'fail');
                return (
                  <tr key={r.id}>
                    <td className="mono small">{keyed('repo', r.repo)}</td>
                    <td className="meta">{formatWhen(r.at, now)}</td>
                    <td>
                      <Pill tone={r.result === 'pass' ? 'ok' : 'bad'}>{m.result[r.result]}</Pill>
                    </td>
                    <td>{failed.length === 0 ? <span className="meta">{m.allPass}</span> : <span className="mono small">{r.rules.map((x) => `${x.rule} ${x.result}`).join(' · ')}</span>}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
