// Agents (F-5-14): every agent install, its protection score, our hook, other tools'
// hooks, MCP count and drift; the Protection column opens the machine's Protection tab
// (F-5-18). The agents OpenMoat installs into come from the facts (hosts.json).

import hosts from '@openmoat/facts/hosts.json';
import { useState } from 'react';
import { Link } from 'react-router';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { PlannedButton } from '../../components/Planned';
import { KpiStrip, LoadingRows, Panel, Select, StateBlock, identProps } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { Toggle } from '../../components/Toggle';
import { useInventory } from '../../data/hooks';
import type { Protection } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const PROTECTIONS: readonly Protection[] = ['hook-and-os-sandbox', 'openmoat-run', 'hook-only', 'none'];
const INSTALLABLE = hosts.agents.filter((a) => a.installable);
const THROUGH = hosts.agents.filter((a) => !a.installable && a.speaks !== null);

export default function AgentsPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const p = useProduct();
  const to = usePath();
  const q = useInventory();
  const [device, setDevice] = useState('all');
  const [agent, setAgent] = useState('all');
  const [protection, setProtection] = useState<Protection | 'all'>('all');
  const [driftOnly, setDriftOnly] = useState(false);
  const page = q.data;
  const all = page?.items;
  const rows = all?.filter((r) => (device === 'all' || r.machine === device) && (agent === 'all' || r.agent === agent) && (protection === 'all' || r.protection === protection) && (!driftOnly || r.hook === 'drift'));
  const devices = [...new Set((all ?? []).map((r) => r.machine))].sort();
  const agents = [...new Set((all ?? []).map((r) => r.agent))].sort();
  const c = page?.counts;
  const cloud = mode === 'cloud';
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{cloud ? m.sub : m.subLocal}</p>
        </div>
        {cloud && (
          <div className="row">
            {capabilities.exportData ? (
              <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'inventory' })}>
                {m.export}
              </Button>
            ) : (
              <PlannedButton label={m.export} />
            )}
            <Link className="btn" to={to('connect')}>
              {m.protect}
            </Link>
          </div>
        )}
      </div>
      {c && c.installs > 0 && (
        <KpiStrip
          label={m.title}
          cells={[
            { value: formatCount(c.installs), label: m.kpi.installs, sub: m.kpi.installsFoot(c.machines) },
            { value: formatCount(c.sandboxed), label: m.kpi.sandboxed, sub: `${Math.round((c.sandboxed / c.installs) * 100)}%` },
            { value: formatCount(c.unprotected), label: m.kpi.unprotected, sub: m.kpi.fix(m.initFix) },
            { value: formatCount(c.drift), label: m.kpi.drift, sub: m.kpi.fix(m.acceptFix) },
            { value: formatCount(c.mcpServers), label: m.kpi.mcp },
            { value: formatCount(c.hooks), label: m.kpi.hooks },
          ]}
        />
      )}
      <div className="bar-tools">
        {cloud && (
          <>
            <label className="sr-only" htmlFor="om-a-device">
              {m.filters.device}
            </label>
            <Select id="om-a-device"  value={device} onChange={(e) => setDevice(e.target.value)}>
              <option value="all">{m.filters.all(m.filters.device)}</option>
              {devices.map((d) => (
                <option key={d}>{d}</option>
              ))}
            </Select>
          </>
        )}
        <label className="sr-only" htmlFor="om-a-agent">
          {m.filters.agent}
        </label>
        <Select id="om-a-agent"  value={agent} onChange={(e) => setAgent(e.target.value)}>
          <option value="all">{m.filters.all(m.filters.agent)}</option>
          {agents.map((a) => (
            <option key={a}>{a}</option>
          ))}
        </Select>
        <label className="sr-only" htmlFor="om-a-prot">
          {m.filters.protection}
        </label>
        <Select id="om-a-prot"  value={protection} onChange={(e) => setProtection(e.target.value as Protection | 'all')}>
          <option value="all">{m.filters.all(m.filters.protection)}</option>
          {PROTECTIONS.map((x) => (
            <option key={x} value={x}>
              {common.protection[x]}
            </option>
          ))}
        </Select>
        <Toggle label={m.filters.driftOnly} checked={driftOnly} onChange={setDriftOnly} />
        <span className="grow" />
        <span className="meta">{m.scoreHint}</span>
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !rows ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : all?.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="agents" title={m.empty.title} body={m.empty.body} action={cloud ? <Link to={to('connect')}>{m.protect}</Link> : undefined} />
        </div>
      ) : (
        <div className="card flush">
          <table className="tbl dense">
            <caption className="sr-only">{m.caption}</caption>
            <thead>
              <tr>
                <th scope="col">{m.cols.machine}</th>
                <th scope="col">{m.cols.agent}</th>
                <th scope="col">{m.cols.config}</th>
                <th scope="col">{m.cols.protection}</th>
                <th scope="col" className="n">{m.cols.score}</th>
                <th scope="col">{m.cols.hook}</th>
                <th scope="col" className="n">{m.cols.other}</th>
                <th scope="col" className="n">{m.cols.mcp}</th>
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 ? (
                <tr>
                  <td colSpan={8} className="empty-row">
                    {m.noMatch}
                  </td>
                </tr>
              ) : (
                rows.map((r) => (
                  <tr key={r.id}>
                    <td>
                      <Link {...identProps(r.machine, 'cell-link strong')} to={to(`machines/${encodeURIComponent(cloud ? r.machine : 'local')}`)}>
                        {r.machine}
                      </Link>
                    </td>
                    <td>{r.version === null ? r.agent : `${r.agent} ${r.version}`}</td>
                    <td className="meta">{r.config === null ? common.none : `${r.config.file} · ${m.scope[r.config.scope]}`}</td>
                    <td>
                      <Link to={to(`machines/${encodeURIComponent(cloud ? r.machine : 'local')}/protection`)}>{m.protection[r.protection]}</Link>
                    </td>
                    <td className="n">{r.score ?? common.none}</td>
                    <td>
                      <Pill tone={r.hook === 'pinned' ? 'ok' : r.hook === 'missing' ? 'bad' : 'warn'}>{common.hook[r.hook]}</Pill>
                    </td>
                    <td className="n">{r.otherHooks}</td>
                    <td className="n">{r.mcp.servers}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
      <Panel title={m.hosts(p)}>
        <div className="row g6 wrap">
          {INSTALLABLE.map((h) => (
            <span key={h.id} className="pill line">
              {h.name}
            </span>
          ))}
        </div>
        {THROUGH.map((h) => (
          <p key={h.id} className="meta note-10">
            {m.hostsNote(h.name, hosts.agents.find((a) => a.id === h.speaks)?.name ?? h.speaks ?? '')}
          </p>
        ))}
      </Panel>
    </div>
  );
}
