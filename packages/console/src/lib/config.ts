// What a screen needs to know about where it runs: the mode, what this console may do,
// the clock, and where the console is mounted.

import { createContext, useContext, useEffect, useState } from 'react';
import type { FleetIssueKind } from '../data/types';

/** `local`: `openmoat serve`, one machine. `cloud`: OpenMoat Cloud, an organisation's machines. */
export type ConsoleMode = 'local' | 'cloud';

/** What this console may do besides reading. A host turns on what its API supports. */
export interface ConsoleCapabilities {
  /** Relay answers to held calls (ADR-152 §7). */
  readonly answerApprovals: boolean;
  /** Mark findings as reviewed. */
  readonly markFindings: boolean;
  /** Download tables as CSV. */
  readonly exportData: boolean;
  /** Prepare a team bundle draft to download and sign. */
  readonly policyDrafts: boolean;
  /** Revoke a machine's token (Cloud only). */
  readonly revokeMachines: boolean;
  /** Approvals and alerts in Slack: the approval's Slack preview shows only when it is connected. */
  readonly slack: boolean;
  /** The team's MCP allowlist (Cloud): allow or block a server for the organisation or one person. */
  readonly teamAllowlist: boolean;
  /** "Mark as approved for the team" on a changed MCP tool definition (Cloud). */
  readonly markMcpApproved: boolean;
  /** Links to Cloud's policy rollout page (which machines took which serial). */
  readonly rolloutLinks: boolean;
  /** Cloud's cases: open one from a session or a declined approval, and list open ones in the inbox. */
  readonly cases: boolean;
}

/** `openmoat serve` is read-only (ADR-066): a local console changes nothing. */
export const LOCAL_CAPABILITIES: ConsoleCapabilities = {
  answerApprovals: false,
  markFindings: false,
  exportData: false,
  policyDrafts: false,
  revokeMachines: false,
  slack: false,
  teamAllowlist: false,
  markMcpApproved: false,
  rolloutLinks: false,
  cases: false,
};

/**
 * What only OpenMoat Cloud has: Slack, the team's MCP allowlist and its approval mark,
 * policy rollout and cases. Local mode keeps them off whatever the host passes, so the
 * local console never offers a Cloud page or decision.
 */
export const CLOUD_ONLY: readonly (keyof ConsoleCapabilities)[] = ['slack', 'teamAllowlist', 'markMcpApproved', 'rolloutLinks', 'cases', 'revokeMachines'];

/** The capabilities a console runs with: the mode's defaults, the host's choices, and local mode's limits. */
export function capabilitiesFor(mode: ConsoleMode, chosen: Partial<ConsoleCapabilities> = {}): ConsoleCapabilities {
  const merged: ConsoleCapabilities = { ...(mode === 'cloud' ? CLOUD_CAPABILITIES : LOCAL_CAPABILITIES), ...chosen };
  if (mode === 'cloud') return merged;
  const out: Record<keyof ConsoleCapabilities, boolean> = { ...merged };
  for (const k of CLOUD_ONLY) out[k] = false;
  return out;
}

export const CLOUD_CAPABILITIES: ConsoleCapabilities = {
  answerApprovals: true,
  markFindings: true,
  exportData: true,
  policyDrafts: true,
  revokeMachines: true,
  slack: false,
  teamAllowlist: true,
  markMcpApproved: true,
  rolloutLinks: true,
  cases: true,
};

/**
 * An action the console offers but its host carries out (a download, an e-mail, a page
 * of its own). The console shows the button only when the matching capability is on.
 */
export type ConsoleAction =
  | { readonly type: 'export'; readonly screen: 'analytics' | 'findings' | 'inventory' }
  | { readonly type: 'policy-view-diff'; readonly serial: number }
  | { readonly type: 'policy-download'; readonly serial: number }
  | { readonly type: 'email-person'; readonly machine: string; readonly person: string }
  /** E-mail each affected machine's person their machines and the one fix (Cloud). */
  | { readonly type: 'email-fixes'; readonly issues: readonly FleetIssueKind[] }
  /** Open a case (Cloud, `cases`) about a session or a declined held call. */
  | { readonly type: 'open-case'; readonly from: { readonly session: string } | { readonly approval: string } };

export interface ConsoleConfig {
  readonly mode: ConsoleMode;
  readonly capabilities: ConsoleCapabilities;
  readonly onAction: (action: ConsoleAction) => void;
  readonly clock: () => number;
  /** The path the console is mounted at, without a trailing slash ("" at the root). */
  readonly base: string;
  /** The workspace's name in Cloud ("Acme Labs"), for page lines; `null` in local mode. */
  readonly workspaceName: string | null;
}

export const ConsoleConfigContext = createContext<ConsoleConfig>({
  mode: 'local',
  capabilities: LOCAL_CAPABILITIES,
  onAction: () => undefined,
  clock: () => Date.now(),
  base: '',
  workspaceName: null,
});

export function useConsoleConfig(): ConsoleConfig {
  return useContext(ConsoleConfigContext);
}

/** A console path ("machines/lena-air") as a link target under the mount point. */
export function usePath(): (path: string) => string {
  const { base } = useConsoleConfig();
  return (path) => `${base}/${path.replace(/^\/+/, '')}`;
}

/** The console's clock, read again every `everyMs` so relative times stay true. */
export function useNow(everyMs = 1000): number {
  const { clock } = useConsoleConfig();
  const [now, setNow] = useState(clock);
  useEffect(() => {
    const id = setInterval(() => setNow(clock()), everyMs);
    return () => clearInterval(id);
  }, [clock, everyMs]);
  return now;
}
