// MCP servers (Console-MCP).

import { useState } from 'react';
import { Card } from '../../components/Card';
import { CommandBox } from '../../components/CommandBox';
import { DataTable } from '../../components/DataTable';
import { Chips } from '../../components/Filters';
import { KpiTile } from '../../components/KpiTile';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useMcpServers } from '../../data/hooks';
import type { Gateway, McpServer } from '../../data/types';
import { formatCount } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const GATEWAY_TONE: Record<Gateway, Tone> = { sandbox: 'ok', wrapped: 'warn', none: 'bad' };

function status(s: McpServer): { tone: Tone; text: string } {
  switch (s.status.kind) {
    case 'pinned':
      return { tone: 'ok', text: m.status.pinned };
    case 'held':
      return { tone: 'warn', text: m.status.held(s.status.tools, s.status.rule) };
    case 'changed':
      return { tone: 'warn', text: m.status.changed(s.status.rule) };
    case 'hook-only':
      return { tone: 'grey', text: m.status.hookOnly };
  }
}

export default function McpPage() {
  const q = useMcpServers();
  const [agent, setAgent] = useState<string>(m.wrap.agents[0]);
  const page = q.data;
  const c = page?.counts;
  const t = m.tiles;
  return (
    <div className="page page-snug">
      <PageHeader title={m.title} sub={m.sub} help={{ topic: m.help, href: 'https://openmoat.dev/docs/solutions/mcp-servers/' }} />
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <div className="grid4">
            <KpiTile label={t.servers} value={c ? formatCount(c.servers) : common.none} foot={t.serversFoot(c ? formatCount(c.machines) : common.none)} />
            <KpiTile label={t.gateway} value={c ? formatCount(c.gateway) : common.none} foot={t.gatewayFoot} tone="ok" />
            <KpiTile label={t.held} value={c ? formatCount(c.held) : common.none} foot={t.heldFoot} tone="warn" />
            <KpiTile label={t.outside} value={c ? formatCount(c.outside) : common.none} foot={t.outsideFoot} tone="bad" />
          </div>
          <section className="card card-flush">
            <DataTable<McpServer>
              caption={m.caption}
              rows={page?.items}
              loading={q.isPending}
              rowKey={(s) => s.name}
              empty={m.empty}
              columns={[
                { key: 'name', header: m.cols.server, className: 'mono strong accent-text', cell: (s) => s.name },
                { key: 'cmd', header: m.cols.command, className: 'mono small clip clip-280', cell: (s) => s.command },
                { key: 'machines', header: m.cols.machines, className: 'mono', cell: (s) => formatCount(s.machines) },
                { key: 'gateway', header: m.cols.gateway, cell: (s) => <Pill tone={GATEWAY_TONE[s.gateway]}>{m.gateway[s.gateway]}</Pill> },
                { key: 'pins', header: m.cols.pinned, cell: (s) => (s.pins ? m.pins(s.pins.tools, s.pins.instructions) : common.none) },
                {
                  key: 'status',
                  header: m.cols.status,
                  cell: (s) => {
                    const st = status(s);
                    return <Pill tone={st.tone}>{st.text}</Pill>;
                  },
                },
              ]}
            />
          </section>
          <Card title={m.wrap.title} sub={m.wrap.sub} className="col">
            <Chips label={m.wrap.agentLabel} size="small" value={agent} onChange={setAgent} choices={m.wrap.agents.map((a) => ({ value: a, label: a }))} />
            <CommandBox
              label={m.wrap.commands}
              lines={[
                { command: `openmoat mcp wrap ${m.wrap.server}`, comment: m.wrap.wrapComment },
                { command: `openmoat mcp accept ${m.wrap.server}`, comment: m.wrap.acceptComment },
              ]}
            />
          </Card>
        </>
      )}
    </div>
  );
}
