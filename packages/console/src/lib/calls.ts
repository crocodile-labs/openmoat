// How a call is shown: its text only when the machine sent full text, otherwise the
// keyed hash's first digits ("cmd#5be1c0…") or, for a file, that the path was not sent.

import type { CallText, Decision, ToolKind, Verdict } from '../data/types';
import { common } from '../messages';

const FILE_KINDS: readonly ToolKind[] = ['fs.read', 'fs.write'];

export function callLabel(call: CallText, kind: ToolKind): string {
  if (call.shown === 'text') return call.text;
  if (FILE_KINDS.includes(kind)) return common.pathNotSent;
  return `cmd#${call.hash.slice(0, 6)}…`;
}

/** The tool's name when the machine sent it, otherwise the tool kind. */
export function toolLabel(d: Pick<Decision, 'tool' | 'toolKind'>): string {
  return d.tool ?? d.toolKind;
}

/** The ui pill tone of each verdict. */
export const VERDICT_TONE: Readonly<Record<Verdict, 'ok' | 'grey' | 'warn' | 'bad'>> = {
  allow: 'ok',
  defer: 'grey',
  review: 'warn',
  deny: 'bad',
};
