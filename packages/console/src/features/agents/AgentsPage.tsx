// Agent inventory (Agent-Inventory): every agent install on every machine, its
// protection score, whether OpenMoat's hook is pinned or drifted, and what else is in
// its configuration. Each fix is a command on the machine; the console runs nothing.

import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { ScoreMeter } from '../../components/charts/Meters';
import { DataTable } from '../../components/DataTable';
import type { Column } from '../../components/DataTable';
import { Tabs } from '../../components/Filters';
import { KpiSkeleton, KpiTile } from '../../components/KpiTile';
import { Menu } from '../../components/Menu';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { Toggle } from '../../components/Toggle';
import { useInventory } from '../../data/hooks';
import type { HookState, InventoryRow, Protection } from '../../data/types';
import { copyText } from '../../lib/clipboard';
import { useConsoleConfig, usePath } from '../../lib/config';
import { FIX_COMMAND, hexPrefix } from '../../lib/ids';
import { formatCount, formatDayTime } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

type Tab = 'configs' | 'mcp' | 'hooks';

const HOOK_TONE: Record<HookState, Tone> = { pinned: 'ok', drift: 'warn', 'not-trusted': 'warn', missing: 'bad' };
const PROTECTION_TONE: Record<Protection, Tone> = { 'hook-and-os-sandbox': 'ok', 'openmoat-run': 'ok', 'hook-only': 'warn', none: 'bad' };

function FilterMenu<V extends string>({ label, value, values, words, onChange }: { readonly label: string; readonly value: V | 'all'; readonly values: readonly V[]; readonly words?: (v: V) => string; readonly onChange: (v: V | 'all') => void }) {
  const word = (v: V): string => (words ? words(v) : v);
  return (
    <Menu
      label={label}
      buttonClassName="btn2 filter-menu"
      button={
        <>
          {value === 'all' ? m.filters.all(label) : m.filters.one(label, word(value))} <span aria-hidden="true">⌄</span>
        </>
      }
      items={[
        { key: 'all', label: m.filters.all(label), checked: value === 'all', onSelect: () => onChange('all') },
        ...values.map((x) => ({ key: x, label: word(x), checked: x === value, onSelect: () => onChange(x) })),
      ]}
    />
  );
}

function ManifestCell({ hash, onCopied }: { readonly hash: string | null; readonly onCopied: (short: string) => void }) {
  if (hash === null) return <span className="mono faint">{common.none}</span>;
  const short = hexPrefix(hash, 6);
  return (
    <span className="row manifest">
      <span className="mono">{short}</span>
      <button type="button" className="icon-btn sm" aria-label={m.copyManifest} onClick={() => void copyText(hash).then((ok) => ok && onCopied(short))}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M8 8h12v12H8zM4 16V4h12" />
        </svg>
      </button>
    </span>
  );
}

export default function AgentsPage() {
  const { mode, capabilities, onAction } = useConsoleConfig();
  const q = useInventory();
  const to = usePath();
  const [tab, setTab] = useState<Tab>('configs');
  const [device, setDevice] = useState<string>('all');
  const [agent, setAgent] = useState<string>('all');
  const [protection, setProtection] = useState<Protection | 'all'>('all');
  const [driftOnly, setDriftOnly] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);
  const page = q.data;
  const all = page?.items ?? [];
  const c = page?.counts;
  const rows = page?.items.filter(
    (a) => (device === 'all' || a.machine === device) && (agent === 'all' || a.agent === agent) && (protection === 'all' || a.protection === protection) && (!driftOnly || a.hook === 'drift'),
  );
  const machineCell: Column<InventoryRow> = { key: 'machine', header: m.cols.machine, className: 'mono', cell: (a) => a.machine };
  const agentCell: Column<InventoryRow> = {
    key: 'agent',
    header: m.cols.agent,
    cell: (a) => (
      <>
        <b>{a.agent}</b> {a.version !== null && <span className="sm">{a.version}</span>}
      </>
    ),
  };
  const columns: Record<Tab, readonly Column<InventoryRow>[]> = {
    configs: [
      machineCell,
      agentCell,
      {
        key: 'config',
        header: m.cols.config,
        cell: (a) =>
          a.config === null ? (
            common.none
          ) : (
            <>
              <span className="mono">{a.config.file}</span> <span className="sm">· {m.scope[a.config.scope]}</span>
            </>
          ),
      },
      { key: 'prot', header: m.cols.protection, cell: (a) => <Pill tone={PROTECTION_TONE[a.protection]}>{m.protection[a.protection]}</Pill> },
      {
        key: 'score',
        header: m.cols.score,
        cell: (a) =>
          a.score === null ? (
            common.none
          ) : (
            <span className="row score-cell">
              <ScoreMeter value={a.score} label={m.score(a.score)} />
              <span className="mono">{a.score}</span>
            </span>
          ),
      },
      { key: 'hook', header: m.cols.hook, cell: (a) => <Pill tone={HOOK_TONE[a.hook]}>{common.hook[a.hook]}</Pill> },
      { key: 'other', header: m.cols.other, className: 'n mono', cell: (a) => formatCount(a.otherHooks) },
      { key: 'mcp', header: m.cols.mcp, className: 'n mono', cell: (a) => formatCount(a.mcp.servers) },
      { key: 'manifest', header: m.cols.manifest, cell: (a) => <ManifestCell hash={a.manifest} onCopied={setCopied} /> },
    ],
    mcp: [
      machineCell,
      agentCell,
      { key: 'servers', header: m.cols.servers, className: 'n mono', cell: (a) => formatCount(a.mcp.servers) },
      { key: 'pinned', header: m.cols.pinned, className: 'n mono', cell: (a) => formatCount(a.mcp.pinned) },
      { key: 'notPinned', header: m.cols.notPinned, className: 'n mono', cell: (a) => formatCount(a.mcp.servers - a.mcp.pinned) },
    ],
    hooks: [
      machineCell,
      agentCell,
      { key: 'hook', header: m.cols.hook, cell: (a) => <Pill tone={HOOK_TONE[a.hook]}>{common.hook[a.hook]}</Pill> },
      { key: 'other', header: m.cols.otherHooks, className: 'n mono', cell: (a) => formatCount(a.otherHooks) },
      {
        key: 'fix',
        header: m.cols.fix,
        className: 'mono small',
        cell: (a) => (a.hook === 'missing' ? FIX_COMMAND.unprotected : a.hook === 'not-trusted' ? FIX_COMMAND['not-trusted'] : a.hook === 'drift' ? FIX_COMMAND.drift : common.none),
      },
    ],
  };
  const k = m.kpi;
  return (
    <div className="page">
      <PageHeader
        title={m.title}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        sub={page ? (page.latestInventoryAt !== null ? `${m.sub} · ${m.latest(formatDayTime(page.latestInventoryAt))}` : m.sub) : m.sub}
        actions={
          <>
            {capabilities.exportData && (
              <Button variant="secondary" onClick={() => onAction({ type: 'export', screen: 'inventory' })}>
                {m.export}
              </Button>
            )}
            {mode === 'cloud' && (
              <Link className="btn" to={to('connect')}>
                {m.protect}
              </Link>
            )}
          </>
        }
      />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <div className="grid4">
            {c ? (
              <>
                <KpiTile label={k.installs} value={formatCount(c.installs)} foot={k.installsFoot(formatCount(c.machines))} />
                <KpiTile label={k.sandboxed} value={formatCount(c.sandboxed)} foot={k.sandboxedFoot(c.installs > 0 ? `${Math.round((c.sandboxed / c.installs) * 100)}%` : common.none)} />
                <KpiTile label={k.unprotected} value={formatCount(c.unprotected)} foot={k.fix(FIX_COMMAND.unprotected)} {...(c.unprotected > 0 ? { tone: 'bad' as const } : {})} />
                <KpiTile label={k.drift} value={formatCount(c.drift)} foot={k.fix(FIX_COMMAND.drift)} {...(c.drift > 0 ? { tone: 'warn' as const } : {})} />
              </>
            ) : (
              Array.from({ length: 4 }, (_, i) => <KpiSkeleton key={i} />)
            )}
          </div>
          <div className="col">
            <Tabs
              label={m.tabs}
              value={tab}
              onChange={setTab}
              choices={[
                { value: 'configs', label: m.tab.configs, count: <span className="pill warn xs">{c ? formatCount(c.installs) : '…'}</span> },
                { value: 'mcp', label: m.tab.mcp, count: <span className="pill grey xs">{c ? formatCount(c.mcpServers) : '…'}</span> },
                { value: 'hooks', label: m.tab.hooks, count: <span className="pill grey xs">{c ? formatCount(c.hooks) : '…'}</span> },
              ]}
            />
            <div className="row toolbar-wrap">
              <FilterMenu label={m.filters.device} value={device} values={[...new Set(all.map((a) => a.machine))]} onChange={setDevice} />
              <FilterMenu label={m.filters.agent} value={agent} values={[...new Set(all.map((a) => a.agent))]} onChange={setAgent} />
              <FilterMenu<Protection> label={m.filters.protection} value={protection} values={['hook-and-os-sandbox', 'openmoat-run', 'hook-only', 'none']} words={(p) => m.protection[p]} onChange={setProtection} />
              <Toggle label={m.filters.driftOnly} checked={driftOnly} onChange={setDriftOnly} />
              <span className="sm push">{m.scoreHint}</span>
            </div>
            {copied !== null && (
              <p className="sm allow-text" role="status">
                {m.copied(copied)}
              </p>
            )}
            <section className="card card-flush">
              <DataTable<InventoryRow>
                caption={tab === 'configs' ? m.caption : tab === 'mcp' ? m.captionMcp : m.captionHooks}
                rows={rows}
                loading={q.isPending}
                skeletonRows={7}
                rowKey={(a) => a.id}
                empty={m.empty}
                columns={columns[tab]}
              />
            </section>
          </div>
        </>
      )}
    </div>
  );
}
