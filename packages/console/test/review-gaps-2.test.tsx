// The design review's second round (changelog 954): rollout and publish say what is
// planned, a change that lowers security ranks P1, the row actions fit their card, and the
// first set-up step says why `openmoat doctor --accept` is a step of its own.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { InboxItem } from '../src';
import { LOWERS_SECURITY, inboxPriority, rankInbox } from '../src/lib/priority';
import { ALLOW_LAST, allowCommand, callCode } from '../src/lib/ids';
import { renderConsole, sample } from './helpers';

/** The text an element's aria-describedby points at. */
function description(el: Element): string {
  return (el.getAttribute('aria-describedby') ?? '')
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? '')
    .join(' ');
}

const base = { priority: 'p3', mine: false } as const;
const fourEyes = (changeType: 'sso-off' | 'two-factor-off' | 'rule-widen' | 'safeguard-off' | 'other' | undefined): InboxItem => ({
  ...base,
  id: `fe-${changeType ?? 'none'}`,
  kind: 'four-eyes',
  by: 'Lena W.',
  change: 'a change',
  expiresAt: 0,
  ...(changeType === undefined ? {} : { changeType }),
});
const joinRequest: InboxItem = { id: 'join', kind: 'join-request', priority: 'p1', mine: false, person: 'Priya N.', email: 'priya@acme.example', domain: null, at: 0 };

describe('the held call’s own command', () => {
  it('names the call by its code; without a request id only --last is left', () => {
    const id = '5be1c0aa'.padEnd(32, '0');
    expect(callCode(id)).toBe('5be1c0');
    expect(allowCommand(id)).toBe('openmoat allow 5be1c0');
    for (const unknown of [undefined, null, '', 'cmd#5be1c0', id.toUpperCase(), `${id}0`]) {
      expect(allowCommand(unknown)).toBe(ALLOW_LAST);
    }
  });
});

describe('inbox priority comes from the change’s type', () => {
  it('a change that lowers security is P1 whatever the host gave it; others keep theirs', () => {
    for (const t of LOWERS_SECURITY) expect(inboxPriority(fourEyes(t))).toBe('p1');
    expect([...LOWERS_SECURITY].sort()).toEqual(['rule-widen', 'safeguard-off', 'sso-off', 'two-factor-off']);
    expect(inboxPriority(fourEyes('other'))).toBe('p3');
    expect(inboxPriority(fourEyes(undefined))).toBe('p3');
  });

  it('ranks it above a join request, below held calls', () => {
    const approvals: InboxItem = { id: 'approvals', kind: 'approvals', priority: 'p1', mine: true, calls: [] };
    const ranked = rankInbox([joinRequest, fourEyes('other'), fourEyes('sso-off'), approvals]).map((i) => i.id);
    expect(ranked).toEqual(['approvals', 'fe-sso-off', 'join', 'fe-other']);
  });

  it('the Inbox shows "Lena proposes disabling SSO" as P1, above the join request', async () => {
    renderConsole({ route: '/' });
    const list = await screen.findByRole('region', { name: 'Needs a person' });
    const rows = within(list).getAllByRole('listitem');
    const sso = rows.findIndex((r) => /Four-eyes: Lena W\. proposes disabling SSO/.test(r.textContent ?? ''));
    const joinRow = rows.findIndex((r) => /asked to join/.test(r.textContent ?? ''));
    expect(sso).toBeGreaterThanOrEqual(0);
    expect(sso).toBeLessThan(joinRow);
    expect(within(rows[sso] as HTMLElement).getByLabelText(/P1|priority 1/i)).toBeTruthy();
  });
});

describe('rollout and publish say what is planned (F-5-24, F-5-21)', () => {
  it('rollout: the page and its stages are tagged Planned, and the stage action is off with its reason', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    renderConsole({ route: '/policy-rollout', onAction });
    const title = await screen.findByRole('heading', { level: 1, name: 'Policy rollout' });
    expect(title.parentElement?.textContent).toContain('Planned');
    expect((await screen.findByText('Stages')).parentElement?.textContent).toMatch(/Planned.*openmoat team update --from <url>, which is planned \(ADR-155\)/);
    const next = screen.getByRole('button', { name: 'Make available to the next stage' });
    expect(next.getAttribute('aria-disabled')).toBe('true');
    expect(description(next)).toMatch(/--from <url>, which is planned/);
    await user.click(next);
    expect(onAction).not.toHaveBeenCalled();
  });

  it('policies: Download to sign, then Upload signed bundle (Planned), then Publish', async () => {
    renderConsole({ route: '/policies' });
    const upload = await screen.findByRole('button', { name: 'Upload signed bundle' });
    expect(upload.getAttribute('aria-disabled')).toBe('true');
    expect(description(upload)).toBe('Planned: uploads become a draft; publishing is a separate step.');
    expect(upload.closest('[data-planned="true"]')?.textContent).toContain('Planned');
    const download = screen.getByRole('button', { name: 'Download to sign' });
    expect(download.compareDocumentPosition(upload) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe('row actions fit inside their card (F-5-10)', () => {
  const css = readFileSync(join(__dirname, '..', 'src/console.css'), 'utf8');

  it('the row-action column is only as wide as what it holds', () => {
    const start = css.indexOf('.tbl th.row-act,\n.tbl td.row-act {');
    expect(start).toBeGreaterThanOrEqual(0);
    const rule = css.slice(start, css.indexOf('}', start));
    expect(rule).toContain('width: 1px');
    expect(rule).toContain('white-space: nowrap');
  });

  it('Machines: the "…" column uses it, and the agents wrap instead of holding the row wide', async () => {
    renderConsole({ route: '/machines' });
    const menu = (await screen.findAllByRole('button', { name: /^Actions for / }))[0];
    const cell = menu?.closest('td');
    expect(cell?.classList.contains('row-act')).toBe(true);
    const table = cell?.closest('table');
    const head = table?.querySelector('thead th:last-child');
    expect(head?.classList.contains('row-act')).toBe(true);
    const agents = within(cell?.closest('tr') as HTMLElement).getByText(/Claude Code/);
    expect(agents.classList.contains('clip')).toBe(false);
  });

  it('every other table with a row-action column uses it too', async () => {
    for (const route of ['/policy-rollout', '/machine-approvals', '/evidence']) {
      const { unmount } = renderConsole({ route });
      // The table whose last column is the row actions: a header with no visible label.
      const heads = (): Element[] => [...document.querySelectorAll('table thead th:last-child')].filter((th) => th.querySelector('.sr-only') !== null);
      await waitFor(() => expect(heads().length, route).toBeGreaterThan(0));
      for (const th of heads()) expect(th.classList.contains('row-act'), route).toBe(true);
      unmount();
    }
  });
});

describe('the first set-up step says why the accept line is there (ADR-148)', () => {
  const sentence = 'You accept on the machine: openmoat doctor --accept starts sending, and only a person at the terminal can run it.';

  it('Inbox, no machines yet (F-3-2): beside the enrol commands', async () => {
    renderConsole({ route: '/', data: sample({ scenario: 'empty' }) });
    const card = await screen.findByRole('region', { name: 'No machines yet' });
    expect(within(card).getByText((_, el) => el?.tagName === 'P' && el.textContent === sentence)).toBeTruthy();
  });

  it('Connect (F-3-1): under the title, before the command box', async () => {
    renderConsole({ route: '/connect', data: sample({ scenario: 'empty' }) });
    const note = await screen.findByText((_, el) => el?.tagName === 'P' && el.textContent === sentence);
    expect(note.querySelector('code')?.textContent).toBe('openmoat doctor --accept');
  });
});
