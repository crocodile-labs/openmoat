// Approve is one call for one exact held call: the request id and digest the card was
// drawn with, after a second, confirming click. The console shows what the machine said.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ApprovalOutcome } from '../src';
import { renderConsole, sample } from './helpers';

/** Chooses the waiting call of `machine` in the list, and returns its card. */
async function openCard(machine: string) {
  const list = await screen.findByRole('navigation', { name: 'Held calls waiting' });
  await userEvent.setup().click(within(list).getByRole('button', { name: new RegExp(machine) }));
  return screen.findByRole('article', { name: new RegExp(machine) });
}

async function firstCard() {
  return openCard('lena-air');
}

describe('answering a held call', () => {
  it('sends exactly the card’s request id and digest, once, after confirming', async () => {
    const user = userEvent.setup();
    const data = sample();
    const held = (await data.approvals()).waiting.find((a) => a.machine === 'lena-air');
    if (!held) throw new Error('the sample has held calls');
    const answer = vi.spyOn(data, 'answerApproval');
    renderConsole({ route: '/approvals', data });
    const card = await firstCard();

    await user.click(within(card).getByRole('button', { name: 'Approve once' }));
    expect(answer).not.toHaveBeenCalled();
    const confirm = within(card).getByRole('alertdialog');
    expect(confirm.textContent).toContain('Let this exact call run once on lena-air?');
    const yes = within(confirm).getByRole('button', { name: 'Yes, approve once' });
    expect(document.activeElement).toBe(yes);

    await user.click(yes);
    await waitFor(() => expect(answer).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith({ id: held.id, digest: held.digest, answer: 'approve' }, { idempotencyKey: expect.any(String) as string });
    expect(Object.keys(answer.mock.calls[0]?.[0] ?? {}).sort()).toEqual(['answer', 'digest', 'id']);
    expect(await within(card).findByText(/Approved once\. lena-air checked the approval/)).toBeTruthy();
  });

  it('Cancel sends nothing', async () => {
    const user = userEvent.setup();
    const data = sample();
    const answer = vi.spyOn(data, 'answerApproval');
    renderConsole({ route: '/approvals', data });
    const card = await firstCard();
    await user.click(within(card).getByRole('button', { name: 'Decline' }));
    await user.click(within(card).getByRole('button', { name: 'Cancel' }));
    expect(answer).not.toHaveBeenCalled();
    expect(within(card).queryByRole('alertdialog')).toBeNull();
  });

  it('shows the machine’s refusal, and that nothing ran', async () => {
    const user = userEvent.setup();
    const data = sample();
    const refused: ApprovalOutcome = { status: 'refused', reason: 'rule-not-remote', machine: 'sam-thinkpad', person: 'Sam', remoteRules: ['runs-later'], heldBy: ['git-internals'] };
    vi.spyOn(data, 'answerApproval').mockResolvedValue(refused);
    renderConsole({ route: '/approvals', data });
    const card = await openCard('sam-thinkpad');
    await user.click(within(card).getByRole('button', { name: 'Approve once' }));
    await user.click(within(card).getByRole('button', { name: 'Yes, approve once' }));
    const alert = await within(card).findByRole('alert');
    expect(alert.textContent).toBe(
      'Approval not accepted by the machine. sam-thinkpad lets only runs-later be approved remotely, and this call was held by git-internals. It stays held for Sam. Nothing ran.',
    );
  });

  it('the local console cannot answer: it says where to', async () => {
    renderConsole({ route: '/approvals', mode: 'cloud', capabilities: { answerApprovals: false } });
    const card = await firstCard();
    expect(within(card).queryByRole('button', { name: 'Approve once' })).toBeNull();
    expect(within(card).getByText('openmoat allow --last')).toBeTruthy();
  });

  it('an expired request cannot be answered from a stale page', async () => {
    const data = sample();
    const page = await data.approvals();
    const held = page.waiting.find((a) => a.machine === 'lena-air');
    if (!held) throw new Error('the sample has held calls');
    const answer = vi.spyOn(data, 'answerApproval');
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: [{ ...held, expiresAt: data.now() - 1000 }] });
    renderConsole({ route: '/approvals', data });
    const card = await firstCard();
    expect(within(card).getByText('expired')).toBeTruthy();
    const approve = within(card).getByRole('button', { name: 'Approve once' });
    expect(approve.getAttribute('aria-disabled')).toBe('true');
    await userEvent.setup().click(approve);
    expect(within(card).queryByRole('alertdialog')).toBeNull();
    expect(answer).not.toHaveBeenCalled();
  });

  it('under metadata only, the card says the call is not shown', async () => {
    const data = sample();
    const page = await data.approvals();
    const held = page.waiting.find((a) => a.machine === 'lena-air');
    if (!held) throw new Error('the sample has held calls');
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: [{ ...held, text: null, reason: null }] });
    renderConsole({ route: '/approvals', data });
    expect(await screen.findByText(/sends metadata only, so the call itself is not shown here/)).toBeTruthy();
  });
});
