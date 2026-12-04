// How the console shows the protocol's ids and hashes, and the shapes it holds them to
// before showing them (`openmoat-protocol`'s `ids.rs`). A rule id or a model name that
// does not fit its shape is not shown: a host that put a path or a prompt in one would
// otherwise put it on screen.

import type { FleetIssueKind, McpServerRef } from '../data/types';

/** `RuleId`: lowercase letters, digits, `-`, `_`, `.` and `:`, 1 to 200, starting with a letter or digit. */
const RULE_ID = /^[a-z0-9][a-z0-9_.:-]{0,199}$/;
/** `ModelName`: 1 to 64 lowercase letters, digits, `.`, `_`, `:`, `/` or `-`. */
const MODEL_NAME = /^[a-z0-9._:/-]{1,64}$/;
const HEX = /^[0-9a-f]+$/;

export function isRuleId(s: string): boolean {
  return RULE_ID.test(s);
}

export function isModelName(s: string): boolean {
  return MODEL_NAME.test(s);
}

/** A keyed hash as the boards write it: `cmd#5be1c0`, `sess#c7d2`. Anything but hex shows as `prefix#?`. */
export function keyed(prefix: 'cmd' | 'sess' | 'path' | 'repo' | 'mcp' | 'tool' | 'host' | 'write', hash: string, digits = 6): string {
  return `${prefix}#${HEX.test(hash) ? hash.slice(0, digits) : '?'}`;
}

/** A SHA-256 as `sha256:2be0…91`. */
export function digestLabel(hex: string): string {
  return HEX.test(hex) && hex.length > 6 ? `sha256:${hex.slice(0, 4)}…${hex.slice(-2)}` : 'sha256:?';
}

/** A short hex prefix with an ellipsis: `d41a…`. */
export function hexPrefix(hex: string, digits = 4): string {
  return HEX.test(hex) ? `${hex.slice(0, digits)}…` : '?';
}

/** An MCP server by its shared name, or by its keyed hash: `postgres-mcp`, `mcp#3fa2…`. */
export function serverLabel(s: McpServerRef): string {
  return s.name ?? `${keyed('mcp', s.id, 4)}…`;
}

/**
 * The one command on the machine that fixes each fleet issue. `openmoat doctor` lists
 * every fix (an agent without the hook, a hook not trusted yet); `--accept` re-pins the
 * lock over drift after showing what changed; `status` says whether the machine still
 * runs and delivers.
 */
export const FIX_COMMAND: Readonly<Record<FleetIssueKind, string>> = {
  unprotected: 'openmoat doctor',
  'not-trusted': 'openmoat doctor',
  drift: 'openmoat doctor --accept',
  outdated: 'brew upgrade openmoat',
  silent: 'openmoat status',
};

/** Each machine accepts a changed MCP tool definition itself, at its terminal. */
export const MCP_ACCEPT = 'openmoat mcp accept';
