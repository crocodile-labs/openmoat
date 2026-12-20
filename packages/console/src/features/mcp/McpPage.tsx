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
import { ConflictNotice } from '../../components/ConflictNotice';
import { CmdBox, CmdText, IconTile, LoadingRows, Seg, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { conflictOf } from '../../data/ConsoleData';
import { newIdempotencyKey, useDecideMcp, useMcpServers, useReloadMcp } from '../../data/hooks';
import type { McpDecisionInput, McpServer } from '../../data/types';
import { useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { MCP_ACCEPT, digestLabel, hexPrefix, keyed, serverLabel } from '../../lib/ids';
import { formatAgo, formatCount, formatHm } from '../../lib/format';
import { useUrlFilters } from '../../lib/urlState';
import type { UrlFilter } from '../../lib/urlState';
import { common } from '../../messages';
import { m } from './messages';
import './mcp.css';

type Tab = 'pending' | 'allowed' | 'blocked' | 'changes';

/** The tab is in the address (`?tab=changes`), so the inbox's "Compare" opens the changed definitions. */
const TAB_FILTER = { tab: { key: 'tab', fallback: 'pending', allowed: ['pending', 'allowed', 'blocked', 'changes'] } } as const satisfies Record<string, UrlFilter<Tab>>;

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
  const can = useCan();
  const now = useNow(30_000);
  const label = serverLabel(s.server);
  return (
    <section className="card col mcp-card" aria-label={label}>
      <div className="row">
        <IconTile icon="mcp" />
        <div className="col grow g0">
          <span className="row">
            <span className="mono strong">{label}</span>
            <Pill tone="warn">{m.pending}</Pill>
          </span>
          {s.added && (
            <span className="meta">
              {s.server.name !== null ? m.sharedBy(s.added.machine) : m.hashOnly(s.added.machine)}
              <span className="mono">{s.launch === null ? common.none : keyed('cmd', s.launch)}</span>
            </span>
          )}
        </div>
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
      {capabilities.teamAllowlist && can('mcp.govern') && (
        <div className="row">
          <Button variant="secondary" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'allow', scope: 'org' }, label: m.allowOrg, explain: m.confirm.allowOrg })}>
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
  const can = useCan();
  const c = s.change;
  if (!c) return null;
  const label = serverLabel(s.server);
  const ch = m.changed;
  return (
    <section className="card col mcp-card" aria-label={`${ch.title}: ${label}`}>
      <div className="row">
        <h2 className="st">{ch.title}</h2>
        <Pill tone="warn" className="push">
          {ch.holding(c.holding)}
        </Pill>
      </div>
      <span className="meta mono">{ch.line(label, `${keyed('tool', c.tool, 4)}…`, hexPrefix(c.pinned), hexPrefix(c.seen), formatHm(c.at))}</span>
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
      {mode === 'cloud' && capabilities.markMcpApproved && can('mcp.govern') && s.team !== null && (
        <div className="row">
          <Button variant="secondary" disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'keep-blocked' }, label: ch.keepBlocked, explain: m.confirm.keepBlocked })}>
            {ch.keepBlocked}
          </Button>
          <Button disabled={busy} onClick={() => onAsk({ input: { server: s.server.id, decision: 'approve-change' }, label: ch.markApproved, explain: m.confirm.approveChange })}>
            {ch.markApproved}
          </Button>
        </div>
      )}
      {mode === 'cloud' ? (
        <p className="sm accept-note" data-testid="accept-note">
          {ch.acceptNote} <CmdText>{MCP_ACCEPT}</CmdText> {ch.acceptNoteEnd}
        </p>
      ) : (
        <div className="col accept-note" data-testid="accept-note">
          <span className="meta">{ch.acceptHere}</span>
          <CmdBox lines={[acceptCommand(s)]} label={ch.acceptHere} />
        </div>
      )}
    </section>
  );
}

/**
 * The servers and their pins, as a machine's MCP servers card draws them: a 48px head with
 * its line, then 40px rows on a grid (Server, Pin, Tools, State; Cloud adds Machines). A
 * state that needs a person reads amber, the rest in the row's ink.
 */
function ServerTable({ items }: { readonly items: readonly McpServer[] }) {
  const { mode } = useConsoleConfig();
  const t = m.table;
  const cloud = mode === 'cloud';
  return (
    <section className="mcp-cd" aria-labelledby="om-allowlist">
      <h2 className="mcp-cd-h" id="om-allowlist">
        {cloud ? t.titleCloud : t.titleLocal}
        <span>{cloud ? t.sub : t.subLocal}</span>
      </h2>
      <div role="table" aria-label={t.caption} className={cx('mcp-tb-wrap', cloud && 'cloud')}>
        <div role="row" className="mcp-tb h">
          <span role="columnheader">{t.server}</span>
          <span role="columnheader">{t.pin}</span>
          <span role="columnheader" className="n">
            {t.tools}
          </span>
          {cloud && (
            <span role="columnheader" className="n">
              {t.machines}
            </span>
          )}
          <span role="columnheader">{t.state}</span>
        </div>
        {items.length === 0 && (
          <div role="row" className="mcp-tb none">
            <span role="cell">{m.empty}</span>
          </div>
        )}
        {items.map((s) => {
          const st = stateOf(s);
          return (
            <div key={s.server.id} role="row" className="mcp-tb">
              <span role="cell" className={cx('mcp-name', s.server.name === null && 'hs')}>
                {serverLabel(s.server)}
              </span>
              <span role="cell" className="mcp-pin">
                {s.pin ? digestLabel(s.pin.definition) : common.none}
              </span>
              <span role="cell" className="n">
                {s.pin ? t.toolsValue(s.pin.tools) : common.none}
              </span>
              {cloud && (
                <span role="cell" className="n">
                  {formatCount(s.machines)}
                </span>
              )}
              <span role="cell" className={cx('mcp-state', st.tone)}>
                {st.text}
              </span>
            </div>
          );
        })}
      </div>
    </section>
  );
}

export default function McpPage() {
  const { mode, capabilities } = useConsoleConfig();
  const q = useMcpServers();
  const to = usePath();
  const [filters, setFilters] = useUrlFilters(TAB_FILTER);
  const tab: Tab = filters.tab;
  const setTab = (next: Tab): void => setFilters({ tab: next });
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
        <h2 className="st">{m.changed.title}</h2>
        <p className="meta">{m.changed.none}</p>
        <p className="meta accept-note" data-testid="accept-note">
          {m.changed.acceptNote} <CmdText>{MCP_ACCEPT}</CmdText> {m.changed.acceptNoteEnd}
        </p>
      </section>
    ) : (
      changes.map((s) => <ChangeCard key={s.server.id} s={s} onAsk={ask(s)} busy={busy} />)
    );
  let body;
  if (!team) {
    body = (
      <>
        {changeCards}
        <ServerTable items={items} />
      </>
    );
  } else if (tab === 'pending') {
    body = (
      <>
        {pending.length === 0 ? (
          <section className="card">
            <p className="meta">{m.noPending}</p>
          </section>
        ) : (
          <div className="mcp-pending">
            {pending.map((s) => (
              <PendingCard key={s.server.id} s={s} onAsk={ask(s)} busy={busy} />
            ))}
          </div>
        )}
        {changeCards}
        <ServerTable items={allowed} />
      </>
    );
  } else if (tab === 'changes') {
    body = changeCards;
  } else {
    body = <ServerTable items={tab === 'allowed' ? allowed : blocked} />;
  }
  return (
    <div className="page mcp-page">
      <div className="mcp-head">
        <h1 className="h1">{team ? m.title : m.titleLocal}</h1>
        <span className="mcp-sub">{team ? m.sub : m.subLocal}</span>
        <span className="grow" />
        {team && (
          <Link className="btn2" to={to('agents')}>
            {m.importFromMachines}
          </Link>
        )}
      </div>
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      )}
      {page && items.length === 0 && (
        <div className="card flush">
          <StateBlock icon="mcp" title={m.emptyTitle} body={m.emptyBody} />
        </div>
      )}
      {page && items.length > 0 && (
        <>
          {team && (
            <div className="bar-tools">
              <Seg
                label={m.tabs}
                value={tab}
                onChange={setTab}
                choices={[
                  { value: 'pending', label: m.tab.pending, count: formatCount(pending.length) },
                  { value: 'allowed', label: m.tab.allowed, count: formatCount(allowed.length) },
                  { value: 'blocked', label: m.tab.blocked, count: formatCount(blocked.length) },
                  { value: 'changes', label: m.tab.changes, count: formatCount(changes.length) },
                ]}
              />
              <span className="grow" />
              {page.unknownServers !== null && (
                <span className="meta">
                  {m.unknown} {m.unknownValue[page.unknownServers]}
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
          {body}
        </>
      )}
    </div>
  );
}
