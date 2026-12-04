// Prompt checks (Prompt-Check). ADR-154 is planned, not built: no agent's prompt hook
// is wired, so this page says so, shows the rules and hooks the ADR names, and shows no
// counts. Once a host reports `available`, it shows the stage and this week's counts:
// rule ids and verdicts only, never a prompt.

import { Link } from 'react-router';
import { Banner } from '../../components/Banner';
import { Card } from '../../components/Card';
import { DataTable } from '../../components/DataTable';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { usePromptChecks } from '../../data/hooks';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { m } from './messages';

export default function PromptChecksPage() {
  const { mode } = useConsoleConfig();
  const q = usePromptChecks();
  const to = usePath();
  const status = q.data;
  const planned = status?.status !== 'available';
  const rows = [...m.candidates.map((c) => ({ ...c, supported: true })), { agent: m.hooks.others, hook: m.hooks.othersNote, supported: false }];
  return (
    <div className="page">
      <PageHeader
        title={
          <>
            {m.title} {planned && <Pill tone="info">{m.coming}</Pill>}
          </>
        }
        sub={m.sub}
        help={{ topic: m.title.toLowerCase(), href: 'https://openmoat.dev/docs/' }}
        actions={
          <Link className="btn2" to={to('policies')}>
            {m.back}
          </Link>
        }
      />
      <Banner tone="info">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z" />
        </svg>
        <b>{m.banner}</b>
        <span>{mode === 'cloud' ? m.bannerRest : m.bannerLocal}</span>
      </Banner>
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="grid-wide">
          <SkeletonBlock lines={6} />
          <SkeletonBlock lines={5} />
        </div>
      )}
      {status && (
        <div className="grid2">
          <Card title={m.what} className="col">
            <ul className="plain-list col prompt-rules">
              {m.rules.map((r) => (
                <li key={r.id} className="row prompt-rule">
                  <div className="col grow">
                    <b>{r.title}</b>
                    <span className="sm">{r.detail}</span>
                    <span className="mono small">{r.id}</span>
                  </div>
                  <div role="group" aria-label={m.verdictLabel(r.id)} className="seg outline" aria-disabled="true">
                    {(['off', 'review', 'deny'] as const).map((v) => (
                      <button key={v} type="button" disabled aria-pressed={v === 'off'}>
                        {m.verdict[v]}
                      </button>
                    ))}
                  </div>
                </li>
              ))}
            </ul>
          </Card>
          <div className="col">
            <section className="card card-flush" aria-labelledby="om-prompt-hooks">
              <div className="row card-bar">
                <h2 className="h2" id="om-prompt-hooks">
                  {m.hooks.title}
                </h2>
                {planned && (
                  <Pill tone="info" className="push">
                    {m.coming}
                  </Pill>
                )}
              </div>
              <DataTable
                caption={m.hooks.caption}
                showHeader={false}
                rows={rows}
                rowKey={(r) => r.agent}
                columns={[
                  { key: 'agent', header: m.hooks.agent, cell: (r) => r.agent },
                  { key: 'state', header: m.hooks.state, cell: (r) => (r.supported ? <Pill tone="warn">{m.hooks.toBeWired}</Pill> : <Pill tone="grey">{m.hooks.notSupported}</Pill>) },
                  { key: 'hook', header: m.hooks.hook, className: 'sm', cell: (r) => (r.supported ? <span className="mono">{r.hook}</span> : r.hook) },
                ]}
              />
            </section>
            <Card title={m.week.title} className="col">
              {status.status === 'available' ? (
                <>
                  <span className="sm">{m.week.stage[status.stage]}</span>
                  <div className="row">
                    <span>
                      <b>{formatCount(status.week.denied)}</b> <span className="sm">{m.week.denied}</span>
                    </span>
                    <span>
                      <b>{formatCount(status.week.warned)}</b> <span className="sm">{m.week.warned}</span>
                    </span>
                  </div>
                </>
              ) : (
                <p className="sm">{m.week.planned}</p>
              )}
            </Card>
          </div>
        </div>
      )}
    </div>
  );
}
