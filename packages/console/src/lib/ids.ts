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

/** A keyed hash as the console writes it: `cmd#5be1c0`, `sess#c7d2`. Anything but hex shows as `prefix#?`. */
export function keyed(prefix: 'cmd' | 'sess' | 'path' | 'repo' | 'mcp' | 'tool' | 'host' | 'write', hash: string, digits = 6): string {
  return `${prefix}#${HEX.test(hash) ? hash.slice(0, digits) : '?'}`;
}

/** A held call's request id: 32 lowercase hex digits (`Approval.id`, `InboxCall.id`). */
const REQUEST_ID = /^[0-9a-f]{32}$/;

/**
 * How many digits of a request id a held call's code shows: the agent's message, the
 * approver's phone and `openmoat allow <call-id>` use the same code (`Request::code`).
 */
export const CALL_CODE_DIGITS = 6;

/** Approves the newest review on the machine: only where no held call's id is known. */
export const ALLOW_LAST = 'openmoat allow --last';

/** A held call's code (`5be1c0`) from its request id; `null` for anything but 32 hex digits. */
export function callCode(requestId: string | null | undefined): string | null {
  return requestId !== null && requestId !== undefined && REQUEST_ID.test(requestId) ? requestId.slice(0, CALL_CODE_DIGITS) : null;
}

/**
 * The command that approves exactly this held call at its machine, `openmoat allow 5be1c0`,
 * so a person answers the call they read and not whichever came last. Without a request
 * id (or with one that is not 32 hex digits) only `--last` is left.
 */
export function allowCommand(requestId: string | null | undefined): string {
  const code = callCode(requestId);
  return code === null ? ALLOW_LAST : `openmoat allow ${code}`;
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
