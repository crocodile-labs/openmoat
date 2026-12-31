// The sample's Cloud pages: approval settings, machine approvals,
// cases, evidence, audit export, the activity log, CI runs, the policy library and
// rollout, and each machine's protection. The same people and machines as the rest of
// the sample; metadata only (keyed hashes, rule ids), as Cloud holds them.

import { ConsoleDataError } from '../ConsoleData';
import { actorKey, distinct, filterActivity, filterCases } from '../filters';
import type {
  ActivityEntry,
  ActivityEntryDetail,
  ActivityFilter,
  ActivityPage,
  ApprovalSettings,
  ApprovalSettingsInput,
  AuditPage,
  CaseDetail,
  CaseEvent,
  CaseFilter,
  CaseRow,
  CaseStatus,
  CasesPage,
  CiRunsPage,
  EvidencePage,
  LibraryPage,
  Machine,
  MachineApprovals,
  MachineProtection,
  ResolveCaseInput,
  RolloutPage,
} from '../types';
import { dayAt } from './fixtures';

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

export interface CloudSampleContext {
  readonly start: number;
  readonly now: () => number;
  readonly empty: boolean;
  readonly personal: boolean;
  readonly machines: readonly Machine[];
}

/** A stale version refused as a conflict, naming who changed it. */
function stale(version: number, by = 'Lena W.', at = 0): ConsoleDataError {
  return new ConsoleDataError('conflict', 'stale version', { changedBy: by, changedAt: at, version });
}

export function createCloudSample(ctx: CloudSampleContext) {
  const { start, now, empty, personal } = ctx;
  const at = (days: number, hms: string): number => dayAt(start, days, hms);

  // ---- approval settings ----
  let settings: ApprovalSettings = {
    version: 3,
    roles: [
      { role: 'admin', on: true, people: ['Lena W.', 'Arjun K.'] },
      { role: 'approver', on: true, people: ['Ravi S.'] },
    ],
    groups: null,
    minApprovers: 1,
    machines: [
      { id: 'maya-mbp', machine: 'maya-mbp', remoteRules: ['token-egress'], approvers: 1 },
      { id: 'ci-runner-02', machine: 'ci-runner-02', remoteRules: ['destructive'], approvers: 2 },
      { id: 'sam-thinkpad', machine: 'sam-thinkpad', remoteRules: ['runs-later'], approvers: 1 },
      { id: 'lena-air', machine: 'lena-air', remoteRules: [], approvers: null },
    ],
  };
  function saveSettings(input: ApprovalSettingsInput, ifVersion: number): { version: number } {
    if (ifVersion !== settings.version) throw stale(settings.version, 'Lena W.', now() - 5 * MIN);
    settings = {
      ...settings,
      version: settings.version + 1,
      roles: settings.roles.map((r) => ({ ...r, on: input.roles[r.role] })),
      groups: settings.groups === null ? null : { on: input.groups },
      minApprovers: input.minApprovers,
    };
    return { version: settings.version };
  }

  // ---- machine approvals ----
  let approvals: MachineApprovals = {
    version: 1,
    required: true,
    waiting: empty
      ? []
      : [
          { id: 'lena-mini', name: 'lena-mini', person: 'Lena W.', os: 'macOS 15', reason: 'password-sign-in' },
          { id: 'sam-desktop', name: 'sam-desktop', person: 'Sam O.', os: 'Windows 11', reason: 'personal-domain' },
        ],
    recent: empty
      ? []
      : [
          { id: 'ci-runner-08', name: 'ci-runner-08', person: 'service account ci-bot', outcome: 'pre-approved', how: 'enrol-key', by: null },
          { id: 'ravi-linux', name: 'ravi-linux', person: 'Ravi S.', outcome: 'pre-approved', how: 'sso', by: null },
          { id: 'dev-vm-12', name: 'dev-vm-12', person: null, outcome: 'rejected', how: null, by: 'Ravi S.' },
        ],
  };
  function decideMachine(id: string, decision: 'approve' | 'reject'): void {
    const m = approvals.waiting.find((w) => w.id === id);
    if (!m) throw new ConsoleDataError('not-found', `machine ${id}`);
    approvals = {
      ...approvals,
      waiting: approvals.waiting.filter((w) => w.id !== id),
      recent: [{ id, name: m.name, person: m.person, outcome: decision === 'approve' ? 'approved' : 'rejected', how: null, by: 'You' }, ...approvals.recent],
    };
  }

  // ---- cases ----
  const caseRows: CaseRow[] = empty
    ? []
    : [
        { id: 'CASE-41', title: 'Token sent to unknown host', severity: 'high', status: 'investigating', owner: 'Lena W.', openedAt: now() - 3 * DAY, machines: ['maya-mbp'], rule: 'token-egress' },
        { id: 'CASE-42', title: 'Repeated deletes on the build dir', severity: 'medium', status: 'open', owner: 'Sam O.', openedAt: now() - DAY, machines: ['ci-runner-02', 'ci-runner-05'], rule: 'destructive' },
        { id: 'CASE-43', title: 'Agent read a credentials file', severity: 'high', status: 'open', owner: 'Ravi S.', openedAt: now() - 6 * HOUR, machines: ['ravi-linux'], rule: 'secrets-paths' },
        { id: 'CASE-40', title: 'Prompt-injected install script', severity: 'high', status: 'investigating', owner: 'Maya R.', openedAt: now() - 4 * DAY, machines: ['lena-air'], rule: 'injected-input' },
        { id: 'CASE-44', title: 'New MCP server outside allowlist', severity: 'low', status: 'open', owner: 'Ravi S.', openedAt: now() - 2 * HOUR, machines: ['ravi-mbp'], rule: 'mcp-server-changed' },
        { id: 'CASE-39', title: 'Force-push to main from Codex', severity: 'medium', status: 'resolved', owner: 'Sam O.', openedAt: now() - 6 * DAY, machines: ['ci-runner-05'], rule: 'push-unchecked' },
      ];
  const caseState = new Map<string, { version: number; assignee: string | null; notes: CaseEvent[]; resolution: CaseDetail['resolution'] }>();
  const stateOf = (id: string) => {
    let s = caseState.get(id);
    if (!s) {
      s = { version: 1, assignee: id === 'CASE-41' ? 'Ravi S.' : null, notes: [], resolution: null };
      caseState.set(id, s);
    }
    return s;
  };
  function casesPage(q: CaseFilter): CasesPage {
    const rows = caseRows.map((r) => (stateOf(r.id).resolution ? { ...r, status: 'resolved' as const } : r));
    const count = (s: CaseStatus): number => rows.filter((r) => r.status === s).length;
    const open = rows.filter((r) => r.status !== 'resolved');
    const oldest = [...open].sort((a, b) => a.openedAt - b.openedAt)[0];
    return {
      items: filterCases(rows, q),
      facets: { owners: distinct(rows.map((r) => r.owner)), rules: distinct(rows.map((r) => r.rule)) },
      counts: { open: open.length, investigating: count('investigating'), resolved: empty ? 0 : count('resolved') + 22, all: empty ? 0 : rows.length + 22 },
      highOpen: open.filter((r) => r.severity === 'high').length,
      medianResolveMs: empty ? null : 2.1 * DAY,
      oldestOpen: oldest ? { id: oldest.id, since: oldest.openedAt } : null,
      waitingOn: empty ? null : { person: 'Ravi S.', cases: 1 },
    };
  }
  function caseDetail(id: string): CaseDetail {
    const row = caseRows.find((r) => r.id === id);
    if (!row) throw new ConsoleDataError('not-found', `case ${id}`);
    const s = stateOf(id);
    const opened = row.openedAt;
    const timeline: CaseEvent[] =
      id === 'CASE-41'
        ? [
            { kind: 'decision', at: opened - 3 * MIN, verdict: 'deny', rule: 'token-egress', agent: 'Claude Code', machine: 'maya-mbp', call: 'cmd#5be1c0', session: null },
            { kind: 'answer', at: opened - 2 * MIN, call: 'cmd#77d2a0', outcome: 'declined', by: 'Lena W.', channel: 'terminal', afterMs: 41_000 },
            { kind: 'opened', at: opened, by: 'Lena W.', severity: 'high', owner: 'Lena W.' },
            { kind: 'assigned', at: opened + 75 * MIN, to: 'Ravi S.', note: 'to check which repo held the token' },
            { kind: 'note', at: opened + DAY - 5 * HOUR, by: 'Ravi S.', text: 'The token came from a local env file in the payments repo; rotated.' },
            { kind: 'rule-change', at: opened + 2 * DAY - 5 * HOUR, bundle: 'acme', serial: 13, rule: 'token-egress' },
          ]
        : [{ kind: 'opened', at: opened, by: row.owner, severity: row.severity, owner: row.owner }];
    return {
      case: s.resolution ? { ...row, status: 'resolved' } : row,
      version: s.version,
      assignee: s.assignee,
      timeline: [...timeline, ...s.notes],
      evidence:
        id === 'CASE-41'
          ? [
              { entry: 1_204_881, prev: 'a3f0', hash: '5be1' },
              { entry: 1_204_902, prev: 'c19e', hash: '77d2' },
              { entry: 1_205_117, prev: '0b4d', hash: 'e6a1' },
            ]
          : [],
      chainVerified: id === 'CASE-41' ? true : null,
      resolution: s.resolution,
    };
  }
  function addNote(id: string, text: string): void {
    caseDetail(id);
    const s = stateOf(id);
    s.notes.push({ kind: 'note', at: now(), by: 'You', text });
    s.version += 1;
  }
  function resolve(input: ResolveCaseInput, ifVersion: number): { version: number } {
    caseDetail(input.id);
    const s = stateOf(input.id);
    if (ifVersion !== s.version) throw stale(s.version, 'Ravi S.', now() - 2 * MIN);
    s.resolution = { kind: input.resolution, note: input.note, by: 'You', at: now() };
    s.version += 1;
    return { version: s.version };
  }

  // ---- evidence, audit, activity, CI, library, rollout ----
  const evidence = (): EvidencePage => ({
    chain: { entries: empty ? 0 : 1_284_112, gaps: 0, verified: !empty },
    periods: [
      { id: '2026-q4', label: 'Q4 2026 · 1 Oct – 31 Dec' },
      { id: '2026-q3', label: 'Q3 2026 · 1 Jul – 30 Sep' },
    ],
    frameworks: [
      { id: 'soc2', label: 'SOC 2 · CC6, CC7', on: true },
      { id: 'iso27001', label: 'ISO 27001 · Annex A.8', on: true },
      { id: 'owasp-llm', label: 'OWASP LLM Top 10 mapping', on: false },
    ],
    controls: empty
      ? []
      : [
          { id: 'CC6.1', name: 'Logical access', evidence: 'members, roles, SSO, API keys', counts: [41] },
          { id: 'CC6.6', name: 'Boundary protection', evidence: 'token-egress denies', counts: [188] },
          { id: 'CC6.8', name: 'Unauthorised software', evidence: 'MCP allowlist, blocks', counts: [17] },
          { id: 'CC7.3', name: 'Incident evaluation', evidence: 'cases opened / resolved', counts: [36, 28] },
          { id: 'A.8.2', name: 'Privileged access', evidence: 'approvals with approver', counts: [412] },
          { id: 'A.8.15', name: 'Logging', evidence: 'hash-chained entries', counts: [1_284_112] },
        ],
    checkpoints: empty
      ? []
      : [
          { at: at(2, '00:00'), root: '9f2c3a…41e0', witnesses: 2 },
          { at: at(9, '00:00'), root: '51ab7d…0c77', witnesses: 2 },
          { at: at(16, '00:00'), root: 'e80312…9d12', witnesses: 2 },
        ],
    reports: empty
      ? []
      : [
          { id: 'soc2-2026-q3', name: 'SOC 2 · Q3 2026', period: '1 Jul – 30 Sep', by: 'Lena W.', pages: 42, packBytes: 18_000_000 },
          { id: 'iso-2026-h1', name: 'ISO 27001 · H1 2026', period: '1 Jan – 30 Jun', by: 'Maya R.', pages: 37, packBytes: 31_000_000 },
          { id: 'soc2-2026-q2', name: 'SOC 2 · Q2 2026', period: '1 Apr – 30 Jun', by: 'Lena W.', pages: 40, packBytes: 16_000_000 },
        ],
    pack: true,
  });

  const audit = (): AuditPage => ({
    kept: empty ? 0 : 1_900_000,
    retentionDays: 365,
    witnessed: { done: empty ? 0 : 16, total: empty ? 0 : 16 },
    gaps: empty ? [] : [{ machine: 'ravi-mbp', skipped: 160, why: 'backlog-full' }],
    siem: 'plan',
    sinks: [
      { id: 'splunk', connected: false },
      { id: 'sentinel', connected: false },
      { id: 'datadog', connected: false },
      { id: 'otlp', connected: false },
      { id: 'webhook', connected: false },
    ],
    checkpoints: empty
      ? []
      : [
          { machine: 'maya-mbp', at: at(0, '14:00'), witnesses: 1, root: '3f2a9c1e…b07d', events: 37_485, status: 'matches', skipped: 0 },
          { machine: 'ci-runner-02', at: at(0, '14:00'), witnesses: 1, root: '9e10d4aa…51c2', events: 22_019, status: 'matches', skipped: 0 },
          { machine: 'ravi-mbp', at: at(1, '11:00'), witnesses: 0, root: 'c71b0f63…e4a9', events: 8_340, status: 'gap', skipped: 160 },
        ],
  });

  const person = (name: string): ActivityEntry['actor'] => ({ kind: 'person', name });
  /**
   * How each sample person signs in: an authenticator app, or a password alone for Sam O.
   * Passkeys are not offered, so no one signs in with one.
   */
  const signInOf = (name: string): string => (name === 'Sam O.' ? 'Password' : 'Authenticator');
  const log: ActivityEntry[] = empty
    ? []
    : [
        { id: 'a-4812', seq: 4812, at: at(0, '14:21:07'), actor: person('Maya R.'), action: 'billing.plan.changed', target: 'Acme Labs', ip: '203.0.113.24', before: 'Teams free', after: 'Teams' },
        { id: 'a-4811', seq: 4811, at: at(0, '14:02:51'), actor: person('Arjun K.'), action: 'approval.approved', target: 'lena-air · injected-input', ip: '198.51.100.7', before: 'held', after: 'approved once' },
        { id: 'a-4807', seq: 4807, at: at(0, '13:40:12'), actor: person('Maya R.'), action: 'member.role.changed', target: 'Sam O.', ip: '203.0.113.24', before: 'Developer', after: 'Approver' },
        { id: 'a-4806', seq: 4806, at: at(0, '13:12:40'), actor: person('Ravi S.'), action: 'access.elevated', target: 'Admin · just in time', ip: '198.51.100.19', before: 'Developer', after: 'Admin until 15:44' },
        { id: 'a-4805', seq: 4805, at: at(0, '12:15:33'), actor: person('Lena W.'), action: 'bundle.published', target: 'acme serial 13', ip: '192.0.2.44', before: 'serial 12', after: '13' },
        { id: 'a-4804', seq: 4804, at: at(0, '11:02:09'), actor: person('Maya R.'), action: 'apikey.created', target: 'Splunk pull', ip: '203.0.113.24', before: null, after: 'decisions:read' },
        { id: 'a-4803', seq: 4803, at: at(0, '10:47:55'), actor: { kind: 'system' }, action: 'machine.token.revoked', target: 'old-laptop', ip: null, before: 'valid', after: 'revoked' },
        { id: 'a-4802', seq: 4802, at: at(0, '10:02:18'), actor: { kind: 'break-glass' }, action: 'breakglass.signin', target: 'breakglass@acme.example', ip: '203.0.113.24', before: null, after: '30 minutes' },
        { id: 'a-4801', seq: 4801, at: at(0, '09:31:20'), actor: person('Lena W.'), action: 'machine.enrolled', target: 'lena-air', ip: '198.51.100.19', before: null, after: 'enrolled' },
        { id: 'a-4800', seq: 4800, at: at(0, '09:02:44'), actor: person('Arjun K.'), action: 'sso.setting.changed', target: 'Require SSO', ip: '198.51.100.7', before: 'off', after: 'on' },
      ];
  function activity(q: ActivityFilter): ActivityPage {
    return {
      items: filterActivity(log, q, now()),
      facets: { people: distinct(log.map(actorKey)), actions: distinct(log.map((e) => e.action)) },
      chain: { entries: empty ? 0 : 4812, intact: true },
      retentionDays: 365,
    };
  }
  function activityEntry(id: string): ActivityEntryDetail {
    const entry = log.find((e) => e.id === id);
    if (!entry) throw new ConsoleDataError('not-found', `entry ${id}`);
    return {
      entry,
      email: entry.actor.kind === 'person' ? `${entry.actor.name.split(' ')[0]?.toLowerCase() ?? 'someone'}@acme.example` : null,
      signIn: entry.actor.kind === 'person' ? signInOf(entry.actor.name) : null,
      session: entry.actor.kind === 'person' ? 's_8f2c…' : null,
      place: entry.ip === null ? null : 'San Francisco, US',
      targetEmail: entry.action.startsWith('member.') ? 'sam@acme.example' : null,
      hash: '9e4c…a1f0',
      prev: '71b2…0c3d',
      verified: true,
    };
  }

  const ciRuns = (): CiRunsPage => ({ items: [] });

  const library = (): LibraryPage => ({
    policyVersion: 1,
    teamSettings: 6,
    items: [
      { id: 'secrets-paths', title: 'No reading keys or credential files', text: 'Credential folders and .env files, however the command spells the path.', category: 'credentials', kind: 'rule', ref: 'secrets-paths', verdict: 'deny', state: 'default' },
      { id: 'canary', title: 'Decoy keys', text: 'Fake keys beside the real ones; reading or sending one is denied and flagged.', category: 'credentials', kind: 'rule', ref: 'canary', verdict: 'deny', state: 'where-planted' },
      { id: 'sandbox-strict', title: 'Full OS sandbox or nothing', text: 'openmoat run starts an agent only with its whole protection score.', category: 'policy', kind: 'setting', ref: 'sandbox.strict: true', verdict: null, state: null },
      { id: 'package-near-miss', title: 'Look-alike package names', text: 'One letter from a popular name: how malicious packages get in.', category: 'supply-chain', kind: 'rule', ref: 'package-near-miss', verdict: 'review', state: 'default' },
      { id: 'min-release-age', title: 'Only packages a week old', text: 'Hold installs of releases younger than 7 days on every machine.', category: 'supply-chain', kind: 'setting', ref: 'package_min_release_age_days', verdict: null, state: null },
      { id: 'no-publish', title: 'No package publishing from agents', text: 'npm publish, cargo publish and twine upload are denied.', category: 'supply-chain', kind: 'template', ref: 'template', verdict: 'deny', state: null },
      { id: 'injected-input', title: 'Commands from untrusted content', text: 'A host, path or command that came from a page, issue or MCP result.', category: 'execution', kind: 'rule', ref: 'injected-input', verdict: 'review', state: 'default' },
      { id: 'lethal-trifecta', title: 'Private data, untrusted content, a way out', text: 'All three in one session: every send needs review.', category: 'exfiltration', kind: 'rule', ref: 'lethal-trifecta', verdict: 'review', state: 'default' },
      { id: 'staging-egress', title: 'Data packed before it is sent', text: 'Files from outside the project archived, then sent anywhere.', category: 'exfiltration', kind: 'rule', ref: 'staging-egress', verdict: 'review', state: 'default' },
    ],
  });

  const rollout = (): RolloutPage =>
    empty
      ? { bundle: null, previous: null, next: 1, stages: null, counts: { accepted: 0, pending: 0, 'not-fetched': 0, 'not-reported': 0, drifted: 0, failed: 0 }, machines: [], total: 0 }
      : {
          bundle: { name: 'acme', serial: 13, keyHint: '…Q3vX', deny: 2, review: 1, loosened: 0 },
          previous: 12,
          next: 15,
          stages: [
            { share: 10, group: 'CI runners', machines: 22, available: true, accepted: 22, since: null },
            { share: 50, group: null, machines: 107, available: true, accepted: null, since: at(0, '14:10') },
            { share: 100, group: null, machines: 214, available: false, accepted: null, since: null },
          ],
          counts: { accepted: 141, pending: 52, 'not-fetched': 8, 'not-reported': 4, drifted: 6, failed: 3 },
          total: 214,
          machines: [
            { id: 'ci-runner-02', name: 'ci-runner-02', group: 'CI runners', has: 12, state: 'drifted', at: null, by: null, reason: 'edited' },
            { id: 'sam-thinkpad', name: 'sam-thinkpad', group: 'Mobile', has: 12, state: 'pending', at: at(0, '08:12'), by: 'Sam O.', reason: null },
            { id: 'dev-linux-04', name: 'dev-linux-04', group: 'Data', has: 12, state: 'failed', at: null, by: null, reason: 'key-not-trusted' },
            { id: 'win-build-03', name: 'win-build-03', group: 'CI runners', has: null, state: 'not-reported', at: null, by: null, reason: null },
            { id: 'lena-air', name: 'lena-air', group: 'Platform', has: 13, state: 'accepted', at: at(0, '14:11'), by: 'Lena W.', reason: null },
            { id: 'maya-mbp', name: 'maya-mbp', group: 'Platform', has: 13, state: 'accepted', at: at(0, '14:10'), by: 'Maya R.', reason: null },
          ],
        };

  function protection(id: string): MachineProtection {
    const m = ctx.machines.find((x) => x.id === id);
    if (!m) throw new ConsoleDataError('not-found', `machine ${id}`);
    const windows = m.os.toLowerCase().startsWith('windows');
    const silent = m.status === 'silent';
    if (silent) return { sandbox: null, sandboxedStart: null, strict: null, managedHooks: null, proxy: null, decoys: null, gate: null, agentAccount: windows ? null : 'not-applicable' };
    const sandboxed = m.protection === 'hook-and-os-sandbox';
    return {
      sandbox: { on: sandboxed ? m.agents.map((a) => a.name).slice(0, 2) : [], off: sandboxed ? m.agents.map((a) => a.name).slice(2) : m.agents.map((a) => a.name) },
      sandboxedStart: 'off',
      strict: 'off',
      managedHooks: 'off',
      proxy: { state: m.id === 'maya-mbp' ? 'running' : 'not-installed', caTrusted: m.id === 'maya-mbp' },
      decoys: m.id === 'maya-mbp' || m.id === 'lena-air' ? 'on' : 'off',
      gate: 'off',
      agentAccount: windows ? 'off' : 'not-applicable',
    };
  }

  return {
    settings: () => settings,
    saveSettings,
    machineApprovals: (): MachineApprovals => (personal ? { ...approvals, required: false, waiting: [], recent: [] } : approvals),
    setRequired: (required: boolean, ifVersion: number): { version: number } => {
      if (ifVersion !== approvals.version) throw stale(approvals.version);
      approvals = { ...approvals, required, version: approvals.version + 1 };
      return { version: approvals.version };
    },
    decideMachine,
    casesPage,
    caseDetail,
    addNote,
    resolve,
    evidence,
    audit,
    activity,
    activityEntry,
    ciRuns,
    library,
    rollout,
    protection,
  };
}
