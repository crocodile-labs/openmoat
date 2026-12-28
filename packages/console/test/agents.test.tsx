// Agents: the list (search, the Machine, Agent and Status filters, each row's state and the
// command that fixes it) and, in Cloud before any machine reported, how to protect one.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { agentStatus } from '../src/features/agents/status';
import { renderConsole, sample } from './helpers';

function rows(): HTMLElement[] {
  return within(screen.getByRole('table')).getAllByRole('row').slice(1);
}

describe('the list', () => {
  it('each row: the agent and its version, its machine, its state, its protection with the fix, its MCP servers', async () => {
    const data = sample();
    const items = (await data.inventory()).items;
    renderConsole({ route: '/agents', data });
    await screen.findByRole('table');
    expect(rows()).toHaveLength(items.length);
    const fix = items.find((r) => agentStatus(r) === 'fix');
    if (fix) {
      const row = rows().find((r) => r.textContent?.includes(fix.machine) && r.textContent.includes(fix.agent) && r.textContent.includes('Needs a fix'));
      expect(row?.textContent).toContain('openmoat doctor --accept');
    }
    expect(screen.getByRole('columnheader', { name: 'Last used' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Export' })).toBeNull();
  });

  it('a hook the agent does not trust yet shows the step in the agent, not a command', async () => {
    const base = sample();
    const page = await base.inventory();
    const first = page.items[0];
    if (first === undefined) throw new Error('the sample has no inventory');
    const codex = { ...first, id: 'm1/codex', machineId: 'mch_1', machine: 'build-mac', agent: 'Codex', hook: 'not-trusted' as const, protection: 'hook-only' as const };
    renderConsole({ route: '/agents', data: { ...base, inventory: async () => ({ ...page, items: [codex] }) } });
    await screen.findByRole('table');
    const row = rows()[0];
    expect(row?.textContent).toContain('Needs a fix');
    expect(row?.textContent).toContain("Open Codex and trust OpenMoat's hooks in /hooks");
    expect(row?.textContent).not.toContain('openmoat doctor --accept');
  });

  it("a row's links open its machine by the machine's id, not its name", async () => {
    const base = sample();
    const page = await base.inventory();
    const first = page.items[0];
    if (first === undefined) throw new Error('the sample has no inventory');
    const row = { ...first, machineId: 'mch_01abc', machine: 'dhanasekarans-macbook-air' };
    renderConsole({ route: '/agents', data: { ...base, inventory: async () => ({ ...page, items: [row] }) } });
    await screen.findByRole('table');
    const links = within(rows()[0] as HTMLElement).getAllByRole('link');
    expect(links.map((l) => l.getAttribute('href'))).toEqual(['/machines/mch_01abc', '/machines/mch_01abc/protection']);
  });

  it('the Status filter keeps the rows in that state, and its list counts them', async () => {
    const user = userEvent.setup();
    const data = sample();
    const items = (await data.inventory()).items;
    const unprotected = items.filter((r) => agentStatus(r) === 'unprotected').length;
    renderConsole({ route: '/agents', data });
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'Status' }));
    const option = screen.getByRole('menuitemradio', { name: new RegExp(`^Unprotected`) });
    expect(option.querySelector('em')?.textContent).toBe(String(unprotected));
    await user.click(option);
    if (unprotected === 0) await waitFor(() => expect(screen.getByText('No agent matches these filters.')).toBeTruthy());
    else await waitFor(() => expect(rows().every((r) => r.textContent?.includes('Unprotected'))).toBe(true));
  });

  it('search finds agents by name', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/agents' });
    await screen.findByRole('table');
    await user.type(screen.getByRole('searchbox', { name: 'Search agents by name or machine' }), 'codex');
    await waitFor(() => expect(rows().every((r) => /codex/i.test(r.textContent ?? ''))).toBe(true));
  });
});

describe('before any machine reported (Cloud)', () => {
  it('three steps, each a command to copy; the system switch changes the install command; the agents it works with', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/agents', data: sample({ scenario: 'empty' }) });
    expect(await screen.findByRole('heading', { name: 'No agents on your machines yet' })).toBeTruthy();
    const commands = () => [...document.querySelectorAll('.cmd-box .code-line')].map((l) => (l.textContent ?? '').replace(/^\$\s*/, ''));
    expect(commands().slice(0, 2)).toEqual(['brew install crocodile-labs/tap/openmoat', 'openmoat init']);
    await user.click(within(screen.getByRole('group', { name: 'Operating system' })).getByRole('button', { name: 'Linux' }));
    expect(commands()[0]).toMatch(/scripts\/install\.sh \| sh$/);
    expect(screen.getByText('Works with')).toBeTruthy();
    expect(screen.getByText('Claude Code')).toBeTruthy();
    await waitFor(() => expect(commands()[2]).toMatch(/^openmoat cloud enrol /));
  });
});
