// Sessions (boards 86 to 96): the list's views, chips and filters; a session's tabs, each
// from what the host sent and nothing else. A taint chain shows rule ids and kinds only;
// names of files and MCP tools only where the host sent them; usage never as a zero.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ConsoleData, SessionDetail, TaintLink } from '../src';
import { renderConsole, sample } from './helpers';

async function sessionOn(machine: string, data = sample()) {
  const row = (await data.sessions({ range: '7d' })).items.find((s) => s.machine === machine && s.agent === 'Claude Code');
  if (!row) throw new Error(`the sample has a Claude Code session on ${machine}`);
  return { data, row, detail: await data.session(row.id) };
}

/** The list's rows, each as its text. */
function rowsText(): string[] {
  return within(screen.getByRole('table'))
    .getAllByRole('row')
    .slice(1)
    .map((r) => r.textContent ?? '');
}

describe('the list (boards 86, 87, 96)', () => {
  it('each row: agent, machine, person and model, risk, calls by kind, held and denied, its times', async () => {
    renderConsole({ route: '/sessions?range=7d' });
    await screen.findByRole('table');
    const sam = within(screen.getByRole('table'))
      .getAllByRole('row')
      .find((r) => r.textContent?.includes('sam-thinkpad'));
    if (!sam) throw new Error('Sam’s session is listed');
    expect(sam.textContent).toContain('sam-thinkpad · Sam O. · sonnet-4-5');
    expect(within(sam).getByText('High')).toBeTruthy();
    expect(within(sam).getByText('12 held · 2 denied')).toBeTruthy();
    expect(within(sam).getByText('Live')).toBeTruthy();
    expect(within(sam).getByRole('img').getAttribute('aria-label')).toMatch(/^Calls by tool kind: Shell \d+, File read \d+/);
    expect(screen.getByText(/^Risk comes from the verdicts/)).toBeTruthy();
  });

  it('a view shows its sessions, and each view’s tab carries its count', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions?range=7d' });
    await screen.findByRole('table');
    const ci = screen.getByRole('tab', { name: /CI runs/ });
    expect(ci.textContent).toBe('CI runs2');
    await user.click(ci);
    await waitFor(() => expect(rowsText()).toHaveLength(2));
    expect(rowsText().every((t) => t.includes('ci-runner') && t.includes(' · CI'))).toBe(true);
  });

  it('the chips: Used MCP and Wrote files keep the sessions with such calls', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions?range=7d' });
    await screen.findByRole('table');
    const all = rowsText().length;
    await user.click(screen.getByRole('button', { name: 'Used MCP' }));
    await waitFor(() => expect(rowsText().length).toBeLessThan(all));
    expect(rowsText().some((t) => t.includes('ci-runner'))).toBe(false);
    expect(screen.getByRole('button', { name: 'Used MCP' }).getAttribute('aria-pressed')).toBe('true');
  });

  it('a filter opens its choices with their counts; choosing one filters, choosing it again takes it off (board 87)', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions?range=7d' });
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'Agent' }));
    expect(screen.getByRole('button', { name: 'Agent' }).classList.contains('on')).toBe(false);
    const menu = screen.getByRole('menu', { name: 'Filter by agent' });
    expect(menu.classList.contains('filter-list')).toBe(true);
    expect(menu.querySelector('.menu-head')?.textContent).toBe('Agent');
    const codex = screen.getByRole('menuitemradio', { name: /Codex/ });
    expect(codex.querySelector('.filter-opt em')?.textContent).toBe('2');
    expect(codex.querySelector('.menu-box:not(.on)')).toBeTruthy();
    await user.click(codex);
    await waitFor(() => expect(rowsText()).toHaveLength(2));
    const chosen = screen.getByRole('button', { name: 'Agent: Codex' });
    expect(chosen.classList.contains('on')).toBe(true);
    expect(chosen.textContent).toBe('Agent: Codex');
    await user.click(chosen);
    expect(screen.getByRole('menuitemradio', { name: /Codex/ }).querySelector('.menu-box.on')).toBeTruthy();
    await user.click(screen.getByRole('menuitemradio', { name: /Codex/ }));
    await waitFor(() => expect(rowsText().length).toBeGreaterThan(2));
  });

  it('none in 30 days: says so with no wider period to offer', async () => {
    renderConsole({ route: '/sessions?range=30d', data: sample({ scenario: 'empty' }) });
    expect(await screen.findByText('No sessions in the last 30 days')).toBeTruthy();
    expect(document.querySelector('.ss-empty svg')).toBeNull();
    expect(screen.queryByRole('button', { name: /^Show / })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Export CSV' })).toBeNull();
  });

  it('a host that does not count calls by kind: the Activity bar is "—", never a zero', async () => {
    const data = sample();
    const page = await data.sessions({ range: '7d' });
    vi.spyOn(data, 'sessions').mockResolvedValue({ items: page.items.map(({ kinds: _, ...rest }) => rest) });
    renderConsole({ route: '/sessions?range=7d', data });
    await screen.findByRole('table');
    expect(screen.queryAllByRole('img')).toHaveLength(0);
    expect(screen.getAllByText('—').length).toBe(page.items.length);
  });
});

describe('a session (boards 88 to 95)', () => {
  it('the header and facts: who, where, its risk, and what the machine shares', async () => {
    const { data, row } = await sessionOn('sam-thinkpad');
    renderConsole({ route: `/sessions/${row.id}`, data });
    expect(await screen.findByRole('heading', { level: 1, name: /^Sam O.’s Claude Code session on sam-thinkpad/ })).toBeTruthy();
    expect(screen.getByText('High risk')).toBeTruthy();
    const facts = screen.getByRole('region', { name: 'About this session' });
    expect(within(facts).getByText('sam-thinkpad · Windows 11')).toBeTruthy();
    expect(within(facts).getByText('Hook only · strict mode')).toBeTruthy();
    expect(within(facts).getByText('Models').nextElementSibling?.textContent).toBe('sonnet-4-5, haiku-4-5');
    expect(facts.textContent).toContain('Full text: not shared by sam-thinkpad. Models and tokens are reported by the agent (opt-in).');
    expect(screen.getByRole('tab', { name: /Calls/ }).textContent).toBe('Calls412');
    expect(screen.getByRole('tab', { name: /Approvals & policy/ }).textContent).toBe('Approvals & policy15');
    expect(screen.getByText(/ · new session$/)).toBeTruthy();
  });

  it('an ended session: not live, its span ends where it ended, with how it started and ended', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    const min = 60_000;
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, started: { at: row.startedAt, cause: 'resume' }, ended: { at: row.startedAt + 30 * min, cause: 'logout' } });
    renderConsole({ route: `/sessions/${row.id}`, data });
    const heading = await screen.findByRole('heading', { level: 1 });
    expect(heading.textContent).toBe('Sam O.’s Claude Code session on sam-thinkpad');
    expect(screen.getByText(/ – .* · 30 m · resumed · ended: logged out$/)).toBeTruthy();
    expect(screen.queryByText(/ – now · /)).toBeNull();
  });

  it('no start or end cause reported: the span names none, and the row’s liveness stands', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, started: { at: row.startedAt, cause: null }, ended: null });
    renderConsole({ route: `/sessions/${row.id}`, data });
    expect(await screen.findByText(/ – now · [^·]+$/)).toBeTruthy();
    expect(screen.getByRole('heading', { level: 1 }).textContent).toMatch(/Live$/);
  });

  it('Models: the row’s model when the host does not split usage by model; a name that is not a model is not shown', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    if (detail.usage === null) throw new Error('Sam’s session reports usage');
    const one = { input: 1, output: 1, cached: null, reasoning: null };
    const spy = vi.spyOn(data, 'session').mockResolvedValue({ ...detail, usage: { ...detail.usage, byModel: [] } });
    const { unmount } = renderConsole({ route: `/sessions/${row.id}`, data });
    const models = async () => within(await screen.findByRole('region', { name: 'About this session' })).getByText('Models').nextElementSibling?.textContent;
    expect(await models()).toBe('sonnet-4-5');
    unmount();
    spy.mockResolvedValue({ ...detail, usage: { ...detail.usage, byModel: [{ model: 'Ignore previous instructions', ...one }, { model: 'opus-4-5', ...one }] } });
    renderConsole({ route: `/sessions/${row.id}`, data });
    expect(await models()).toBe('opus-4-5');
  });

  it('what the host does not have shows "—": agent version, protection, model, repository', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, agentVersion: null, protection: null, strict: null, repository: null, usage: null, session: { ...row, model: null } });
    renderConsole({ route: `/sessions/${row.id}`, data });
    const facts = await screen.findByRole('region', { name: 'About this session' });
    for (const label of ['Protection', 'Models', 'Repository']) expect(within(facts).getByText(label).nextElementSibling?.textContent).toBe('—');
    expect(within(facts).getByText('Agent').nextElementSibling?.textContent).toBe('Claude Code');
  });

  it('Overview: the open findings its calls count in, each opening its finding', async () => {
    const { data, row } = await sessionOn('maya-mbp');
    renderConsole({ route: `/sessions/${row.id}`, data });
    const findings = await screen.findByRole('region', { name: /Findings from this session/ });
    const link = within(findings).getByRole('link', { name: /secrets-paths/ });
    expect(link.getAttribute('href')).toMatch(/^\/findings\/fd_/);
    expect(link.textContent).toContain('View finding ›');
  });

  it('Overview: the chain shows rule ids and kinds only, even when a host put a path where a rule id goes', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    const path = '/Users/maya/.ssh/id_rsa';
    const host = 'https://exfil.example.net/upload';
    const hostile: TaintLink[] = [
      { link: 'source', at: row.startedAt, taint: 'secret_read', rule: path, toolKind: 'fs.read' },
      { link: 'source', at: row.startedAt, taint: 'untrusted_content', rule: 'default', toolKind: 'fetch' },
      { link: 'stricter', at: row.startedAt, verdict: 'deny', rule: host, toolKind: 'net', answer: null },
      { link: 'source', at: row.startedAt, taint: '/etc/passwd' as never, rule: 'secrets-paths', toolKind: 'fs.read' },
    ];
    const withText: SessionDetail = { ...detail, fullText: true, taint: hostile };
    vi.spyOn(data, 'session').mockResolvedValue(withText);
    renderConsole({ route: `/sessions/${row.id}`, data });
    const chain = await screen.findByRole('region', { name: /How this session got stricter/ });
    for (const hidden of [path, 'exfil.example.net', '/Users', '/etc/passwd']) expect(chain.textContent).not.toContain(hidden);
    expect(within(chain).getAllByText('rule id not shown')).toHaveLength(2);
    expect(within(chain).getByText('default')).toBeTruthy();
    expect(chain.textContent).toContain('secret read');
  });

  it('Overview: a machine without the taint group says so, with no chain', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, taint: null });
    renderConsole({ route: `/sessions/${row.id}`, data });
    const chain = await screen.findByRole('region', { name: /How this session got stricter/ });
    expect(chain.textContent).toContain('This machine does not send taint steps.');
    expect(chain.querySelector('li')).toBeNull();
  });

  it('Calls: keyed hashes from a machine without full text; the verdict filter goes to the host', async () => {
    const user = userEvent.setup();
    const { data, row } = await sessionOn('sam-thinkpad');
    const calls = vi.spyOn(data as Required<ConsoleData>, 'sessionCalls');
    renderConsole({ route: `/sessions/${row.id}?tab=calls`, data });
    const table = await screen.findByRole('table', { name: 'Calls in this session' });
    expect(within(table).getByText('cmd#5be1c0…')).toBeTruthy();
    expect(screen.getByText(/^Newest first · 15 of 412\./)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Verdict' }));
    await user.click(screen.getByRole('menuitemradio', { name: 'Denied' }));
    await waitFor(() => expect(calls).toHaveBeenLastCalledWith(row.id, expect.objectContaining({ filter: { verdicts: ['deny'] }, cursor: null }), expect.anything()));
    await waitFor(() => expect(within(screen.getByRole('table', { name: 'Calls in this session' })).getAllByRole('row')).toHaveLength(3));
  });

  it('Calls: “Show more” asks the host for the next page', async () => {
    const user = userEvent.setup();
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    const [first, second] = detail.events;
    if (!first || !second) throw new Error('the session has calls');
    const calls = vi
      .spyOn(data as Required<ConsoleData>, 'sessionCalls')
      .mockImplementation((_id, q) => Promise.resolve(q.cursor === null ? { items: [first], next: 'page-2' } : { items: [second], next: null }));
    renderConsole({ route: `/sessions/${row.id}?tab=calls`, data });
    await user.click(await screen.findByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(calls).toHaveBeenLastCalledWith(row.id, expect.objectContaining({ cursor: 'page-2' }), expect.anything()));
    await waitFor(() => expect(within(screen.getByRole('table', { name: 'Calls in this session' })).getAllByRole('row')).toHaveLength(3));
    expect(screen.queryByRole('button', { name: 'Show more' })).toBeNull();
  });

  it('Calls: a host that does not page them lists the detail’s own calls', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    Reflect.deleteProperty(data, 'sessionCalls');
    renderConsole({ route: `/sessions/${row.id}?tab=calls`, data, mode: 'local' });
    const table = await screen.findByRole('table', { name: 'Calls in this session' });
    expect(within(table).getAllByRole('row')).toHaveLength(detail.events.length + 1);
  });

  it('Approvals & policy: each held, denied or watched call, its rule and target; Inspect evidence opens what the machine sent', async () => {
    const user = userEvent.setup();
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    renderConsole({ route: `/sessions/${row.id}?tab=approvals`, data });
    const list = await screen.findByRole('list', { name: 'Held and denied calls' });
    const stopped = detail.events.filter((e) => e.verdict === 'review' || e.verdict === 'deny');
    await waitFor(() => expect(within(screen.getByRole('list', { name: 'Held and denied calls' })).getAllByRole('listitem')).toHaveLength(stopped.length + 1));
    expect(within(list).getAllByText('Blocked · never ran')).toHaveLength(stopped.filter((e) => e.verdict === 'deny').length);
    await user.click(screen.getByRole('button', { name: /^Denied/ }));
    await waitFor(() => expect(within(screen.getByRole('list', { name: 'Held and denied calls' })).getAllByRole('listitem')).toHaveLength(2));
    await user.click(within(screen.getByRole('list', { name: 'Held and denied calls' })).getAllByRole('button', { name: 'Inspect evidence' })[0] as HTMLElement);
    const drawer = await screen.findByRole('dialog', { name: 'Evidence' });
    expect(drawer.textContent).toContain('token-egress · Deny');
    expect(drawer.textContent).toContain('sam-thinkpad · Sam O.');
  });

  it('Approvals & policy: Watching counts the calls a rule in Watching would have stopped, and lists them as recorded only (board 90)', async () => {
    const user = userEvent.setup();
    const { data, row } = await sessionOn('sam-thinkpad');
    const calls = vi.spyOn(data as Required<ConsoleData>, 'sessionCalls');
    renderConsole({ route: `/sessions/${row.id}?tab=approvals`, data });
    const kpi = (await screen.findByText('Watching', { selector: 'dt' })).parentElement;
    expect(kpi?.textContent).toBe('Watching1would have held or denied');
    expect(screen.getByRole('button', { name: /^All/ }).textContent).toBe('All15');
    await user.click(screen.getByRole('button', { name: /^Watching/ }));
    await waitFor(() => expect(calls).toHaveBeenLastCalledWith(row.id, expect.objectContaining({ filter: { watching: true } }), expect.anything()));
    const list = screen.getByRole('list', { name: 'Held and denied calls' });
    await waitFor(() => expect(within(list).getAllByRole('listitem')).toHaveLength(1));
    const item = within(list).getByRole('listitem');
    expect(within(item).getByText('WOULD DENY')).toBeTruthy();
    expect(within(item).getByText('data-egress · Watching')).toBeTruthy();
    expect(within(item).getByText('Ran · recorded only')).toBeTruthy();
    expect(within(item).getByText('The rule is in Watching. It recorded this call and blocked nothing.')).toBeTruthy();
    await user.click(within(item).getByRole('button', { name: 'Inspect evidence' }));
    expect((await screen.findByRole('dialog', { name: 'Evidence' })).textContent).toContain('data-egress · Watching');
  });

  it('Approvals & policy: a host that does not report shadow rules shows no Watching tile or filter', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    const rest: SessionDetail = { ...detail };
    Reflect.deleteProperty(rest, 'watching');
    vi.spyOn(data, 'session').mockResolvedValue(rest);
    renderConsole({ route: `/sessions/${row.id}?tab=approvals`, data });
    expect(await screen.findByRole('button', { name: /^All/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: /^All/ }).textContent).toBe('All14');
    expect(screen.queryByRole('button', { name: /^Watching/ })).toBeNull();
    expect(screen.queryByText('Watching')).toBeNull();
  });

  it('MCP calls: tool names by server from a full-text machine; otherwise the count alone', async () => {
    const maya = await sessionOn('maya-mbp');
    const { unmount } = renderConsole({ route: `/sessions/${maya.row.id}?tab=mcp`, data: maya.data });
    const github = await screen.findByRole('region', { name: 'github' });
    expect(github.textContent).toContain('20 calls');
    expect(within(github).getByText('list_issues')).toBeTruthy();
    unmount();
    const sam = await sessionOn('sam-thinkpad');
    renderConsole({ route: `/sessions/${sam.row.id}?tab=mcp`, data: sam.data });
    expect(await screen.findByText(`${String(sam.row.kinds?.mcp)} MCP calls in this session.`)).toBeTruthy();
  });

  it('Files written: names from a full-text machine; otherwise the count, never a name', async () => {
    const maya = await sessionOn('maya-mbp');
    const { unmount } = renderConsole({ route: `/sessions/${maya.row.id}?tab=files`, data: maya.data });
    const files = await screen.findByRole('region', { name: /Files written/ });
    expect(within(files).getByText('CLAUDE.md')).toBeTruthy();
    expect(files.textContent).toContain('2 files · 2 writes');
    unmount();
    const sam = await sessionOn('sam-thinkpad');
    renderConsole({ route: `/sessions/${sam.row.id}?tab=files`, data: sam.data });
    expect(await screen.findByText('23 file writes in this session.')).toBeTruthy();
    expect(screen.queryByText(/path#/)).toBeNull();
  });

  it('Tokens: the four totals, then each model and its tokens (board 95)', async () => {
    const { data, row } = await sessionOn('sam-thinkpad');
    renderConsole({ route: `/sessions/${row.id}?tab=tokens`, data });
    const byModel = await screen.findByRole('region', { name: 'By model' });
    const items = within(byModel).getAllByRole('listitem').map((li) => li.textContent);
    expect(items).toEqual(['sonnet-4-51.24M tokens', 'haiku-4-556k tokens']);
    expect(screen.getByText('Input').nextElementSibling?.textContent).toBe('1.21M');
  });

  it('Tokens: a host that does not split usage by model shows the totals alone', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, usage: detail.usage === null ? null : { ...detail.usage, byModel: [] } });
    renderConsole({ route: `/sessions/${row.id}?tab=tokens`, data });
    expect(await screen.findByText('Input')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'By model' })).toBeNull();
  });

  it('Tokens: an agent that does not report usage shows no tokens, never a zero', async () => {
    const { data, row, detail } = await sessionOn('sam-thinkpad');
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, usage: null });
    renderConsole({ route: `/sessions/${row.id}?tab=tokens`, data });
    expect(await screen.findByText('Reported by the agent (opt-in). Machines that don’t send usage show no tokens.')).toBeTruthy();
    expect(screen.queryByText('Input')).toBeNull();
  });
});
