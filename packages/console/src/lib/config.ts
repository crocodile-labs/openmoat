// What a screen needs to know about where it runs: the mode, what this console may do,
// the clock, and where the console is mounted.

import { createContext, useContext, useEffect, useState } from 'react';
import type { AuditSinkId, FleetIssueKind, PromptCheckRule, PromptCheckStage } from '../data/types';
import type { ShellLinks } from '../shell/types';

/** `local`: `openmoat serve`, one machine. `cloud`: OpenMoat Cloud, an organisation's machines. */
export type ConsoleMode = 'local' | 'cloud';

/** What this console may do besides reading. A host turns on what its API supports. */
export interface ConsoleCapabilities {
  /**
   * Relay answers to held calls (ADR-152 §7, PLANNED): Approve and Decline, each with a
   * second confirming click, on a call whose machine takes a relayed answer
   * (`Approval.relay`). Off, and for every other call, the console shows the machine's
   * own command for that call, `openmoat allow <call-id>`. Off by default until the relay
   * is built.
   */
  readonly answerApprovals: boolean;
  /** Mark findings as reviewed. */
  readonly markFindings: boolean;
  /** Download tables as CSV. */
  readonly exportData: boolean;
  /** Prepare a team bundle draft to download and sign. */
  readonly policyDrafts: boolean;
  /** Revoke a machine's token (Cloud only). */
  readonly revokeMachines: boolean;
  /** Approvals and alerts in Slack are connected: Approvals' list of channels says so. */
  readonly slack: boolean;
  /** The team's MCP allowlist (Cloud): allow or block a server for the organisation or one person. */
  readonly teamAllowlist: boolean;
  /** "Mark as approved for the team" on a changed MCP tool definition (Cloud). */
  readonly markMcpApproved: boolean;
  /** Links to Cloud's policy rollout page (which machines took which serial). */
  readonly rolloutLinks: boolean;
  /** Cloud's cases: open one from a session or a declined approval, and list open ones in the inbox. */
  readonly cases: boolean;
  /** Who may answer held calls, and the safeguards (ADR-152 §7). */
  readonly approvalSettings: boolean;
  /** Approve machines before they report (migration 0018). */
  readonly machineApprovals: boolean;
  /** The policy library: add OpenMoat's stricter rules to the team draft. */
  readonly policyLibrary: boolean;
  /** Auditor reports and packs. */
  readonly evidence: boolean;
  /** Audit export, SIEM streams and checkpoints. */
  readonly auditExport: boolean;
  /** The console's own activity log. */
  readonly activityLog: boolean;
  /** The merge check's results from CI (ADR-153). */
  readonly ciRuns: boolean;
  /** The host opens a case about a session or a held call (`open-case`). Off by default. */
  readonly openCases: boolean;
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
  approvalSettings: false,
  machineApprovals: false,
  policyLibrary: false,
  evidence: false,
  auditExport: false,
  activityLog: false,
  ciRuns: false,
  openCases: false,
};

/**
 * What only OpenMoat Cloud has: Slack, the team's MCP allowlist and its approval mark,
 * policy rollout and its library, cases, machine approvals, approval settings, evidence,
 * audit export, the activity log, CI runs and opening a case. Local mode keeps them off whatever the
 * host passes, so the local console never offers a Cloud page or decision.
 */
export const CLOUD_ONLY: readonly (keyof ConsoleCapabilities)[] = [
  'slack',
  'teamAllowlist',
  'markMcpApproved',
  'rolloutLinks',
  'cases',
  'revokeMachines',
  'answerApprovals',
  'approvalSettings',
  'machineApprovals',
  'policyLibrary',
  'evidence',
  'auditExport',
  'activityLog',
  'ciRuns',
  'openCases',
];

/** The capabilities a console runs with: the mode's defaults, the host's choices, and local mode's limits. */
export function capabilitiesFor(mode: ConsoleMode, chosen: Partial<ConsoleCapabilities> = {}): ConsoleCapabilities {
  const merged: ConsoleCapabilities = { ...(mode === 'cloud' ? CLOUD_CAPABILITIES : LOCAL_CAPABILITIES), ...chosen };
  if (mode === 'cloud') return merged;
  const out: Record<keyof ConsoleCapabilities, boolean> = { ...merged };
  for (const k of CLOUD_ONLY) out[k] = false;
  return out;
}

/** Cloud's defaults: every page on, but not Slack, the approval relay or opening a case, which a host turns on. */
export const CLOUD_CAPABILITIES: ConsoleCapabilities = {
  answerApprovals: false,
  markFindings: true,
  exportData: true,
  policyDrafts: true,
  revokeMachines: true,
  slack: false,
  teamAllowlist: true,
  markMcpApproved: true,
  rolloutLinks: true,
  cases: true,
  approvalSettings: true,
  machineApprovals: true,
  policyLibrary: true,
  evidence: true,
  auditExport: true,
  activityLog: true,
  ciRuns: true,
  openCases: false,
};

/**
 * An action the console offers but its host carries out (a download, an e-mail, a page
 * of its own). The console shows the button only when the matching capability is on.
 */
export type ConsoleAction =
  | { readonly type: 'export'; readonly screen: 'analytics' | 'findings' | 'inventory' | 'sessions' }
  /** Export the decisions, checkpoints or the activity log for a range. */
  | { readonly type: 'export-audit'; readonly what: 'decisions' | 'checkpoints' | 'activity'; readonly format: 'jsonl' | 'csv'; readonly days: 30 | 90 | 365 }
  /** Connect a SIEM stream (Business+). */
  | { readonly type: 'connect-sink'; readonly sink: AuditSinkId }
  /** Generate an auditor report: the PDF, or the pack that verifies offline. */
  | { readonly type: 'evidence-report'; readonly kind: 'pdf' | 'pack'; readonly period: string; readonly frameworks: readonly string[] }
  | { readonly type: 'evidence-download'; readonly report: string }
  | { readonly type: 'evidence-share' }
  /** Add a library rule or setting to the team's draft. */
  | { readonly type: 'library-add'; readonly id: string }
  /**
   * Policy rollout: offer the serial to the next stage, or start a draft under a new serial
   * with an older one's rules, for a person to sign and publish (ADR-155). The console says
   * nothing was done: the host does.
   */
  | { readonly type: 'rollout-next-stage'; readonly serial: number }
  | { readonly type: 'rollout-republish'; readonly from: number }
  | { readonly type: 'rollout-remind'; readonly machine: string }
  /** A new case, from the New menu or the Cases page. */
  | { readonly type: 'new-case' }
  /**
   * Put prompt checks in the team draft (ADR-154 PLANNED): the stage and each
   * rule's verdict. Offered only where the host reports prompt checks `available`.
   */
  | { readonly type: 'prompt-checks-draft'; readonly serial: number; readonly stage: PromptCheckStage; readonly verdicts: Readonly<Record<PromptCheckRule, 'review' | 'deny'>> }
  | { readonly type: 'policy-view-diff'; readonly serial: number }
  | { readonly type: 'policy-download'; readonly serial: number }
  | { readonly type: 'policy-upload'; readonly serial: number }
  /** E-mail each affected machine's person their machines and the one fix (Cloud). */
  | { readonly type: 'email-fixes'; readonly issues: readonly FleetIssueKind[] }
  /** Open a case (Cloud, `openCases`) about a session or a held call; for "Decline and open case", once the decline is accepted. */
  | { readonly type: 'open-case'; readonly from: { readonly session: string } | { readonly approval: string } };

/**
 * A host's own kind of finding, a tab of Findings beside the machines' (Cloud: its
 * repositories). Its page is the host's `extraRoutes` entry at `findings/<path>`.
 */
export interface FindingsTab {
  /** One path segment under `findings/` ("repositories"). */
  readonly path: string;
  readonly label: string;
}

export interface ConsoleConfig {
  readonly mode: ConsoleMode;
  readonly capabilities: ConsoleCapabilities;
  readonly onAction: (action: ConsoleAction) => void;
  readonly clock: () => number;
  /** The path the console is mounted at, without a trailing slash ("" at the root). */
  readonly base: string;
  /** The workspace's name in Cloud ("Acme Labs"), for page lines; `null` in local mode. */
  readonly workspaceName: string | null;
  /** The workspace's kind in Cloud; the local console is one person's (`personal`). */
  readonly workspaceKind: 'team' | 'personal';
  /**
   * What the person's role allows, as the host's permission names (`mcp.govern`,
   * `policies.edit`…); `null`: the host did not say, so every control shows. A screen
   * hides the controls of a permission the person lacks; the host still checks each
   * request.
   */
  readonly permissions: readonly string[] | null;
  /** Nav rows and pages the role cannot use (`hiddenNav`): a deep link shows "no access". */
  readonly hidden: readonly string[];
  /** Who a person without access asks ("Maya R. (Owner) or Lena W. (Admin)"); `null`: "an administrator". */
  readonly accessContact: string | null;
  /**
   * Why the workspace takes no changes now (the host's read-only line); `null` while it
   * does. Change controls stay visible but off, with this as their reason (OffReason).
   */
  readonly readOnly: string | null;
  /** The plans page, for "Compare plans" in a plan's state; `null` hides the link. */
  readonly upgradeHref: string | null;
  /** The host's own pages a screen links to, each checked to stay in the host's origin (`hostHref`). */
  readonly links: ShellLinks;
  /**
   * Who is signed in, as the host names them (their e-mail, else their name); `null`
   * when the host did not say. Keys what a person keeps in this browser (saved views).
   */
  readonly viewer: string | null;
  /**
   * The host signs the person in again over the page, told when a change the person
   * sent was refused as `unauthorised`; the form stays as it was. `null`: the host has none,
   * and the page only says so.
   */
  readonly onSessionExpired?: (() => void) | null;
  /** The host's tabs of Findings (Cloud only); none: Findings is the machines' alone, untabbed. */
  readonly findingsTabs: readonly FindingsTab[];
}

/** A host's link as a same-origin path, or `null` (an absolute or protocol-relative address is dropped). */
export function hostHref(href: string | undefined): string | null {
  return href !== undefined && href.startsWith('/') && !href.startsWith('//') ? href : null;
}

/**
 * A host's link template (`/acme-labs/changes/{id}`) with `id` in place of `{id}`, encoded
 * as one path segment, or `null` when the template is missing, has no `{id}`, or leaves
 * the host's origin.
 */
export function hostTemplateHref(template: string | undefined, id: string | undefined): string | null {
  if (template === undefined || id === undefined || id === '' || !template.includes('{id}')) return null;
  return hostHref(template.split('{id}').join(encodeURIComponent(id)));
}

export const ConsoleConfigContext =createContext<ConsoleConfig>({
  mode: 'local',
  capabilities: LOCAL_CAPABILITIES,
  onAction: () => undefined,
  clock: () => Date.now(),
  base: '',
  workspaceName: null,
  workspaceKind: 'personal',
  permissions: null,
  hidden: [],
  accessContact: null,
  readOnly: null,
  upgradeHref: null,
  links: {},
  viewer: null,
  onSessionExpired: null,
  findingsTabs: [],
});

export function useConsoleConfig(): ConsoleConfig {
  return useContext(ConsoleConfigContext);
}

/** Whether the person's role allows `permission` (true when the host did not say). */
export function useCan(): (permission: string) => boolean {
  const { permissions } = useConsoleConfig();
  return (p) => permissions === null || permissions.includes(p);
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
