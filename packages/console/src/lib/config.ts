// What a screen needs to know about where it runs: the mode, what this console may do,
// the clock, and where the console is mounted.

import { createContext, useContext, useEffect, useState } from 'react';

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
  /** Approvals and alerts in Slack. */
  readonly slack: boolean;
}

/** `openmoat serve` is read-only (ADR-066): a local console changes nothing. */
export const LOCAL_CAPABILITIES: ConsoleCapabilities = {
  answerApprovals: false,
  markFindings: false,
  exportData: false,
  policyDrafts: false,
  revokeMachines: false,
  slack: false,
};

export const CLOUD_CAPABILITIES: ConsoleCapabilities = {
  answerApprovals: true,
  markFindings: true,
  exportData: true,
  policyDrafts: true,
  revokeMachines: true,
  slack: false,
};

/**
 * An action the console offers but its host carries out (a download, an editor of its
 * own). The console shows the button only when the matching capability is on.
 */
export type ConsoleAction =
  | { readonly type: 'export'; readonly screen: 'overview' | 'findings' }
  | { readonly type: 'policy-new-rule' }
  | { readonly type: 'policy-view-diff'; readonly serial: number }
  | { readonly type: 'policy-download'; readonly serial: number }
  | { readonly type: 'email-person'; readonly machine: string; readonly person: string };

export interface ConsoleConfig {
  readonly mode: ConsoleMode;
  readonly capabilities: ConsoleCapabilities;
  readonly onAction: (action: ConsoleAction) => void;
  readonly clock: () => number;
  /** The path the console is mounted at, without a trailing slash ("" at the root). */
  readonly base: string;
}

export const ConsoleConfigContext = createContext<ConsoleConfig>({
  mode: 'local',
  capabilities: LOCAL_CAPABILITIES,
  onAction: () => undefined,
  clock: () => Date.now(),
  base: '',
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
