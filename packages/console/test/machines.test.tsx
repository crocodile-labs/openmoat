// A machine's token is revoked with one call for exactly that machine, after a
// confirming click, and only in Cloud mode; e-mailing its person is the host's to do.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { renderConsole, sample } from './helpers';

describe('one machine', () => {
  it('revokes exactly this machine’s token, after confirming', async () => {
    const user = userEvent.setup();
    const data = sample();
    const revoke = vi.spyOn(data, 'revokeMachine');
    renderConsole({ route: '/machines/ravi-mbp', data });
    await user.click(await screen.findByRole('button', { name: 'Revoke token' }));
    expect(revoke).not.toHaveBeenCalled();
    const confirm = screen.getByRole('alertdialog', { name: 'Revoke token' });
    expect(confirm.textContent).toContain("Revoke ravi-mbp's token?");
    await user.click(within(confirm).getByRole('button', { name: 'Yes, revoke the token' }));
    await waitFor(() => expect(revoke).toHaveBeenCalledTimes(1));
    expect(revoke).toHaveBeenCalledWith('ravi-mbp');
    expect(await screen.findByText("ravi-mbp's token is revoked. Its events are refused from now on.")).toBeTruthy();
    expect(await screen.findByText(/· revoked$/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token' })).toBeNull();
  });

  it('hands e-mailing the person to the host', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    renderConsole({ route: '/machines/ravi-mbp', onAction });
    await user.click(await screen.findByRole('button', { name: 'E-mail Ravi' }));
    expect(onAction).toHaveBeenCalledWith({ type: 'email-person', machine: 'ravi-mbp', person: 'Ravi S.' });
  });

  it('the local console has neither', async () => {
    renderConsole({ route: '/machines/maya-mbp', mode: 'local', data: sample({ scenario: 'personal' }) });
    expect(await screen.findByRole('heading', { name: 'maya-mbp' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token' })).toBeNull();
    expect(screen.queryByRole('button', { name: /E-mail/ })).toBeNull();
  });

  it('without the capability, Cloud mode does not offer to revoke', async () => {
    renderConsole({ route: '/machines/ravi-mbp', capabilities: { revokeMachines: false } });
    expect(await screen.findByRole('button', { name: 'E-mail Ravi' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token' })).toBeNull();
  });
});
