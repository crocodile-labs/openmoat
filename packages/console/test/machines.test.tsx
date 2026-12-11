// A machine's token is revoked with one call for exactly that machine, after a
// confirming dialog, and only in Cloud mode with `machines.manage`.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { renderConsole, sample } from './helpers';

describe('one machine', () => {
  it('the header shows its status beside its line; revoking is the last card, saying what it does', async () => {
    renderConsole({ route: '/machines/ravi-mbp' });
    const button = await screen.findByRole('button', { name: 'Revoke token…' });
    const card = screen.getByRole('region', { name: 'Revoke this machine’s token' });
    expect(card.contains(button)).toBe(true);
    expect(card.textContent).toContain('keeps enforcing its own policy');
    const main = card.parentElement;
    expect(main?.lastElementChild).toBe(card);
    const head = document.querySelector('.machine-head');
    expect(head?.querySelector('.pill')).not.toBeNull();
    expect(head?.querySelector('h1')?.textContent).toBe('ravi-mbp');
    // Sessions is a tab under the header, not a second button in it.
    expect(head?.querySelector('a, button')).toBeNull();
    expect(within(screen.getByRole('navigation', { name: 'Sections' })).getByRole('link', { name: 'Sessions' })).toBeTruthy();
  });

  it('revokes exactly this machine’s token, after confirming', async () => {
    const user = userEvent.setup();
    const data = sample();
    const revoke = vi.spyOn(data, 'revokeMachine');
    renderConsole({ route: '/machines/ravi-mbp', data });
    await user.click(await screen.findByRole('button', { name: 'Revoke token…' }));
    expect(revoke).not.toHaveBeenCalled();
    const dialog = screen.getByRole('dialog', { name: 'Revoke ravi-mbp’s token?' });
    // The token is refused; the machine keeps enforcing; the way back.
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
