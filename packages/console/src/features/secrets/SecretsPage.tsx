// Secrets (F-5-17): the brokered secrets, as keyed hashes and counts in Cloud and by the
// machine's own names locally, never a value; and the denies of a placeholder or a token
// sent where it should not go.

import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { Callout, CmdBox, Ident, KpiStrip, LoadingRows, Panel, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useSecrets } from '../../data/hooks';
import { usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { m } from './messages';

export default function SecretsPage() {
  const p = useProduct();
  const to = usePath();
  const q = useSecrets();
  const page = q.data;
  const t = m.tiles;
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
      </div>
      <Callout tone="allow" icon="lock">
        {m.noValue}
      </Callout>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={5} />
        </div>
      ) : page.items.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="lock" title={m.empty.title} body={m.empty.body} />
        </div>
      ) : (
        <>
          <KpiStrip
            label={m.title}
            cells={[
              { value: formatCount(page.items.length), label: t.brokered, sub: t.brokeredFoot },
              { value: `${formatCount(page.machinesUsing)} of ${formatCount(page.machines)}`, label: t.machines, sub: <Link to={to('machines')}>{t.machinesLink}</Link> },
              // Each deny is a finding (F-5-5): the rule opens them there.
              { value: formatCount(page.denied.placeholderEgress), label: t.placeholder, sub: <Link to={to('findings')} aria-label={t.inFindings(t.placeholderRule)}>{t.placeholderRule}</Link> },
              { value: formatCount(page.denied.tokenEgress), label: t.token, sub: <Link to={to('findings')} aria-label={t.inFindings(t.tokenRule)}>{t.tokenRule}</Link> },
            ]}
          />
          <Panel title={m.table} flush aside={<span className="meta">{m.tableSub(p)}</span>}>
            <table className="tbl dense">
              <caption className="sr-only">{m.caption}</caption>
              <thead>
                <tr>
                  <th scope="col">{m.cols.secret}</th>
                  <th scope="col">{m.cols.host}</th>
                  <th scope="col">{m.cols.scope}</th>
                  <th scope="col" className="n">{m.cols.machines}</th>
                  <th scope="col">{m.cols.value}</th>
                </tr>
              </thead>
              <tbody>
                {page.items.map((s) => (
                  <tr key={s.id}>
                    <td>
                      <span className="mono strong">{s.id}</span> <span className="meta">{s.env}</span>
                    </td>
                    <td className="mono small">
                      <Ident value={s.host} />
                    </td>
                    <td>{s.scope.length === 0 ? m.allRequests : s.scope.join(', ')}</td>
                    <td className="n">{formatCount(s.machines)}</td>
                    <td>
                      <Pill tone="grey">{m.onMachine}</Pill>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Panel>
        </>
      )}
      <Panel title={m.addTitle}>
        <CmdBox lines={m.add} label={m.commands} />
      </Panel>
    </div>
  );
}
