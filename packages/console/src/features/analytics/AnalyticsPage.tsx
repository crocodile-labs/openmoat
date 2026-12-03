// Agent activity analytics (Console-Analytics).

import { useState } from 'react';
import { Card } from '../../components/Card';
import { CountBars } from '../../components/charts/CountBars';
import { RangeGroup } from '../../components/Filters';
import { AttentionList, TopList } from '../../components/Lists';
import { PageHeader } from '../../components/PageHeader';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useAnalytics } from '../../data/hooks';
import type { Range } from '../../data/types';
import { usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const RANGES = (['24h', '7d', '30d', '90d'] as const).map((value) => ({ value, label: m.ranges[value] }));

export default function AnalyticsPage() {
  const [range, setRange] = useState<Range>('7d');
  const q = useAnalytics(range);
  const to = usePath();
  const a = q.data;
  const events = (rows: readonly { name: string; count: number }[]) => rows.map((r) => ({ key: r.name, value: common.events(formatCount(r.count)) }));
  const total = a ? a.byAgent.reduce((n, x) => n + x.count, 0) : 0;
  return (
    <div className="page">
      <PageHeader
        title={m.title}
        sub={m.sub}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        actions={<RangeGroup label={m.range} choices={RANGES} value={range} onChange={setRange} />}
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="grid-wide">
          <SkeletonBlock lines={8} />
          <SkeletonBlock lines={4} />
        </div>
      )}
      {a && (
        <>
          <div className="grid-wide">
            <Card title={m.byAgent} sub={m.byAgentSub}>
              {a.byAgent.length === 0 ? <p className="sm">{m.empty}</p> : <CountBars items={a.byAgent} label={m.byAgentLabel(formatCount(total))} nameHeader={m.agent} countHeader={m.decisions} />}
            </Card>
            <Card title={m.attention} sub={m.attentionSub}>
              <AttentionList
                rows={[
                  { key: 'denied', label: m.denied, value: formatCount(a.attention.denied), tone: 'bad', to: to('findings') },
                  { key: 'held', label: m.held, value: formatCount(a.attention.held), tone: 'warn', to: to('approvals') },
                  { key: 'decoys', label: m.decoys, value: formatCount(a.attention.decoys), tone: 'bad', to: to('findings') },
                  { key: 'hook', label: m.hookNotLoaded, value: formatCount(a.attention.hookNotLoaded), tone: 'info', to: to('agents') },
                ]}
              />
            </Card>
          </div>
          <div className="grid4 grid4-wide">
            <TopList title={m.topAgents} rows={events(a.top.agents)} rowsWhileLoading={5} />
            <TopList title={m.topRules} mono rows={a.top.rules.map((r) => ({ key: r.name, value: common.ruleCount(formatCount(r.count), common.verdictWord[r.verdict]) }))} />
            <TopList title={m.topRepos} mono rows={events(a.top.repositories)} note={m.reposNote(a.fullTextMachines)} />
            <TopList title={m.topTools} mono rows={events(a.top.tools)} />
          </div>
        </>
      )}
    </div>
  );
}
