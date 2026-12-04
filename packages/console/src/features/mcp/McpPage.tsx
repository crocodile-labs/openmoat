// MCP servers (MCP-Governance). Locally: the servers this machine's agents load and the
// definitions it pinned, and a changed tool with the command that accepts it there. In
// Cloud, with `teamAllowlist`: the team's allowlist, the servers waiting for a decision,
// and (with `markMcpApproved`) "Mark as approved for the team". A team decision changes
// the team's record only: every machine still pins the server and accepts a changed
// definition itself, with `openmoat mcp accept`, and the page says so beside every one.

import { useState } from 'react';
import { Link } from 'react-router';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { CommandBox } from '../../components/CommandBox';
import { ConflictNotice } from '../../components/ConflictNotice';
import { DataTable } from '../../components/DataTable';
import { Tabs } from '../../components/Filters';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { conflictOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useDecideMcp, useMcpServers, useReloadMcp } from '../../data/hooks';
import type { McpDecisionInput, McpServer } from '../../data/types';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { MCP_ACCEPT, digestLabel, hexPrefix, keyed, serverLabel } from '../../lib/ids';
import { formatAgo, formatCount, formatHm } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

type Tab = 'pending' | 'allowed' | 'blocked' | 'changes';

/** A decision the person is about to record, and what was sent for it. */
interface Pending {
  readonly input: McpDecisionInput;
  readonly label: string;
  readonly explain: string;
  /** The server as the page names it. */
  readonly name: string;
  readonly version: number;
  readonly key: string;
}

type Ask = Omit<Pending, 'version' | 'key' | 'name'>;

function stateOf(s: McpServer): { tone: Tone; text: string } {
  if (s.team?.decision === 'blocked') return { tone: 'bad', text: m.state.blocked };
  if (s.team?.decision === 'pending') return { tone: 'warn', text: m.state.pending };
  if (s.state === 'changed') return { tone: 'warn', text: m.state.changed };
  if (s.state === 'not-pinned') return { tone: 'grey', text: m.state['not-pinned'] };
  return { tone: 'ok', text: m.state.matches };
}

function acceptCommand(s: McpServer): string {
  return s.server.name === null ? MCP_ACCEPT : `${MCP_ACCEPT} ${s.server.name}`;
}

/** The confirmation of one team decision, and what came of it. */
function Decide({ pending, onCancel, onDone }: { readonly pending: Pending; readonly onCancel: () => void; readonly onDone: () => void }) {
  const decide = useDecideMcp();
  const reload = useReloadMcp();
  const now = useNow(30_000);
  const [version, setVersion] = useState(pending.version);
  const conflict = conflictOf(decide.error);
  const send = (ifVersion: number): void => decide.mutate({ decision: pending.input, ifVersion, idempotencyKey: `${pending.key}:${ifVersion}` }, { onSuccess: onDone });
  return (
    <div className="col">
      {conflict ? (
        <ConflictNotice
          conflict={conflict}
          now={now}
          pending={decide.isPending}
          onReview={() => {
            decide.reset();
            void reload();
            onCancel();
          }}
          onKeepMine={() => {
            const next = conflict.version ?? version;
            setVersion(next);
            send(next);
          }}
        />
      ) : (
        <div className="bn warn" role="alertdialog" aria-label={pending.label}>
          <span className="grow">
            <b>{m.confirm.question(pending.label, pending.name)}</b> {pending.explain}
          </span>
          <Button variant="secondary" className="btn-sm" onClick={onCancel} disabled={decide.isPending}>
            {m.confirm.cancel}
          </Button>
          <Button className="btn-sm" pending={decide.isPending} onClick={() => send(version)}>
            {m.confirm.yes}
          </Button>
        </div>
      )}
      {decide.isError && !conflict && (
        <Banner tone="bad" role="alert">
          <span>{m.result.failed}</span>
        </Banner>
      )}
    </div>
  );
}

function resultText(input: McpDecisionInput, server: string, person: string | null): { title: string; note?: string } {
  switch (input.decision) {
    case 'allow':
      return { title: m.result.allowed(server, input.scope === 'org' ? m.org : m.person(person ?? '')), note: m.result.allowedNote };
    case 'block':
      return { title: m.result.blocked(server) };
    case 'approve-change':
      return { title: m.result.approvedChange(server), note: m.result.approvedNote };
    case 'keep-blocked':
      return { title: m.result.keptBlocked(server) };
  }
}

function PendingCard({ s, onAsk, busy }: { readonly s: McpServer; readonly onAsk: (p: Ask) => void; readonly busy: boolean }) {
  const { capabilities } = useConsoleConfig();
  const now = useNow(30_000);
  const label = serverLabel(s.server);
  return (
    <section className="card col mcp-card" aria-label={label}>
      <div className="row">
        <span className="inbox-icon warn" aria-hidden="true">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
            <path d="M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4" />
          </svg>
        </span>
        <div className="col grow">
          <span className="mono strong">{label}</span>
          {s.added && (
            <span className="sm">
              {s.server.name !== null ? m.sharedBy(s.added.machine) : m.hashOnly(s.added.machine)}
              <span className="mono">{s.launch === null ? common.none : keyed('cmd', s.launch)}</span>
            </span>
          )}
        </div>
        <Pill tone="warn">{m.pending}</Pill>
      </div>
      <dl className="kv">
        {s.added && (
          <>
            <div>
              <dt>{m.kv.added}</dt>
              <dd>{m.kv.addedValue(s.added.person, formatAgo(s.added.at, now))}</dd>
            </div>
            <div>
              <dt>{m.kv.where}</dt>
              <dd>
                <span className="mono">{s.added.machine}</span> · {s.added.agent}
              </dd>
            </div>
          </>
        )}
        <div>
          <dt>{m.kv.tools}</dt>
          <dd>{s.pin ? m.kv.toolsValue(s.pin.tools, digestLabel(s.pin.definition)) : common.none}</dd>
        </div>
        <div>
          <dt>{m.kv.reaches}</dt>
          <dd>{s.reaches === null ? common.none : s.reaches === 'any' ? m.kv.anyHost : <span className="mono">{`${keyed('host', s.reaches.host, 4)}…`}</span>}</dd>
        </div>
      </dl>
      {capabilities.teamAllowlist && (
        <div className="row">
          <Button disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'allow', scope: 'org' }, label: m.allowOrg, explain: m.confirm.allowOrg })}>
            {m.allowOrg}
          </Button>
          <Button variant="secondary" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'allow', scope: 'person' }, label: m.allowPerson, explain: m.confirm.allowPerson })}>
            {m.allowPerson}
          </Button>
          <Button variant="danger-outline" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'block' }, label: m.block, explain: m.confirm.block })}>
            {m.block}
          </Button>
        </div>
      )}
    </section>
  );
}

function ChangeCard({ s, onAsk, busy }: { readonly s: McpServer; readonly onAsk: (p: Ask) => void; readonly busy: boolean }) {
  const { mode, capabilities } = useConsoleConfig();
  const c = s.change;
  if (!c) return null;
  const label = serverLabel(s.server);
  const ch = m.changed;
  return (
    <section className="card col mcp-card" aria-label={`${ch.title}: ${label}`}>
      <div className="row">
        <h2 className="h2">{ch.title}</h2>
        <Pill tone="warn" className="push">
          {ch.holding(c.holding)}
        </Pill>
      </div>
      <span className="sm mono">{ch.line(label, `${keyed('tool', c.tool, 4)}…`, hexPrefix(c.pinned), hexPrefix(c.seen), formatHm(c.at))}</span>
      {mode === 'cloud' && (
        <div className="row">
          <span>
            <b>1</b> <span className="sm">{ch.tool}</span>
          </span>
          <span>
            <b>{formatCount(c.holding)}</b> <span className="sm">{ch.holdingCount}</span>
          </span>
          <span>
            <b>{formatCount(c.accepted)}</b> <span className="sm">{ch.accepted}</span>
          </span>
        </div>
      )}
      <span className="sm">{mode === 'cloud' ? ch.hashNote : ch.hashNoteLocal}</span>
      {mode === 'cloud' && capabilities.markMcpApproved && s.team !== null && (
        <div className="row">
          <Button variant="danger" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'keep-blocked' }, label: ch.keepBlocked, explain: m.confirm.keepBlocked })}>
            {ch.keepBlocked}
          </Button>
          <Button variant="secondary" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'approve-change' }, label: ch.markApproved, explain: m.confirm.approveChange })}>
            {ch.markApproved}
          </Button>
        </div>
      )}
      {mode === 'cloud' ? (
        <p className="sm accept-note" data-testid="accept-note">
          {ch.acceptNote} <span className="mono">{MCP_ACCEPT}</span> {ch.acceptNoteEnd}
        </p>
      ) : (
        <div className="col accept-note" data-testid="accept-note">
          <span className="sm">{ch.acceptHere}</span>
          <CommandBox lines={[{ command: acceptCommand(s) }]} label={ch.acceptHere} />
        </div>
      )}
    </section>
  );
}

function ServerTable({ items }: { readonly items: readonly McpServer[] }) {
  const { mode } = useConsoleConfig();
  const t = m.table;
  return (
    <section className="card card-flush" aria-labelledby="om-allowlist">
      <div className="row card-bar">
        <h2 className="h2" id="om-allowlist">
          {mode === 'cloud' ? t.titleCloud : t.titleLocal}
        </h2>
        <span className="sm push">{mode === 'cloud' ? t.sub : t.subLocal}</span>
      </div>
      <DataTable<McpServer>
        caption={t.caption}
        rows={items}
        rowKey={(s) => s.server.id}
        empty={m.empty}
        columns={[
          { key: 'server', header: t.server, className: 'mono', cell: (s) => serverLabel(s.server) },
          { key: 'pin', header: t.pin, className: 'mono', cell: (s) => (s.pin ? digestLabel(s.pin.definition) : common.none) },
          { key: 'tools', header: t.tools, cell: (s) => (s.pin ? t.toolsValue(s.pin.tools) : common.none) },
          { key: 'machines', header: t.machines, className: 'mono', cell: (s) => formatCount(s.machines) },
          {
            key: 'state',
            header: t.state,
            cell: (s) => {
              const st = stateOf(s);
              return <Pill tone={st.tone}>{st.text}</Pill>;
            },
          },
        ]}
      />
    </section>
  );
}

export default function McpPage() {
  const { mode, capabilities } = useConsoleConfig();
  const q = useMcpServers();
  const to = usePath();
  const [tab, setTab] = useState<Tab>('pending');
  const [asking, setAsking] = useState<Pending | null>(null);
  const [done, setDone] = useState<{ title: string; note?: string } | null>(null);
  const page = q.data;
  const team = mode === 'cloud' && capabilities.teamAllowlist;
  const items = page?.items ?? [];
  const pending = items.filter((s) => s.team?.decision === 'pending');
  const allowed = items.filter((s) => s.team === null || s.team.decision === 'allowed');
  const blocked = items.filter((s) => s.team?.decision === 'blocked');
  const changes = items.filter((s) => s.change !== null && s.team?.decision !== 'blocked');
  const ask = (s: McpServer) => (p: Ask) => {
    setDone(null);
    setAsking({ ...p, name: serverLabel(s.server), version: s.team?.version ?? 0, key: newIdempotencyKey() });
  };
  const personOf = (id: string): string | null => items.find((x) => x.server.id === id)?.added?.person ?? null;
  const decided = asking ? (
    <Decide
      key={asking.key}
      pending={asking}
      onCancel={() => setAsking(null)}
      onDone={() => {
        setDone(resultText(asking.input, asking.name, personOf(asking.input.server)));
        setAsking(null);
      }}
    />
  ) : null;
  const busy = asking !== null;
  const changeCards =
    changes.length === 0 ? (
      <section className="card col">
        <h2 className="h2">{m.changed.title}</h2>
        <p className="sm">{m.changed.none}</p>
        <p className="sm accept-note" data-testid="accept-note">
          {m.changed.acceptNote} <span className="mono">{MCP_ACCEPT}</span> {m.changed.acceptNoteEnd}
        </p>
      </section>
    ) : (
      changes.map((s) => <ChangeCard key={s.server.id} s={s} onAsk={ask(s)} busy={busy} />)
    );
  const left = !team ? (
    changeCards
  ) : tab === 'pending' ? (
    pending.length === 0 ? (
      <section className="card">
        <p className="sm">{m.noPending}</p>
      </section>
    ) : (
      pending.map((s) => <PendingCard key={s.server.id} s={s} onAsk={ask(s)} busy={busy} />)
    )
  ) : tab === 'allowed' ? (
    <ServerTable items={allowed} />
  ) : tab === 'blocked' ? (
    <ServerTable items={blocked} />
  ) : (
    changeCards
  );
  const right = !team ? (
    <ServerTable items={items} />
  ) : tab === 'changes' ? (
    <ServerTable items={allowed} />
  ) : (
    <>
      {changeCards}
      {tab === 'pending' && <ServerTable items={allowed} />}
    </>
  );
  return (
    <div className="page page-snug">
      <PageHeader
        title={team ? m.title : m.titleLocal}
        sub={team ? m.sub : m.subLocal}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/solutions/mcp-servers/' }}
        actions={
          <Link className="btn2" to={to('agents')}>
            {m.importFromMachines}
          </Link>
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="grid2">
          <SkeletonBlock lines={7} />
          <SkeletonBlock lines={7} />
        </div>
      )}
      {page && (
        <>
          {team && (
            <div className="row">
              <Tabs
                label={m.tabs}
                value={tab}
                onChange={setTab}
                choices={[
                  { value: 'pending', label: m.tab.pending, count: <span className="pill warn xs">{formatCount(pending.length)}</span> },
                  { value: 'allowed', label: m.tab.allowed, count: formatCount(allowed.length) },
                  { value: 'blocked', label: m.tab.blocked, count: formatCount(blocked.length) },
                  { value: 'changes', label: m.tab.changes, count: formatCount(changes.length) },
                ]}
              />
              {page.unknownServers !== null && (
                <span className="sm push">
                  {m.unknown} <b>{m.unknownValue[page.unknownServers]}</b>
                </span>
              )}
            </div>
          )}
          {decided}
          {done && (
            <Banner tone="ok" role="status">
              <span>
                <b>{done.title}</b> {done.note}
              </span>
            </Banner>
          )}
          <div className="grid2 mcp-grid">
            <div className="col">{left}</div>
            <div className="col">{right}</div>
          </div>
        </>
      )}
    </div>
  );
}
