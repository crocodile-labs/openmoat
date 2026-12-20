// An agent install's state on the Agents list, from what its machine sent: unprotected
// when nothing protects it or our hook is missing, needing a fix when our hook drifted or
// is not trusted yet, protected otherwise.

import type { InventoryRow } from '../../data/types';

export type AgentStatus = 'protected' | 'fix' | 'unprotected';

export const AGENT_STATUSES: readonly AgentStatus[] = ['protected', 'fix', 'unprotected'];

export function agentStatus(r: Pick<InventoryRow, 'protection' | 'hook'>): AgentStatus {
  if (r.protection === 'none' || r.hook === 'missing') return 'unprotected';
  if (r.hook === 'drift' || r.hook === 'not-trusted') return 'fix';
  return 'protected';
}
