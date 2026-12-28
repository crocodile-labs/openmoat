// Agents: every agent install on every machine and how it is protected: its version, its
// machine, its state (protected, needs a fix, unprotected) with the command that fixes it,
// its MCP servers. Search and the Machine, Agent and Status filters. Before any machine
// reported (Cloud), the page shows how to protect one: install, turn on protection,
// connect; the agents it works with come from the facts (hosts.json).

import hosts from '@openmoat/facts/hosts.json';
import { useState } from 'react';
import { Link } from 'react-router';
import { useBrand, useProduct } from '../../brand';
import { FilterMenu } from '../../components/FilterMenu';
import { SearchBox } from '../../components/Filters';
import { CmdBox, CmdText, LoadingRows, Seg, StateBlock, identProps } from '../../components/Parts';
import { ErrorState } from '../../components/States';
import { useEnrolment, useInventory } from '../../data/hooks';
import type { InventoryRow } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatAgo } from '../../lib/format';
import { docsHref } from '../../lib/href';
import { common } from '../../messages';
import { Icon } from '../../shell/icons';
import { m } from './messages';
import { AGENT_STATUSES, agentStatus } from './status';
import type { AgentStatus } from './status';

/** The install command on each system. */
const INSTALL = {
  macos: 'brew install crocodile-labs/tap/openmoat',
  linux: "curl --proto '=https' --tlsv1.2 -LsSf https://raw.githubusercontent.com/crocodile-labs/openmoat/main/scripts/install.sh | sh",
  windows: 'irm https://raw.githubusercontent.com/crocodile-labs/openmoat/main/scripts/install.ps1 | iex',
} as const;
type Os = keyof typeof INSTALL;
const OSES = Object.keys(INSTALL) as Os[];

const STATUS_DOT: Record<AgentStatus, string> = { protected: 'ok', fix: 'warn', unprotected: 'bad' };

/**
 * What the person does in the agent before it runs a new or changed hook, by the agent's
 * name (the facts, from each host's spec); `null` for an agent that runs it at once.
 */
function trustStep(agent: string): string | null {
  return hosts.agents.find((h) => h.name === agent || h.id === agent)?.trust_step ?? null;
}

/** What protects the agent, and what fixes it when something should. */
function ProtectionCell({ r, p }: { readonly r: InventoryRow; readonly p: string }) {
  const s = agentStatus(r);
  const text =
    s === 'unprotected'
      ? m.protection.none
      : r.hook === 'drift'
        ? m.protection.changed
        : r.hook === 'not-trusted'
          ? m.protection.untrusted
          : r.protection === 'hook-and-os-sandbox'
            ? m.protection.sandbox(p)
            : r.protection === 'openmoat-run'
              ? m.protection.run
              : m.protection.hook(p);
  // A hook the agent does not trust yet is fixed in the agent itself, not by a command.
  const trust = r.hook === 'not-trusted' && s === 'fix' ? trustStep(r.agent) : null;
  return (
    <span className="ag-prot">
      <span>{text}</span>
      {s !== 'protected' && (
        <span className="ag-fix">
          {m.fix} {trust !== null ? m.trustFix(trust) : <CmdText>{s === 'unprotected' ? m.initFix : m.acceptFix}</CmdText>}
        </span>
      )}
    </span>
  );
}

/** Cloud, before any machine reported: install, turn on protection, connect. */
function Setup() {
  const p = useProduct();
  const guide = docsHref(useBrand().docsUrl);
  const e = useEnrolment().data;
  const [os, setOs] = useState<Os>('macos');
  const s = m.setup;
  const enrol = e?.command.split('\n').map((l) => l.trim()).find((l) => l.startsWith('openmoat cloud enrol')) ?? null;
  const pair = enrol === null ? undefined : /--pair\s+(\S+)/.exec(enrol)?.[1];
  const step = (n: number, title: string, line: string | null, note: string, mark?: string) => (
    <div className="ag-step">
      <span className="ag-step-n" aria-hidden="true">
        {n}
      </span>
      <div className="ag-step-body">
        <b>{title}</b>
        {line === null ? <span className="skel ag-skel" /> : <CmdBox lines={[line]} mark={mark} />}
        <span className="ag-note">{note}</span>
      </div>
    </div>
  );
  return (
    <section className="ag-setup" aria-labelledby="om-ag-setup">
      <div className="ag-setup-head">
        <span className="ag-setup-icon" aria-hidden="true">
          <Icon name="agents" size={22} strokeWidth={1.75} />
        </span>
        <div className="ag-setup-titles">
          <h2 id="om-ag-setup">{s.title}</h2>
          <span>{s.body(p)}</span>
        </div>
        <div className="ag-os">
          <Seg label={s.os} value={os} onChange={setOs} choices={OSES.map((o) => ({ value: o, label: s.oses[o] }))} />
        </div>
      </div>
      {step(1, s.install(p), INSTALL[os], s.installNote)}
      {step(2, s.protect, m.initFix, s.protectNote)}
      {step(3, s.connect, enrol, s.connectNote, pair)}
      <div className="ag-wait" role="status">
        <i aria-hidden="true" />
        <span className="grow">{s.waiting}</span>
        {guide !== null && (
          <a href={guide} target="_blank" rel="noreferrer">
            {s.help}
          </a>
        )}
      </div>
      <div className="ag-works">
        <span>{s.worksWith}</span>
        <div>
          {hosts.agents.map((h) => (
            <span key={h.id}>{h.name}</span>
          ))}
        </div>
      </div>
    </section>
  );
}

export default function AgentsPage() {
  const { mode } = useConsoleConfig();
  const p = useProduct();
  const to = usePath();
  const now = useNow(30_000);
  const q = useInventory();
  const [search, setSearch] = useState('');
  const [machine, setMachine] = useState('all');
  const [agent, setAgent] = useState('all');
  const [status, setStatus] = useState<AgentStatus | 'all'>('all');
  const page = q.data;
  const all = page?.items;
  const needle = search.trim().toLowerCase();
  const rows = all?.filter(
    (r) =>
      (needle === '' || r.agent.toLowerCase().includes(needle) || r.machine.toLowerCase().includes(needle)) &&
      (machine === 'all' || r.machine === machine) &&
      (agent === 'all' || r.agent === agent) &&
      (status === 'all' || agentStatus(r) === status),
  );
  const count = (values: readonly string[]) => [...new Set(values)].sort().map((v) => ({ value: v, label: v, n: values.filter((x) => x === v).length }));
  const c = page?.counts;
  const cloud = mode === 'cloud';
  const machinesOf = (list: readonly InventoryRow[]) => new Set(list.map((r) => r.machine)).size;
  const fixes = (all ?? []).filter((r) => agentStatus(r) !== 'protected').length;
  const setup = cloud && all?.length === 0;

  if (setup) {
    return (
      <div className="page">
        <div className="ag-head">
          <h1 className="h1">{m.title}</h1>
          <span className="sub">{m.setup.sub}</span>
        </div>
        <Setup />
      </div>
    );
  }

  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          {all !== undefined && all.length > 0 && (
            <p className="sub">
              {m.summary(all.length, machinesOf(all))}
              {fixes > 0 && (
                <>
                  {' · '}
                  <span className="ag-warn">{m.needFix(fixes)}</span>
                </>
              )}
              {page !== undefined && page.latestInventoryAt !== null && ` · ${m.lastReport(formatAgo(page.latestInventoryAt, now))}`}
            </p>
          )}
        </div>
      </div>
      <div className="filter-bar">
        <SearchBox label={m.searchLabel} placeholder={m.search} value={search} onChange={setSearch} />
        {cloud && <FilterMenu name={m.filters.machine} icon="machine" value={machine} onChange={setMachine} options={count((all ?? []).map((r) => r.machine))} />}
        <FilterMenu name={m.filters.agent} icon="agent" value={agent} onChange={setAgent} options={count((all ?? []).map((r) => r.agent))} />
        <FilterMenu
          name={m.filters.status}
          icon="status"
          value={status}
          onChange={(v) => setStatus(v as AgentStatus | 'all')}
          options={AGENT_STATUSES.map((s) => ({ value: s, label: m.status[s], n: (all ?? []).filter((r) => agentStatus(r) === s).length }))}
        />
      </div>
      {c && (
        <div className="ag-views" role="group" aria-label={m.views.label}>
          <span className="on" aria-current="true">
            {m.views.agents}
            <em>{c.installs}</em>
          </span>
          <Link to={to('mcp')}>
            {m.views.mcp}
            <em>{c.mcpServers}</em>
          </Link>
          <span>
            {m.views.hooks}
            <em>{c.hooks}</em>
          </span>
        </div>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : all?.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="agents" title={m.empty.title} body={m.empty.body} />
        </div>
      ) : (
        <section className="ag-tbl">
          <table>
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{m.cols.agent}</th>
                <th scope="col">{m.cols.machine}</th>
                <th scope="col">{m.cols.status}</th>
                <th scope="col">{m.cols.protection}</th>
                <th scope="col">{m.cols.mcp}</th>
                <th scope="col">{m.cols.used}</th>
                <th scope="col">
                  <span className="sr-only">{m.cols.open}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 ? (
                <tr>
                  <td colSpan={7} className="empty-row">
                    {m.noMatch}
                  </td>
                </tr>
              ) : (
                rows.map((r) => {
                  const s = agentStatus(r);
                  // Machine pages are addressed by the machine's id; the name only from a
                  // server that does not send the id yet.
                  const machinePath = `machines/${encodeURIComponent(cloud ? (r.machineId ?? r.machine) : 'local')}`;
                  const protection = to(`${machinePath}/protection`);
                  return (
                    <tr key={r.id}>
                      <td>
                        <span className="ag-two">
                          <b>{r.agent}</b>
                          {r.version !== null && <span className="ag-sub">{m.version(r.version)}</span>}
                        </span>
                      </td>
                      <td>
                        <Link {...identProps(r.machine, 'cell-link')} to={to(machinePath)}>
                          {r.machine}
                        </Link>
                      </td>
                      <td>
                        <span className={`ag-status ${STATUS_DOT[s]}`}>{m.status[s]}</span>
                      </td>
                      <td>
                        <ProtectionCell r={r} p={p} />
                      </td>
                      <td>{r.mcp.servers === 0 ? common.none : m.servers(r.mcp.servers)}</td>
                      <td className="ag-sub-c">{common.none}</td>
                      <td>
                        <Link className="ag-open" to={protection} aria-label={m.open(r.agent, r.machine)}>
                          ›
                        </Link>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
          <div className="ag-foot">{m.foot(rows.length, machinesOf(rows))}</div>
        </section>
      )}
    </div>
  );
}
