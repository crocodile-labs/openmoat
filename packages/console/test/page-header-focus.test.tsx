// The page title takes focus when a navigation brings a screen in, and never pulls focus
// out of an open dialog: a page that finishes loading after a dialog opened leaves the
// focus where the person is.
import { act, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { MemoryRouter } from 'react-router';
import { describe, expect, it } from 'vitest';
import { Dialog } from '../src/components/Parts';
import { PageHeader } from '../src/components/PageHeader';

/** A page whose title shows once its data "loads", with a dialog the person may open first. */
function LoadingPage({ dialog }: { readonly dialog: boolean }) {
  const [loaded, setLoaded] = useState(false);
  const [open, setOpen] = useState(dialog);
  return (
    <main>
      <button type="button" onClick={() => setLoaded(true)}>
        finish loading
      </button>
      {loaded && <PageHeader title="Machines" />}
      {open && (
        <Dialog title="Revoke maya-mbp’s token?" onClose={() => setOpen(false)} actions={<button type="button">Revoke token</button>}>
          <p>maya-mbp stops sending.</p>
        </Dialog>
      )}
    </main>
  );
}

function finishLoading(): void {
  // Loading finishes on its own, not by the person: no focus moves with it.
  act(() => {
    (screen.getByRole('button', { name: 'finish loading', hidden: true }) as HTMLButtonElement).click();
  });
}

describe('the page title and focus', () => {
  it('takes focus when the screen arrives', () => {
    render(
      <MemoryRouter initialEntries={['/machines']}>
        <LoadingPage dialog={false} />
      </MemoryRouter>,
    );
    (document.activeElement as HTMLElement | null)?.blur();
    finishLoading();
    expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1, name: 'Machines' }));
  });

  it('stays in an open dialog while the page finishes loading behind it', () => {
    render(
      <MemoryRouter initialEntries={['/machines']}>
        <LoadingPage dialog />
      </MemoryRouter>,
    );
    const dialog = screen.getByRole('dialog', { name: 'Revoke maya-mbp’s token?' });
    expect(dialog.contains(document.activeElement)).toBe(true);
    finishLoading();
    expect(screen.getByRole('heading', { level: 1, name: 'Machines', hidden: true })).toBeTruthy();
    expect(dialog.contains(document.activeElement)).toBe(true);
  });
});
