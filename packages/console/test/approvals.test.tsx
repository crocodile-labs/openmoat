// Answering a held call (ADR-152 §7). Until the relay exists, every call is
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
    renderConsole({ route: '/inbox', data });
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
    expect(confirm.textContent).toContain('Run this call once on lena-air?');
    const yes = within(confirm).getByRole('button', { name: 'Confirm approval' });
    expect(document.activeElement).toBe(yes);

    await user.click(yes);
    await waitFor(() => expect(answer).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith({ id: held.id, digest: held.digest, answer: 'approve' }, { idempotencyKey: expect.any(String) as string });
    expect(Object.keys(answer.mock.calls[0]?.[0] ?? {}).sort()).toEqual(['answer', 'digest', 'id']);
    expect(await within(call).findByText(/Approved once on lena-air\./)).toBeTruthy();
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
    await user.click(within(call).getByRole('button', { name: 'Confirm approval' }));
    const alert = await within(call).findByRole('alert');
    expect(alert.textContent).toBe(
      'The machine did not accept the approval. lena-air allows remote approval only for runs-later; git-internals held this call. Still held for Lena. Nothing ran.',
    );
  });

  it('declines and then opens the case, where the host opens cases', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const id = await heldId(data, 'lena-air');
    const answer = vi.spyOn(data, 'answerApproval');
    // The answered call leaves the page before the slower sidebar is read again.
    const shell = await data.shell();
    vi.spyOn(data, 'shell').mockImplementation(() => new Promise((done) => setTimeout(() => done(shell), 100)));
    const onAction = vi.fn();
    renderConsole({ route: '/approvals', data, capabilities: { ...RELAY, openCases: true }, onAction });
    const call = await openCall('lena-air');
    // Cancelled, then a plain decline would open none: the case goes with its own button.
    await user.click(within(call).getByRole('button', { name: 'Decline and open case' }));
    await user.click(within(call).getByRole('button', { name: 'Cancel' }));
    await user.click(within(call).getByRole('button', { name: 'Decline and open case' }));
    expect(onAction).not.toHaveBeenCalled();
    await user.click(within(call).getByRole('button', { name: 'Confirm decline' }));
    await waitFor(() => expect(onAction).toHaveBeenCalledTimes(1));
    expect(onAction).toHaveBeenCalledWith({ type: 'open-case', from: { approval: id } });
    expect(answer).toHaveBeenCalledTimes(1);
  });

  it('opens no case for a plain decline, or for a decline the machine did not take', async () => {
    const user = userEvent.setup();
    const data = sample({ relay: true });
    const refused: ApprovalOutcome = { status: 'refused', reason: 'expired', machine: 'lena-air', person: 'Lena' };
    const answer = vi.spyOn(data, 'answerApproval').mockResolvedValueOnce(refused);
    const onAction = vi.fn();
    const first = renderConsole({ route: '/approvals', data, capabilities: { ...RELAY, openCases: true }, onAction });
    let call = await openCall('lena-air');
    await user.click(within(call).getByRole('button', { name: 'Decline and open case' }));
    await user.click(within(call).getByRole('button', { name: 'Confirm decline' }));
    await within(call).findByRole('alert');
    first.unmount();
    renderConsole({ route: '/approvals', data, capabilities: { ...RELAY, openCases: true }, onAction });
    call = await openCall('lena-air');
    await user.click(within(call).getByRole('button', { name: 'Decline and open case' }));
    await user.click(within(call).getByRole('button', { name: 'Cancel' }));
    await user.click(within(call).getByRole('button', { name: /^Decline ?D?$/ }));
    await user.click(within(call).getByRole('button', { name: 'Confirm decline' }));
    await waitFor(() => expect(answer).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.queryByRole('region', { name: /on lena-air is waiting on this call/ })).toBeNull());
    expect(onAction).not.toHaveBeenCalled();
  });

  it('offers no case where the host opens none, though it has the Cases page', async () => {
    const data = sample({ relay: true });
    renderConsole({ route: '/approvals', data, capabilities: { ...RELAY, cases: true } });
    const call = await openCall('lena-air');
    expect(within(call).getByRole('button', { name: /^Decline/ })).toBeTruthy();
    expect(within(call).queryByRole('button', { name: /open case/i })).toBeNull();
  });

  it('never the person’s own call', async () => {
    const data = sample({ relay: true });
    const page = await data.approvals();
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: page.waiting.map((a) => ({ ...a, own: true })) });
    renderConsole({ route: '/approvals', data, capabilities: RELAY });
    const call = await openCall('lena-air');
    expect(within(call).getByText(/You can’t approve your own call here\. Another approver or admin answers it\./)).toBeTruthy();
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

  it('says how the same call was answered here, that it was not, or that it is not known', async () => {
    const data = sample();
    const page = await data.approvals();
    const [one] = page.waiting;
    if (!one?.context) throw new Error('the sample has held calls with their context');
    const context = one.context;
    const shown = vi.spyOn(data, 'approvals');
    for (const [history, text] of [
      [{ approved: 1, declined: 2 }, /1 approved.*2 declined/],
      [{ approved: 0, declined: 0 }, /Not answered here before\./],
      [null, /Not known whether it was answered before\./],
    ] as const) {
      shown.mockResolvedValue({ ...page, waiting: [{ ...one, context: { ...context, history } }] });
      const view = renderConsole({ route: '/approvals', data });
      const card = (await screen.findByText('Same call in this console, last 30 days')).parentElement;
      expect(card?.textContent).toMatch(text);
      expect(view.container.textContent).not.toMatch(/not seen before/i);
      view.unmount();
    }
  });

  it('counts every waiting call when the host lists only the first of them', async () => {
    const data = sample();
    const page = await data.approvals();
    const n = page.waiting.length;
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waitingTotal: 241 });
    const view = renderConsole({ route: '/approvals', data });
    expect(await screen.findByText(`Showing ${n} of 241, the soonest to expire first.`)).toBeTruthy();
    expect(screen.getByRole('button', { name: /^Waiting/ }).textContent).toContain('241');
    view.unmount();
    // Every one listed: the tab's count alone.
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waitingTotal: n });
    renderConsole({ route: '/approvals', data });
    await screen.findByRole('region', { name: 'Held calls' });
    expect(screen.queryByText(/^Showing /)).toBeNull();
  });

  it('under metadata only, the call says it is not shown', async () => {
    const data = sample();
    const page = await data.approvals();
    vi.spyOn(data, 'approvals').mockResolvedValue({ ...page, waiting: page.waiting.map((a) => ({ ...a, text: null, reason: null })) });
    renderConsole({ route: '/approvals', data });
    expect(await screen.findByText(/sends metadata only, so the call text is not shown/)).toBeTruthy();
  });
});
