// Agent inventory (Console-Agents).

import { useState } from 'react';
import { DataTable } from '../../components/DataTable';
import { Chips, SearchBox } from '../../components/Filters';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useAgents } from '../../data/hooks';
import type { AgentRow, AgentView, HookState, Protection } from '../../data/types';
import { formatCount, formatDayTime } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const HOOK_TONE: Record<HookState, Tone> = { loaded: 'ok', 'not-trusted': 'warn', missing: 'bad' };

function protectionTone(a: AgentRow): Tone {
  const base: Record<Protection, Tone> = { 'hook-and-os-sandbox': 'ok', 'openmoat-run': 'ok', 'hook-only': 'warn', none: 'bad' };
  return a.hook === 'not-trusted' && base[a.protection] === 'ok' ? 'warn' : base[a.protection];
}

/** The agent's mark: its initial on its colour, as on the board. */
function AgentMark({ name }: { readonly name: string }) {
  const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-');
  return (
    <span className="agent-mark" data-agent={slug} aria-hidden="true">
      {name === 'goose' ? 'g' : name === 'Codex' ? 'X' : name === 'Copilot CLI' ? 'P' : name.slice(0, 1).toUpperCase()}
    </span>
  );
}

export default function AgentsPage() {
  const [view, setView] = useState<AgentView>('agents');
  const [machine, setMachine] = useState('all');
  const [agent, setAgent] = useState('all');
  const [search, setSearch] = useState('');
  const q = useAgents(view);
  const page = q.data;
  const all = page?.items ?? [];
  const machines = [...new Set(all.map((a) => a.machine))];
  const agents = [...new Set(all.map((a) => a.agent))];
  const needle = search.trim().toLowerCase();
  const rows = page?.items.filter(
    (a) =>
      (machine === 'all' || a.machine === machine) &&
      (agent === 'all' || a.agent === agent) &&
      (needle === '' || [a.agent, a.machine, a.version, common.protection[a.protection]].some((x) => x.toLowerCase().includes(needle))),
  );
  const c = page?.counts;
  return (
    <div className="page">
      <PageHeader
        title={m.title}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        sub={
          page ? (
            <>
              {m.sub(formatCount(page.counts.agents), formatCount(page.machines))} <span className="mono">{m.subCommand}</span>
              {page.latestInventoryAt !== null && m.latest(formatDayTime(page.latestInventoryAt))}
            </>
          ) : (
            <span className="skel skel-text" />
          )
        }
      />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <section className="card col filter-card">
            <div className="row">
              <Menu
                label={m.machineFilter}
                buttonClassName="select select-wide"
                button={
                  <>
                    {machine === 'all' ? m.allMachines : machine} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={['all', ...machines].map((x) => ({ key: x, label: x === 'all' ? m.allMachines : x, checked: x === machine, onSelect: () => setMachine(x) }))}
              />
              <Menu
                label={m.agentFilter}
                buttonClassName="select select-wide"
                button={
                  <>
                    {agent === 'all' ? m.allAgents : agent} <span aria-hidden="true">⌄</span>
                  </>
                }
                items={['all', ...agents].map((x) => ({ key: x, label: x === 'all' ? m.allAgents : x, checked: x === agent, onSelect: () => setAgent(x) }))}
              />
              <SearchBox label={m.searchLabel} placeholder={m.search} value={search} onChange={setSearch} wide />
            </div>
            <Chips
              label={m.viewLabel}
              size="small"
              value={view}
              onChange={setView}
              choices={[
                { value: 'agents', label: m.views.agents(c ? formatCount(c.agents) : '…') },
                { value: 'needs-fix', label: m.views['needs-fix'](c ? formatCount(c.needsFix) : '…') },
                { value: 'foreign-hooks', label: m.views['foreign-hooks'](c ? formatCount(c.foreignHooks) : '…') },
                { value: 'advisories', label: m.views.advisories(c ? formatCount(c.advisories) : '…') },
              ]}
            />
          </section>
          <section className="card card-flush">
            <DataTable<AgentRow>
              caption={m.caption}
              density="tall"
              rows={rows}
              loading={q.isPending}
              skeletonRows={8}
              rowKey={(a) => a.id}
              empty={m.empty}
              columns={[
                {
                  key: 'agent',
                  header: m.cols.agent,
                  cell: (a) => (
                    <span className="row agent-cell">
                      <AgentMark name={a.agent} />
                      <span className="strong">{a.agent}</span>
                    </span>
                  ),
                },
                { key: 'machine', header: m.cols.machine, className: 'mono', cell: (a) => a.machine },
                { key: 'version', header: m.cols.version, className: 'mono', cell: (a) => a.version },
                {
                  key: 'prot',
                  header: m.cols.protection,
                  cell: (a) => <Pill tone={protectionTone(a)}>{a.score !== null ? m.score(common.protection[a.protection], a.score) : common.protection[a.protection]}</Pill>,
                },
                { key: 'hook', header: m.cols.hook, cell: (a) => <Pill tone={HOOK_TONE[a.hook]}>{m.hook[a.hook]}</Pill> },
                {
                  key: 'mcp',
                  header: m.cols.mcp,
                  className: 'mono',
                  cell: (a) => (a.mcp.notWrapped > 0 ? m.mcpNotWrapped(a.mcp.notWrapped) : a.mcp.pinned > 0 ? m.mcpPinned(a.mcp.pinned) : '0'),
                },
                { key: 'fix', header: m.cols.fix, className: 'mono small', cell: (a) => a.fix ?? common.none },
              ]}
            />
          </section>
        </>
      )}
    </div>
  );
}
