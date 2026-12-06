// A machine's token is revoked with one call for exactly that machine, after a
// confirming dialog, and only in Cloud mode with `machines.manage` (F-5-10, F-5-11).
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
    await user.click(await screen.findByRole('button', { name: 'Revoke token…' }));
    expect(revoke).not.toHaveBeenCalled();
    const dialog = screen.getByRole('dialog', { name: 'Revoke ravi-mbp’s token?' });
    // F-11-5's words: the token is refused; the machine keeps enforcing; the way back.
    expect(dialog.textContent).toContain('Its events are refused from now on, until someone enrols it again.');
    expect(dialog.textContent).toContain('The machine keeps enforcing its own policy');
    expect(dialog.textContent).toContain('To bring it back, Ravi S. runs openmoat cloud leave, then openmoat cloud enrol acme-labs.');
    await user.click(within(dialog).getByRole('button', { name: 'Yes, revoke the token' }));
    await waitFor(() => expect(revoke).toHaveBeenCalledTimes(1));
    expect(revoke).toHaveBeenCalledWith('ravi-mbp');
    expect(await screen.findByText(/Revoked by You/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token…' })).toBeNull();
  });

  it('Cancel revokes nothing', async () => {
    const user = userEvent.setup();
    const data = sample();
    const revoke = vi.spyOn(data, 'revokeMachine');
    renderConsole({ route: '/machines/ravi-mbp', data });
    await user.click(await screen.findByRole('button', { name: 'Revoke token…' }));
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(revoke).not.toHaveBeenCalled();
  });

  it('the local console cannot revoke', async () => {
    renderConsole({ route: '/machines/maya-mbp', mode: 'local', data: sample({ scenario: 'personal' }) });
    expect(await screen.findByRole('heading', { level: 1, name: 'maya-mbp' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token…' })).toBeNull();
  });

  it('without the capability, Cloud shows Revoke disabled and tagged Planned, and it does nothing', async () => {
    const user = userEvent.setup();
    const data = sample();
    const revoke = vi.spyOn(data, 'revokeMachine');
    renderConsole({ route: '/machines/ravi-mbp', data, capabilities: { revokeMachines: false } });
    expect(await screen.findByRole('heading', { level: 1, name: 'ravi-mbp' })).toBeTruthy();
    const button = screen.getByRole('button', { name: 'Revoke token…' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    expect(button.closest('[data-planned]')?.textContent).toContain('Planned');
    await user.click(button);
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(revoke).not.toHaveBeenCalled();
  });

  it('without machines.manage, no revoke either', async () => {
    renderConsole({ route: '/machines/ravi-mbp', grants: ['policies.edit'] });
    expect(await screen.findByRole('heading', { level: 1, name: 'ravi-mbp' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Revoke token…' })).toBeNull();
  });

  it('a silent machine: what silent means and how to check delivery', async () => {
    renderConsole({ route: '/machines/dev-linux-04' });
    expect(await screen.findByText(/Silent does not mean unprotected/)).toBeTruthy();
    expect(screen.getByText('openmoat audit deliver status')).toBeTruthy();
  });
});
