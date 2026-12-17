// What a session used, counted for its tabs: MCP calls and files written, from the host's
// counts where it sends them and otherwise from the calls it listed.
import type { NamedUse, SessionDetail } from '../../data/types';

/** The session's MCP calls: the host's count by tool kind, else the listed calls'. */
export function mcpCallsOf(s: SessionDetail): number {
  return s.session.kinds?.mcp ?? s.events.filter((e) => e.toolKind === 'mcp').length;
}

/** How many files the session wrote: by name where they are known, else by their keyed hashes. */
export function filesOf(s: SessionDetail): number {
  return s.files.names?.length ?? new Set(s.files.hashes).size;
}

/** One MCP server's tools as a session called them. */
export interface McpServerUse {
  /** The server's name; `null` for tools whose name names no server. */
  readonly server: string | null;
  readonly calls: number;
  readonly tools: readonly NamedUse[];
}

/**
 * An MCP tool's server and own name, from the name the agent gave it: `mcp__github__list_issues`
 * (Claude Code and the agents that copy its naming) is `github` and `list_issues`; any
 * other name stays whole, under no server.
 */
export function mcpToolParts(name: string): { readonly server: string | null; readonly tool: string } {
  const match = /^mcp__(.+?)__(.+)$/.exec(name);
  return match?.[1] !== undefined && match[2] !== undefined ? { server: match[1], tool: match[2] } : { server: null, tool: name };
}

/** The tools grouped by server, most-called server first; tools without a server last. */
export function byServer(tools: readonly NamedUse[]): McpServerUse[] {
  const out = new Map<string | null, NamedUse[]>();
  for (const t of tools) {
    const { server, tool } = mcpToolParts(t.name);
    out.set(server, [...(out.get(server) ?? []), { ...t, name: tool }]);
  }
  return [...out]
    .map(([server, list]) => ({ server, calls: list.reduce((n, t) => n + t.calls, 0), tools: [...list].sort((a, b) => b.calls - a.calls) }))
    .sort((a, b) => (a.server === null ? 1 : b.server === null ? -1 : b.calls - a.calls));
}
