// The console's flows end to end (set-up, daily use, the local console, sign-out), each built and
// tested, or shown as planned on screen: a link to the very thing a row is about, the
// states a page passes through (reconnecting, paused, verified, ready), and a control a
// host has turned off drawn disabled with the "Planned" tag, never a claim.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import rules from '@openmoat/facts/rules.json';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { describe, expect, it, vi } from 'vitest';
import { Avatar, ConsoleDataError, ICON, Icon, PlannedButton, PlannedTag, avatarFill, hostTemplateHref } from '../src';
import type { ApprovalOutcome, Decision, StreamStatus } from '../src';
import { ConnectedPanel } from '../src/screens';
import { MAYA, renderConsole, sample } from './helpers';

const RELAY = { answerApprovals: true } as const;
const require = createRequire(import.meta.url);

/** A link's address. */
function hrefOf(name: string | RegExp): string | null {
  return screen.getByRole('link', { name }).getAttribute('href');
}

describe('inbox: each row opens the thing it is about', () => {
  // A row opens its item on the right, where its one place or fix is.
  const openItem = async (name: RegExp): Promise<void> => {
    await userEvent.setup().click(await screen.findByRole('button', { name }));
  };

  it('four-eyes opens the very change through the host’s template', async () => {
    renderConsole({ route: '/inbox', links: { pendingChange: '/acme-labs/changes/{id}', pendingChanges: '/acme-labs/changes' } });
    await openItem(/Four-eyes: Lena W\. proposes disabling SSO/);
    expect(hrefOf('Review change')).toBe('/acme-labs/changes/chg_sso_off');
  });

  it('without a template, or with one that leaves the host, it falls back to the list', async () => {
    renderConsole({ route: '/inbox', links: { pendingChange: 'https://evil.example/{id}', pendingChanges: '/acme-labs/changes' } });
    await openItem(/Four-eyes:/);
    expect(hrefOf('Review change')).toBe('/acme-labs/changes');
  });

  it('a template puts the id in as one path segment', () => {
    expect(hostTemplateHref('/acme/changes/{id}', 'a/../b c')).toBe('/acme/changes/a%2F..%2Fb%20c');
    expect(hostTemplateHref('/acme/changes', 'x')).toBeNull();
    expect(hostTemplateHref('//evil/{id}', 'x')).toBeNull();
    expect(hostTemplateHref(undefined, 'x')).toBeNull();
  });

  it('the MCP-changed row opens MCP servers on its Changes tab, kept in the address', async () => {
    renderConsole({ route: '/inbox' });
    await openItem(/MCP tool definition changed/);
    expect(hrefOf('Compare')).toBe('/mcp?tab=changes');
  });

  it('MCP servers reads its tab from the address', async () => {
    renderConsole({ route: '/mcp?tab=changes' });
    const tabs = await screen.findByRole('group', { name: 'Servers' });
    expect(within(tabs).getByRole('button', { name: /Changes/ }).getAttribute('aria-pressed')).toBe('true');
  });
});

describe('Personal inbox', () => {
  it('nothing waiting: “Nothing waiting” on this person’s machine', async () => {
    const data = sample({ scenario: 'personal' });
    const inbox = await data.inbox();
    vi.spyOn(data, 'inbox').mockResolvedValue({ ...inbox, items: [] });
    renderConsole({ route: '/inbox', data, workspace: MAYA });
    expect(await screen.findByText('Nothing waiting')).toBeTruthy();
    expect(screen.getByText('Every agent on maya-mbp is protected.')).toBeTruthy();
  });
});

describe('approvals: answered by someone else', () => {
  it('the machine refuses a second answer, and the page says nothing else ran', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const used: ApprovalOutcome = { status: 'refused', reason: 'used', machine: 'lena-air', person: 'Lena W.' };
    vi.spyOn(data, 'answerApproval').mockResolvedValue(used);
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const list = await screen.findByRole('region', { name: 'Held calls' });
    await user.click(within(list).getByRole('button', { name: /lena-air/ }));
    const call = await screen.findByRole('region', { name: /on lena-air is waiting on this call/ });
    await user.click(within(call).getByRole('button', { name: /Approve once/ }));
    await user.click(within(call).getByRole('button', { name: 'Confirm approval' }));
    expect((await within(call).findByRole('alert')).textContent).toBe('The machine did not accept the approval. This request was already answered. Nothing else ran.');
  });
});

describe('a control the host turned off: disabled, tagged Planned, and it does nothing', () => {
  for (const [route, label] of [
    ['/findings', 'Export CSV'],
    ['/analytics', 'Export CSV'],
  ] as const) {
    it(`${route}: ${label}`, async () => {
      const user = userEvent.setup();
      const onAction = vi.fn();
      renderConsole({ route, capabilities: { exportData: false }, onAction });
      const button = await screen.findByRole('button', { name: label });
      expect(button.getAttribute('aria-disabled')).toBe('true');
      expect(button.closest('[data-planned]')?.textContent).toContain('Planned');
      await user.click(button);
      expect(onAction).not.toHaveBeenCalled();
    });
  }

  it('the local console does not draw Cloud’s export at all (local note)', async () => {
    renderConsole({ route: '/findings', mode: 'local', data: sample({ scenario: 'personal' }) });
    await screen.findByRole('heading', { level: 1, name: 'Findings' });
    expect(screen.queryByRole('button', { name: 'Export CSV' })).toBeNull();
    expect(screen.queryByText('Planned')).toBeNull();
  });

  it('Policies: New rule without drafts is planned', async () => {
    renderConsole({ route: '/policies', capabilities: { policyDrafts: false } });
    const button = await screen.findByRole('button', { name: 'New rule' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
  });

  it('the building blocks are exported for a host’s own pages', () => {
    render(
      <>
        <PlannedButton label="Rotate key" />
        <PlannedTag />
      </>,
    );
    expect(screen.getByRole('button', { name: 'Rotate key' }).getAttribute('aria-disabled')).toBe('true');
    expect(screen.getAllByText('Planned')).toHaveLength(2);
  });
});

describe('sessions', () => {
  it('no session matches the filters: say so, and Clear filters brings them back', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions?range=7d&q=no-such-agent-anywhere' });
    expect(await screen.findByText('No sessions match these filters')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Clear filters' }));
    await waitFor(() => expect(screen.queryByText('No sessions match these filters')).toBeNull());
    expect(screen.getByRole('table')).toBeTruthy();
  });

  it('none in 24 hours: “Show 7 days” asks for the wider range', async () => {
    const user = userEvent.setup();
    const data = sample();
    const week = await data.sessions({ range: '7d' });
    const sessions = vi.spyOn(data, 'sessions').mockImplementation((q) => Promise.resolve(q.range === '24h' ? { ...week, items: [] } : week));
    renderConsole({ route: '/sessions', data });
    expect(await screen.findByText('No sessions in the last 24 hours')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Show 7 days' }));
    await waitFor(() => expect(sessions).toHaveBeenCalledWith({ range: '7d' }, expect.anything()));
    expect(await screen.findByRole('table')).toBeTruthy();
  });
});

describe('a revoked machine', () => {
  it('its row says who revoked the token and when', async () => {
    renderConsole({ route: '/machines?status=revoked' });
    const row = (await screen.findByRole('link', { name: 'old-laptop' })).closest('tr');
    if (!row) throw new Error('old-laptop has a row');
    expect(within(row).getByText('Token revoked')).toBeTruthy();
    expect(within(row).getByText(/^by Lena W\. · \d{1,2} Oct \d{2}:\d{2}$/)).toBeTruthy();
  });

  it('a revoked row without who and when says “Revoked” only', async () => {
    const data = sample();
    const page = await data.machines({ search: '', protection: 'all' });
    vi.spyOn(data, 'machines').mockResolvedValue({ ...page, items: page.items.map((x) => ({ ...x, revoked: null })) });
    renderConsole({ route: '/machines?status=revoked', data });
    const row = (await screen.findByRole('link', { name: 'old-laptop' })).closest('tr');
    expect(within(row as HTMLElement).getByText('Revoked')).toBeTruthy();
    expect(within(row as HTMLElement).queryByText(/^by /)).toBeNull();
  });

  it('its page carries the revoked banner and offers no second revoke', async () => {
    renderConsole({ route: '/machines/old-laptop' });
    expect(await screen.findByText(/^Revoked by Lena W\. · \d{1,2} Oct\. This machine’s token is refused\.$/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token…' })).toBeNull();
  });
});

describe('machine approvals: the enrol-key basis is planned', () => {
  it('the setting and the recent row tag it', async () => {
    renderConsole({ route: '/machine-approvals' });
    expect((await screen.findByTestId('enrol-key-basis')).textContent).toBe('Enrol keys as well: Planned');
    const row = screen.getByText('ci-runner-08').closest('tr');
    expect(row?.textContent).toContain('enrol key · no admin step');
    expect(row?.textContent).toContain('Planned');
  });
});

describe('fleet health: to the machine, and to Agents', () => {
  it('each target opens its machine; agent issues open Agents', async () => {
    renderConsole({ route: '/fleet' });
    const target = await screen.findByRole('link', { name: 'Open ravi-linux · Gemini CLI' });
    expect(target.getAttribute('href')).toBe('/machines/ravi-linux');
    expect(screen.getAllByRole('link', { name: 'Agents ›' })[0]?.getAttribute('href')).toBe('/agents');
  });

  it('locally, the target is this machine', async () => {
    renderConsole({ route: '/fleet', mode: 'local', data: sample({ scenario: 'personal' }) });
    const links = await screen.findAllByRole('link', { name: /^Open / });
    for (const l of links) expect(l.getAttribute('href')).toBe('/machines/local');
  });
});

describe('live activity', () => {
  it('a dropped stream says “Reconnecting to the stream…”, and comes back', async () => {
    const data = sample();
    let report: ((s: StreamStatus) => void) | undefined;
    vi.spyOn(data, 'subscribeDecisions').mockImplementation((_f, _on, onStatus) => {
      report = onStatus;
      return () => undefined;
    });
    renderConsole({ route: '/live', data });
    await screen.findByRole('heading', { level: 1, name: 'Live' });
    await waitFor(() => expect(report).toBeDefined());
    report?.('reconnecting');
    expect(await screen.findByText('Reconnecting to the stream…')).toBeTruthy();
    expect(screen.getByText('New calls show when the connection is back.')).toBeTruthy();
    expect(screen.getByText('Reconnecting…')).toBeTruthy();
    report?.('live');
    await waitFor(() => expect(screen.queryByText('Reconnecting to the stream…')).toBeNull());
  });

  it('Freeze list says when, and how many arrived since', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/live' });
    await user.click(await screen.findByRole('button', { name: 'Freeze list' }));
    const banner = document.querySelector('.lv-pban');
    expect(banner?.textContent).toBe('List frozen at 14:09:20. 0 new calls since. Agents and checks kept running.Resume');
    expect(screen.getByText('List frozen · 0 new')).toBeTruthy();
    await user.click(screen.getAllByRole('button', { name: 'Resume' })[0] as HTMLElement);
    expect(document.querySelector('.lv-pban')).toBeNull();
    expect(screen.getByRole('button', { name: 'Freeze list' })).toBeTruthy();
  });

  it('a frozen list counts what arrives, and how many of those were held', async () => {
    const user = userEvent.setup();
    const data = sample();
    const [first] = (await data.decisions({ filter: {}, cursor: null, limit: 1 })).items;
    if (first === undefined) throw new Error('the sample has decisions');
    let push: ((d: Decision) => void) | undefined;
    vi.spyOn(data, 'subscribeDecisions').mockImplementation((_f, on) => {
      push = on;
      return () => undefined;
    });
    renderConsole({ route: '/live', data });
    await user.click(await screen.findByRole('button', { name: 'Freeze list' }));
    act(() => {
      push?.({ ...first, id: 'n1', verdict: 'allow' });
      push?.({ ...first, id: 'n2', verdict: 'review' });
      push?.({ ...first, id: 'n3', verdict: 'deny' });
    });
    expect(document.querySelector('.lv-pban')?.textContent).toBe('List frozen at 14:09:20. 3 new calls since, 1 held. Agents and checks kept running.Resume');
    expect(screen.getByText('List frozen · 3 new')).toBeTruthy();
  });

  it('the Verdict and Tool filters carry their icons', async () => {
    renderConsole({ route: '/live' });
    await screen.findAllByRole('button', { name: /^Open / });
    const buttons = [...document.querySelectorAll('.filter-btn')];
    const verdict = buttons.find((b) => b.textContent?.startsWith('Verdict'));
    const tool = buttons.find((b) => b.textContent?.startsWith('Tool'));
    if (verdict === undefined || tool === undefined) throw new Error('Live has Verdict and Tool filters');
    expect(verdict.querySelector('svg path')?.getAttribute('d')).toContain('M8.5 12.5l2.5 2.5 4.5-5');
    expect(tool.querySelector('svg path')?.getAttribute('d')).toContain('M14.7 6.3a4 4 0 0 0-5.4 5.4');
  });

  it('a row opens the call’s details beside the stream; Close shuts them', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/live' });
    const open = (await screen.findAllByRole('button', { name: /^Open / }))[0];
    if (open === undefined) throw new Error('the sample has decisions');
    await user.click(open);
    const drawer = screen.getByRole('complementary', { name: 'Call details' });
    expect(drawer.textContent).toContain('Explain this call in a terminal:');
    expect(drawer.textContent).toContain('openmoat why --last');
    expect(document.querySelector('.lv-row.sel')).not.toBeNull();
    await user.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('complementary', { name: 'Call details' })).toBeNull();
  });

  it('quiet: no calls in the last minute, still streaming', async () => {
    renderConsole({ route: '/live', data: sample({ scenario: 'empty' }) });
    expect(await screen.findByText('Quiet right now')).toBeTruthy();
    expect(screen.getByText('No calls in the last minute. Calls show here within a second of each decision.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Freeze list' })).toBeNull();
  });
});

describe('MCP: names only where a machine shares them', () => {
  it('a server whose machine sets share_names shows its name; another, a keyed hash', async () => {
    renderConsole({ route: '/mcp' });
    const named = await screen.findByRole('region', { name: 'postgres-mcp' });
    expect(named.textContent).toContain('name shared by');
    const hashed = screen.getAllByRole('region').find((r) => /^mcp#[0-9a-f]+…$/.test(r.getAttribute('aria-label') ?? ''));
    if (!hashed) throw new Error('the sample has a server whose machine shares hashes only');
    expect(hashed.textContent).toContain('shares hashes only');
    expect(hashed.textContent).not.toContain('name shared by');
  });
});

describe('secrets: to Findings and Machines', () => {
  it('each deny opens Findings; the machine count opens Machines', async () => {
    renderConsole({ route: '/secrets' });
    expect((await screen.findByRole('link', { name: 'placeholder-egress · deny: see these denies in Findings' })).getAttribute('href')).toBe('/findings');
    expect(hrefOf('token-egress · deny: see these denies in Findings')).toBe('/findings');
    expect(hrefOf('Machines ›')).toBe('/machines');
  });
});

describe('protection: the Windows agent account', () => {
  it('on Windows: off, with its command', async () => {
    renderConsole({ route: '/machines/sam-thinkpad/protection' });
    const row = (await screen.findByText('Windows agent account')).closest('li');
    expect(row?.textContent).toContain('openmoat agent-account setup');
    expect(row?.textContent).toContain('off');
  });

  it('elsewhere: “not on macOS”, n/a, and no command', async () => {
    renderConsole({ route: '/machines/maya-mbp/protection' });
    const row = (await screen.findByText('Windows agent account')).closest('li');
    expect(row?.textContent).toContain('not on macOS');
    expect(row?.textContent).toContain('n/a');
    expect(row?.textContent).not.toContain('openmoat agent-account setup');
  });
});

describe('prompt checks (ADR-154, planned)', () => {
  it('while planned: “Add to draft” is drawn disabled and tagged, and adds nothing', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    renderConsole({ route: '/prompt-checks', onAction });
    const button = await screen.findByRole('button', { name: /^Add to draft v\d+$/ });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    expect(button.closest('[data-planned]')?.textContent).toContain('Planned');
    expect(screen.getByText(/Prompt checks are planned: nothing below is checked yet/)).toBeTruthy();
    await user.click(button);
    expect(onAction).not.toHaveBeenCalled();
  });

  it('where the host checks prompts: the stage goes to the draft, then “Added to draft” and Rollout', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    const data = sample();
    const draft = (await data.policies()).draft;
    if (!draft) throw new Error('the sample has a draft');
    vi.spyOn(data, 'promptChecks').mockResolvedValue({ status: 'available', stage: 'off', week: { denied: 0, warned: 0 } });
    renderConsole({ route: '/prompt-checks', data, onAction });
    expect(await screen.findByText(`Stage for draft acme v${draft.serial}`)).toBeTruthy();
    await user.click(within(screen.getByRole('group', { name: 'Stage' })).getByRole('button', { name: 'monitor' }));
    await user.click(screen.getByRole('button', { name: `Add to draft v${draft.serial}` }));
    expect(onAction).toHaveBeenCalledWith(expect.objectContaining({ type: 'prompt-checks-draft', serial: draft.serial, stage: 'monitor' }));
    const status = screen.getByText(/^Added to draft v/).closest('.callout');
    expect(status?.textContent).toBe(`Added to draft v${draft.serial}. Machines run it after they accept the bundle with openmoat team update. Rollout ›`);
    expect(hrefOf('Rollout ›')).toBe('/policy-rollout');
  });

  it('without policies.edit the controls show and “Add to draft” is hidden', async () => {
    renderConsole({ route: '/prompt-checks', grants: ['policies.publish'] });
    await screen.findByText('Prompt hooks by agent');
    expect(screen.queryByRole('button', { name: /Add to draft/ })).toBeNull();
  });
});

describe('policies: the signing key and rollout', () => {
  it('“Signing key ›” is the host’s page; “Rollout ›” the rollout', async () => {
    renderConsole({ route: '/policies', links: { signingKey: '/acme-labs/settings/signing-key' } });
    expect((await screen.findByRole('link', { name: 'Signing key ›' })).getAttribute('href')).toBe('/acme-labs/settings/signing-key');
    expect(hrefOf('Rollout ›')).toBe('/policy-rollout');
  });

  it('“Publish vN” opens the page that publishes; without one, the rollout', async () => {
    const { unmount } = renderConsole({ route: '/policies', links: { teamRules: '/acme/team-rules' } });
    expect((await screen.findByRole('link', { name: /^Publish v/ })).getAttribute('href')).toBe('/acme/team-rules');
    unmount();
    renderConsole({ route: '/policies' });
    expect((await screen.findByRole('link', { name: /^Publish v/ })).getAttribute('href')).toBe('/policy-rollout');
  });

  it('a serial offered to some machines names its share, and is not called in force', async () => {
    const data = sample();
    const page = await data.policies();
    if (page.bundle === null) throw new Error('the sample has a bundle');
    const stage = { share: 10, group: null, machines: 3, paused: false, others: 2 };
    vi.spyOn(data, 'policies').mockResolvedValue({ ...page, bundle: { ...page.bundle, serial: 3, current: 1, machines: 20, stage } });
    renderConsole({ route: '/policies', data });
    expect(await screen.findByText('offered to 10% (3 of 20)')).toBeTruthy();
    expect(screen.getByText('The other machines are offered v2.')).toBeTruthy();
    expect(screen.getByText(/^1 of 20 accepted v3/)).toBeTruthy();
    expect(screen.queryByText('in force')).toBeNull();
  });

  it('without the host’s link there is no signing-key link', async () => {
    renderConsole({ route: '/policies' });
    await screen.findByText('In force');
    expect(screen.queryByRole('link', { name: 'Signing key ›' })).toBeNull();
  });
});

describe('policy library and new rule', () => {
  it('a refused rule says why, in the host’s words, beside the rule', async () => {
    const user = userEvent.setup();
    const data = sample();
    vi.spyOn(data, 'addDraftRule').mockRejectedValue(new ConsoleDataError('server', 'invalid_input', undefined, 'The draft already has a rule that does this.'));
    renderConsole({ route: '/policies/new', data });
    const dialog = await screen.findByRole('dialog');
    for (const [at, text] of ['No uploads', 'paste.example.com', 'Paste sites are public'].entries()) {
      await user.type(within(dialog).getAllByRole('textbox')[at] as HTMLElement, text);
    }
    await user.click(within(dialog).getByRole('button', { name: /^Add/ }));
    expect((await within(dialog).findByRole('alert')).textContent).toBe('The rule was not added. Nothing changed in the draft. The draft already has a rule that does this.');
  });

  it('the library: no rule matches the search', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/policy-library' });
    await user.type(await screen.findByRole('searchbox', { name: 'Search rules' }), 'zzz-nothing');
    expect(await screen.findByText('No rules match “zzz-nothing”')).toBeTruthy();
  });

  it('the library: group tabs and sections follow the rule categories’ order, only those with entries', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/policy-library' });
    await screen.findByText('Look-alike package names');
    const tabs = within(screen.getByRole('group', { name: 'Group' }))
      .getAllByRole('button')
      .map((b) => b.textContent);
    // The sample library has credentials, exfiltration, supply-chain, execution and policy entries.
    expect(tabs).toEqual(['All', 'Credentials', 'Exfiltration', 'Supply chain', 'Execution', 'Policy']);
    const sections = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(sections).toEqual(['Credentials', 'Exfiltration', 'Supply chain', 'Execution', 'Policy']);
    // A tab shows that category alone.
    await user.click(screen.getByRole('button', { name: 'Execution' }));
    expect(screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual(['Execution']);
    expect(screen.getByText('Commands from untrusted content')).toBeTruthy();
    expect(screen.queryByText('Look-alike package names')).toBeNull();
  });

  it('New rule: the category choices are the rule categories in the facts’ order, Exfiltration first chosen', async () => {
    renderConsole({ route: '/policies/new' });
    const dialog = await screen.findByRole('dialog', { name: 'New rule' });
    const select = within(dialog).getByRole('combobox', { name: /^Category/ }) as HTMLSelectElement;
    expect([...select.options].map((o) => o.value)).toEqual([...rules.categories]);
    expect([...select.options].map((o) => o.textContent)).toEqual(['Credentials', 'Exfiltration', 'Destruction', 'Tampering', 'Persistence', 'Supply chain', 'Execution', 'Network', 'Privacy', 'Workspace', 'Policy', 'Operations']);
    expect(select.value).toBe('exfiltration');
  });

  it('New rule: the session ends while the form is open; the host signs in again over it and the form is kept', async () => {
    const user = userEvent.setup();
    const onSessionExpired = vi.fn();
    const data = sample();
    const add = vi.spyOn(data, 'addDraftRule').mockRejectedValueOnce(new ConsoleDataError('unauthorised'));
    renderConsole({ route: '/policies/new', data, onSessionExpired });
    const dialog = await screen.findByRole('dialog', { name: 'New rule' });
    await user.type(within(dialog).getByPlaceholderText('No uploads to paste sites'), 'No paste sites');
    await user.type(within(dialog).getByLabelText('Patterns, separated by commas'), 'pastebin.example');
    await user.type(within(dialog).getByPlaceholderText(/Paste sites make code public/), 'Code stays private.');
    await user.click(within(dialog).getByRole('button', { name: /^Add to draft v/ }));
    expect((await within(dialog).findByRole('alert')).textContent).toContain('You were signed out. Sign in again; this form is kept.');
    expect(onSessionExpired).toHaveBeenCalledTimes(1);
    expect((within(dialog).getByPlaceholderText('No uploads to paste sites') as HTMLInputElement).value).toBe('No paste sites');
    // "Sign in again" asks the host once more; signed in, the same rule goes through.
    await user.click(within(dialog).getByRole('button', { name: 'Sign in again' }));
    expect(onSessionExpired).toHaveBeenCalledTimes(2);
    await user.click(within(dialog).getByRole('button', { name: /^Add to draft v/ }));
    await waitFor(() => expect(add).toHaveBeenCalledTimes(2));
    expect(add.mock.calls[1]?.[0]).toEqual(add.mock.calls[0]?.[0]);
    expect(await screen.findByText(/^No paste sites is in draft v\d+\./)).toBeTruthy();
  });
});

describe('evidence', () => {
  it('“PDF ready” once the report shows under Past reports', async () => {
    const user = userEvent.setup();
    const data = sample();
    const page = await data.evidence();
    const ready = { id: 'rep-new', name: 'SOC 2 · Q4 2026', period: 'Q4 2026', by: 'Maya R.', pages: 44, packBytes: 18_000_000 };
    const evidence = vi.spyOn(data, 'evidence').mockResolvedValue(page);
    const onAction = vi.fn(() => evidence.mockResolvedValue({ ...page, reports: [ready, ...page.reports] }));
    renderConsole({ route: '/evidence', data, onAction });
    await user.click(await screen.findByRole('button', { name: 'Generate PDF' }));
    expect(onAction).toHaveBeenCalledWith(expect.objectContaining({ type: 'evidence-report', kind: 'pdf' }));
    expect(await screen.findByText('PDF ready · Q4 2026 · 44 pages. Saved under Past reports; the steps to check the pack are inside it.')).toBeTruthy();
  });

  it('summary only: no pack, a one-page summary, and the note', async () => {
    const data = sample();
    const page = await data.evidence();
    vi.spyOn(data, 'evidence').mockResolvedValue({ ...page, pack: false });
    renderConsole({ route: '/evidence', data });
    expect(await screen.findByRole('button', { name: 'Generate one-page summary' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Evidence pack (.zip)' })).toBeNull();
    expect(screen.getByText('This plan includes the one-page summary only.')).toBeTruthy();
  });

  it('a host with no control mapping promises none, and a small pack has its real size', async () => {
    const data = sample();
    const page = await data.evidence();
    const small = { id: 'rep-1', name: 'Pack', period: 'Q4 2026', by: 'Maya R.', pages: 3, packBytes: 9_400 };
    const evidence = vi.spyOn(data, 'evidence').mockResolvedValue({ ...page, frameworks: [], controls: [], reports: [small] });
    const { unmount } = renderConsole({ route: '/evidence', data });
    expect(await screen.findByText('PDF 3 p · pack 9 KB')).toBeTruthy();
    expect(screen.queryByText(/Control mapping|Frameworks|No reports yet/)).toBeNull();
    unmount();
    evidence.mockResolvedValue({ ...page, frameworks: [], controls: [], reports: [] });
    renderConsole({ route: '/evidence', data });
    expect(await screen.findByText('No reports yet')).toBeTruthy();
  });
});

describe('a log entry', () => {
  it('a broken chain says where, and what to do', async () => {
    const data = sample();
    const entry = (await data.activity({ search: '' })).items[0];
    if (!entry) throw new Error('the sample has log entries');
    const detail = await data.activityEntry(entry.id);
    vi.spyOn(data, 'activityEntry').mockResolvedValue({ ...detail, verified: false });
    renderConsole({ route: `/activity/${entry.id}`, data });
    expect(await screen.findByText('✕ broken')).toBeTruthy();
    expect(screen.getByText(`Chain broken before entry #${entry.seq.toLocaleString('en')}. Export the log and send support the entry number.`)).toBeTruthy();
  });

  it('an entry not in the log', async () => {
    const data = sample();
    vi.spyOn(data, 'activityEntry').mockRejectedValue(new ConsoleDataError('not-found'));
    renderConsole({ route: '/activity/a-0', data });
    expect(await screen.findByText('This entry isn’t in the log')).toBeTruthy();
    expect(screen.getByText('It may be past the retention period.')).toBeTruthy();
  });
});

describe('CI runs', () => {
  it('the page says it is planned', async () => {
    renderConsole({ route: '/ci' });
    expect((await screen.findByTestId('ci-planned')).textContent).toBe('PlannedSharing merge-check results from CI runners is planned.');
  });
});

describe('the local console', () => {
  it('a changed MCP definition is accepted on the machine: openmoat mcp accept', async () => {
    renderConsole({ route: '/inbox', mode: 'local', data: sample({ scenario: 'personal' }) });
    await userEvent.setup().click(await screen.findByRole('button', { name: /MCP tool definition changed/ }));
    const row = document.querySelector('.inbox-detail');
    expect(row?.textContent).toContain('its tools are refused until you accept');
    expect(row?.querySelector('.cmd-box')?.textContent).toContain('openmoat mcp accept');
  });

  it('nothing waiting on this machine: the inbox and Approvals say so', async () => {
    const data = sample({ scenario: 'personal' });
    const inbox = await data.inbox();
    const approvals = await data.approvals();
    vi.spyOn(data, 'inbox').mockResolvedValue({ ...inbox, items: [] });
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...approvals, waiting: [] });
    const { unmount } = renderConsole({ route: '/inbox', mode: 'local', data });
    expect(await screen.findByText('Every agent on maya-mbp is protected.')).toBeTruthy();
    unmount();
    renderConsole({ route: '/approvals', mode: 'local', data });
    expect(await screen.findByText('Nothing is waiting for you')).toBeTruthy();
    expect(screen.getByText('Calls held for review on this machine show here.')).toBeTruthy();
  });

  it('a session without taint steps: says so, never “none”', async () => {
    const data = sample({ scenario: 'personal' });
    const row = (await data.sessions({ range: '7d' })).items[0];
    if (!row) throw new Error('the sample has sessions');
    const detail = await data.session(row.id);
    vi.spyOn(data, 'session').mockResolvedValue({ ...detail, taint: null });
    renderConsole({ route: `/sessions/${row.id}`, mode: 'local', data });
    expect(await screen.findByText('OpenMoat does not record taint steps on this machine.')).toBeTruthy();
  });

  it('with --full-text the Call column shows the masked text as the machine sent it', async () => {
    const data = sample({ scenario: 'personal' });
    const page = await data.decisions({ filter: {}, cursor: null, limit: 11 });
    const first = page.items[0];
    if (!first) throw new Error('the sample has decisions');
    const masked = "curl -H 'Authorization: Bearer ••••' https://api.example.dev";
    vi.spyOn(data, 'decisions').mockResolvedValue({ ...page, items: [{ ...first, toolKind: 'shell', call: { shown: 'text', text: masked } }] });
    renderConsole({ route: '/live', mode: 'local', data });
    expect(await screen.findByText(masked)).toBeTruthy();
    expect(screen.getByText('Full text on.')).toBeTruthy();
  });
});

describe('“Connected”, for a host’s setup flow', () => {
  it('renders the agents line, the first decisions and “Go to the console ›” from props alone', async () => {
    const data = sample();
    const first = (await data.decisions({ filter: {}, cursor: null, limit: 3 })).items;
    render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Claude Code', 'Codex', 'Cursor']} first={first} home="/acme-labs" />
      </MemoryRouter>,
    );
    expect(screen.getByRole('heading', { level: 1, name: 'maya-mbp is connected' })).toBeTruthy();
    expect(screen.getByText('Claude Code, Codex and Cursor · metadata only · each call decided on the machine')).toBeTruthy();
    const table = within(screen.getByRole('region', { name: 'First decisions, live' })).getByRole('table', { name: 'First decisions' });
    expect(within(table).getAllByRole('row')).toHaveLength(first.length + 1);
    expect(hrefOf('Go to the console ›')).toBe('/acme-labs');
    expect(screen.getByText('Invite team members later from the Overview.')).toBeTruthy();
  });
});

describe('shared pieces Cloud builds on', () => {
  it('Avatar, its fill and the icons are exported', () => {
    render(
      <>
        <Avatar name="Lena W." />
        <Icon name="plus" />
      </>,
    );
    expect(screen.getByText('LW').className).toContain(`a${avatarFill('Lena W.')}`);
    expect(ICON.plus).toBe('M12 5v14M5 12h14');
  });

  it('an info callout’s title is set in --info-ink, a token of both themes', () => {
    const css = readFileSync(require.resolve('../src/console.css'), 'utf8');
    expect(css).toMatch(/\.callout\.info b,\s*\.callout\.info strong \{\s*color: var\(--info-ink\);/);
    const tokens = readFileSync(require.resolve('@openmoat/ui/tokens.css'), 'utf8');
    expect(tokens.match(/--info-ink: #[0-9a-f]{6};/g)).toEqual(['--info-ink: #0c4a5e;', '--info-ink: #bae6fd;']);
  });
});
