// Agents. `p` is the product's name.
import type { AgentStatus } from './status';

/** A count and its noun, singular for one. */
const counted = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

export const m = {
  title: 'Agents',
  help: 'how each agent is protected',
  /** "4 agents on 2 machines", then "2 need a fix" and "last report 2 min ago" where known. */
  summary: (agents: number, machines: number) => `${counted(agents, 'agent', 'agents')} on ${counted(machines, 'machine', 'machines')}`,
  needFix: (n: number) => `${n} ${n === 1 ? 'needs' : 'need'} a fix`,
  lastReport: (ago: string) => `last report ${ago}`,
  search: 'Search agents',
  searchLabel: 'Search agents by name or machine',
  filters: { machine: 'Machine', agent: 'Agent', status: 'Status' },
  views: { label: 'Show', agents: 'Agents', mcp: 'MCP servers', hooks: 'Other hooks' },
  status: { protected: 'Protected', fix: 'Needs a fix', unprotected: 'Unprotected' } satisfies Record<AgentStatus, string>,
  cols: { agent: 'Agent', machine: 'Machine', status: 'Status', protection: 'Protection', mcp: 'MCP', used: 'Last used', open: 'Open' },
  version: (v: string) => `version ${v}`,
  protection: {
    sandbox: (p: string) => `${p} hook + OS sandbox`,
    hook: (p: string) => `${p} hook`,
    run: 'openmoat run',
    changed: 'Hook settings changed',
    untrusted: 'Hook not trusted yet',
    none: 'Not set up',
  },
  fix: 'Fix:',
  initFix: 'openmoat init',
  acceptFix: 'openmoat doctor --accept',
  /** The agent's own trust step (the facts), as a sentence. */
  trustFix: (step: string) => `${step.charAt(0).toUpperCase()}${step.slice(1)}`,
  servers: (n: number) => counted(n, 'server', 'servers'),
  foot: (agents: number, machines: number) => `${counted(agents, 'agent', 'agents')} · ${counted(machines, 'machine', 'machines')}`,
  open: (agent: string, machine: string) => `${agent} on ${machine}: protection`,
  caption: 'Agents and how each is protected',
  noMatch: 'No agent matches these filters.',
  /** This machine (the local console): no agent found. */
  empty: { title: 'No agents found yet', body: 'Agents show after a machine sends its first inventory.' },
  /** Cloud, before any machine reported: how to protect one. */
  setup: {
    sub: 'Your coding agents and how each is protected',
    title: 'No agents on your machines yet',
    body: (p: string) => `Protect a machine and ${p} finds the coding agents on it. They show here after its first report.`,
    os: 'Operating system',
    oses: { macos: 'macOS', linux: 'Linux', windows: 'Windows' },
    install: (p: string) => `Install ${p}`,
    installNote: 'Once per machine.',
    protect: 'Turn on protection',
    protectNote: 'Finds your coding agents and applies the built-in policy on this machine.',
    connect: 'Connect this machine to your account',
    connectNote: 'The pair code works once. A new code replaces this one.',
    waiting: 'Waiting for your machine… This page updates when it reports.',
    help: 'Need help?',
    worksWith: 'Works with',
  },
} as const;
