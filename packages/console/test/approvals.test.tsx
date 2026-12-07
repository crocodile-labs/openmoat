// Answering a held call (F-5-3, F-10-3, ADR-152 §7). Until the relay exists, every call is
// answered at its machine: the console shows `openmoat allow <call-id>` and no Approve
// button. Where the relay is on (the `answerApprovals` capability) and the call's machine
// takes a relayed answer, Approve is one call for one exact held call, after a second,
// confirming click; never for the person's own call, and never for a deny.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ApprovalOutcome } from '../src';
import { renderConsole, sample } from './helpers';

const RELAY = { answerApprovals: true } as const;

/** Chooses the waiting call of `machine` in the list, and returns its detail. */
async function openCall(machine: string) {
  const list = await screen.findByRole('region', { name: 'Held calls' });
  await userEvent.setup().click(within(list).getByRole('button', { name: new RegExp(machine) }));
  return screen.findByRole('region', { name: new RegExp(`on ${machine} is waiting on this call`) });
}

/** The command that approves exactly the held call with request id `id` at its machine. */
const allowOne = (id: string): string => `openmoat allow ${id.slice(0, 6)}`;

/** The request id of `machine`'s waiting call in `data`. */
async function heldId(data: ReturnType<typeof sample>, machine: string): Promise<string> {
  const held = (await data.approvals()).waiting.find((a) => a.machine === machine);
  if (!held) throw new Error('the sample has held calls');
  return held.id;
}

describe('answering a held call: the relay is PLANNED', () => {
  it('by default the console answers nothing: each call shows its machine’s command', async () => {
    const data = sample();
    const answer = vi.spyOn(data, 'answerApproval');
    const id = await heldId(data, 'lena-air');
    renderConsole({ route: '/approvals', data });
    const call = await openCall('lena-air');
    expect(within(call).queryByRole('button', { name: 'Approve once' })).toBeNull();
    expect(within(call).queryByRole('button', { name: 'Decline' })).toBeNull();
    expect(within(call).getByRole('heading', { name: 'Answer on lena-air' })).toBeTruthy();
    // Exactly this call, by its id: never `--last`, which takes the newest review.
    expect(within(call).getByText(allowOne(id))).toBeTruthy();
    expect(within(call).queryByText('openmoat allow --last')).toBeNull();
    expect(answer).not.toHaveBeenCalled();
  });

  it('with the relay on but a machine that does not take it, still the command', async () => {
    const data = sample();
    const id = await heldId(data, 'lena-air');
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    expect(within(call).queryByRole('button', { name: 'Approve once' })).toBeNull();
    expect(within(call).getByText(allowOne(id))).toBeTruthy();
  });

  it('the list names each call by the code the machine takes', async () => {
    const data = sample();
    const id = await heldId(data, 'lena-air');
    renderConsole({ route: '/approvals', data });
    const list = await screen.findByRole('region', { name: 'Held calls' });
    const item = within(list).getByRole('button', { name: /lena-air/ });
    expect(within(item).getByText(id.slice(0, 6))).toBeTruthy();
  });

  it('the inbox shows the command for each held call, and no buttons', async () => {
    const data = sample();
    const inbox = await data.inbox();
    const calls = inbox.items.flatMap((i) => (i.kind === 'approvals' ? i.calls : []));
    expect(calls.length).toBeGreaterThan(1);
    renderConsole({ route: '/', data });
    const list = await screen.findByRole('region', { name: 'Needs a person' });
    for (const c of calls) expect(within(list).getByText(allowOne(c.id))).toBeTruthy();
    expect(within(list).queryByText('openmoat allow --last')).toBeNull();
    expect(within(list).queryByRole('button', { name: 'Approve' })).toBeNull();
  });
});

describe('answering a held call: where the relay is on', () => {
  it('sends exactly the call’s request id and digest, once, after confirming', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const held = (await data.approvals()).waiting.find((a) => a.machine === 'lena-air');
    if (!held) throw new Error('the sample has held calls');
    const answer = vi.spyOn(data, 'answerApproval');
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');

    await user.click(within(call).getByRole('button', { name: /Approve once/ }));
    expect(answer).not.toHaveBeenCalled();
    const confirm = within(call).getByRole('alertdialog');
    expect(confirm.textContent).toContain('Let this exact call run once on lena-air?');
    const yes = within(confirm).getByRole('button', { name: 'Yes, approve once' });
    expect(document.activeElement).toBe(yes);

    await user.click(yes);
    await waitFor(() => expect(answer).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith({ id: held.id, digest: held.digest, answer: 'approve' }, { idempotencyKey: expect.any(String) as string });
    expect(Object.keys(answer.mock.calls[0]?.[0] ?? {}).sort()).toEqual(['answer', 'digest', 'id']);
    expect(await within(call).findByText(/Approved once\. lena-air checked the approval/)).toBeTruthy();
  });

  it('A opens the confirmation and answers nothing by itself; Cancel sends nothing', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const answer = vi.spyOn(data, 'answerApproval');
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    await user.keyboard('a');
    expect(within(call).getByRole('alertdialog')).toBeTruthy();
    await user.click(within(call).getByRole('button', { name: 'Cancel' }));
    expect(within(call).queryByRole('alertdialog')).toBeNull();
    expect(answer).not.toHaveBeenCalled();
  });

  it('shows the machine’s refusal, and that nothing ran', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const refused: ApprovalOutcome = { status: 'refused', reason: 'rule-not-remote', machine: 'lena-air', person: 'Lena', remoteRules: ['runs-later'], heldBy: ['git-internals'] };
    vi.spyOn(data, 'answerApproval').mockResolvedValue(refused);
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    await user.click(within(call).getByRole('button', { name: /Approve once/ }));
    await user.click(within(call).getByRole('button', { name: 'Yes, approve once' }));
    const alert = await within(call).findByRole('alert');
    expect(alert.textContent).toBe(
      'Approval not accepted by the machine. lena-air lets only runs-later be approved remotely, and this call was held by git-internals. It stays held for Lena. Nothing ran.',
    );
  });

  it('never the person’s own call', async () => {
    const data = sample({ relay: true });
    const page = await data.approvals();
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: page.waiting.map((a) => ({ ...a, own: true })) });
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    expect(within(call).getByText(/Nobody approves their own call from the console or Slack\. At your own terminal, or in your own Telegram chat, you can, for your own machine\./)).toBeTruthy();
    expect(within(call).queryByRole('button', { name: /Approve once/ })).toBeNull();
  });

  it('an expired request cannot be answered from a stale page', async () => {
    const data = sample({ relay: true });
    const page = await data.approvals();
    const held = page.waiting.find((a) => a.machine === 'lena-air');
    if (!held) throw new Error('the sample has held calls');
    const answer = vi.spyOn(data, 'answerApproval');
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: [{ ...held, expiresAt: data.now() - 1000 }] });
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    const approve = within(call).getByRole('button', { name: /Approve once/ });
    expect(approve.getAttribute('aria-disabled')).toBe('true');
    await userEvent.setup().click(approve);
    expect(within(call).queryByRole('alertdialog')).toBeNull();
    expect(answer).not.toHaveBeenCalled();
  });

  it('the local console never answers, whatever the host passes', async () => {
    renderConsole({ route: '/approvals', mode: 'local', data: sample({ scenario: 'personal', relay: true }), capabilities: RELAY });
    expect(await screen.findByText('Answer on the machine:')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Approve once/ })).toBeNull();
    expect(screen.getByText('read-only: never answers')).toBeTruthy();
  });

  it('under metadata only, the call says it is not shown', async () => {
    const data = sample();
    const page = await data.approvals();
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: page.waiting.map((a) => ({ ...a, text: null, reason: null })) });
    renderConsole({ route: '/approvals', data });
    expect(await screen.findByText(/sends metadata only, so the call itself is not shown here/)).toBeTruthy();
  });
});
