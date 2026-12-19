// The shared parts every page uses, one of each: the select list that flips up near the
// window's bottom, a menu with separators and a sub-menu, the dialog's keyboard and its
// Cancel-then-confirm footer, read-only rows that say "Not set", the toast, the filter
// chip, and a closing menu kept on the page for its fade.
import { act, render, renderHook, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Button, DetailRows, Dialog, DialogActions, FilterChip, Menu, Picker, StatusDot, Toast, ToastStack, placeList, usePresence } from '../src';

const rect = (top: number, left: number, width: number, height: number): DOMRect => ({ top, left, width, height, bottom: top + height, right: left + width, x: left, y: top, toJSON: () => ({}) }) as DOMRect;

describe('placeList', () => {
  const view = { width: 1280, height: 800 };
  it('opens below its button, 4px under it, when the list fits', () => {
    expect(placeList(rect(100, 40, 160, 32), { width: 240, height: 200 }, view)).toEqual({ top: 136, left: 40, maxHeight: 200, side: 'bottom' });
  });
  it('flips up near the window’s bottom: its foot 4px above the button', () => {
    const at = placeList(rect(700, 40, 160, 32), { width: 240, height: 200 }, view);
    expect(at.side).toBe('top');
    expect(at.top + at.maxHeight).toBe(696);
    expect(at.maxHeight).toBe(200);
  });
  it('stays inside the window at the right edge, and shrinks to the side with more room', () => {
    expect(placeList(rect(100, 1200, 60, 32), { width: 240, height: 100 }, view).left).toBe(1280 - 240 - 8);
    const tall = placeList(rect(300, 40, 160, 32), { width: 240, height: 900 }, view);
    expect(tall.side).toBe('bottom');
    expect(tall.maxHeight).toBe(800 - 332 - 4 - 8);
  });
  it('a row’s menu (`end`) lines its right edge up with the button’s, inside the window', () => {
    // A 32px button at the table's right: the list's right edge on the button's.
    expect(placeList(rect(400, 1200, 32, 32), { width: 170, height: 150 }, view, 'end').left).toBe(1232 - 170);
    // Near the left edge it is kept 8px inside the window.
    expect(placeList(rect(400, 20, 32, 32), { width: 170, height: 150 }, view, 'end').left).toBe(8);
  });
  it('takes a page’s own gap between the button and the list', () => {
    expect(placeList(rect(100, 40, 160, 32), { width: 240, height: 200 }, view, 'start', 6).top).toBe(138);
  });
});

describe('Menu in a table that clips', () => {
  const rows = [
    { key: 'open', label: 'Open', onSelect: () => undefined },
    { key: 'protection', label: 'Protection', onSelect: () => undefined },
    { key: 'sessions', label: 'Sessions', onSelect: () => undefined },
    { key: 'revoke', label: 'Revoke token', onSelect: () => undefined },
  ];
  it('floats over the page from its button, every item shown, and closes on a scroll outside it', async () => {
    const user = userEvent.setup();
    render(
      <div className="tbl-frame">
        <Menu label="Actions for laptop" align="end" button={<span aria-label="Actions for laptop">⋯</span>} items={rows} />
      </div>,
    );
    const button = screen.getByRole('button', { name: 'Actions for laptop' });
    vi.spyOn(button, 'getBoundingClientRect').mockReturnValue(rect(300, 900, 32, 32));
    await user.click(button);
    const menu = screen.getByRole('menu', { name: 'Actions for laptop' });
    expect(within(menu).getAllByRole('menuitem').map((i) => i.textContent)).toEqual(['Open', 'Protection', 'Sessions', 'Revoke token']);
    // Placed from the button (fixed in the page), not inside the clipping frame.
    expect(menu.style.top).toBe('336px');
    expect(menu.dataset['side']).toBe('bottom');
    act(() => {
      window.dispatchEvent(new Event('scroll'));
    });
    expect(button.getAttribute('aria-expanded')).toBe('false');
  });
});

describe('Picker', () => {
  function Role() {
    const [role, setRole] = useState<'member' | 'admin'>('member');
    return (
      <Picker
        label="Role for Ravi Shah"
        heading="Role"
        value={role}
        onChange={setRole}
        options={[
          { value: 'member', label: 'Member', description: 'Sees every page' },
          { value: 'admin', label: 'Admin', description: 'Changes settings' },
        ]}
      />
    );
  }
  it('opens a list with the chosen option ticked; the arrows and Enter choose; focus goes back', async () => {
    const user = userEvent.setup();
    render(<Role />);
    const button = screen.getByRole('button', { name: 'Role for Ravi Shah' });
    expect(button.className).toBe('select');
    expect(button.textContent).toBe('Member');
    await user.click(button);
    const list = screen.getByRole('listbox', { name: 'Role' });
    expect(list.className).toBe('picker-list');
    expect(list.dataset['side']).toBe('bottom');
    expect(within(list).getAllByRole('option').map((o) => o.getAttribute('aria-selected'))).toEqual(['true', 'false']);
    await user.keyboard('{ArrowDown}{Enter}');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(button.textContent).toBe('Admin');
    expect(document.activeElement).toBe(button);
  });
  it('Escape closes the list only', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(
      <Dialog title="Invite" onClose={onClose}>
        <Role />
      </Dialog>,
    );
    await user.click(screen.getByRole('button', { name: 'Role for Ravi Shah' }));
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole('dialog', { name: 'Invite' })).toBeTruthy();
  });
});

describe('Menu', () => {
  it('draws separators, skips them with the arrows, and opens a sub-menu from its row', async () => {
    const user = userEvent.setup();
    const onExport = vi.fn();
    const onDensity = vi.fn();
    render(
      <Menu
        button="Actions"
        label="Actions"
        items={[
          { key: 'export', label: 'Export', onSelect: onExport },
          { key: 'sep', separator: true },
          {
            key: 'density',
            label: 'Density',
            value: 'Normal',
            items: [
              { key: 'normal', label: 'Normal', checked: true, onSelect: () => onDensity('normal') },
              { key: 'compact', label: 'Compact', checked: false, onSelect: () => onDensity('compact') },
            ],
          },
        ]}
      />,
    );
    await user.click(screen.getByRole('button', { name: 'Actions' }));
    const menu = screen.getByRole('menu', { name: 'Actions' });
    expect(within(menu).getByRole('separator').className).toBe('menu-sep');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Export' }));
    await user.keyboard('{ArrowDown}');
    const row = within(menu).getByRole('menuitem', { name: /^Density/ });
    expect(document.activeElement).toBe(row);
    expect(row.querySelector('.menu-value')?.textContent).toBe('Normal');
    await user.keyboard('{ArrowRight}');
    const sub = screen.getByRole('menu', { name: 'Density' });
    expect(document.activeElement).toBe(within(sub).getByRole('menuitemradio', { name: 'Normal' }));
    await user.keyboard('{ArrowLeft}');
    expect(screen.queryByRole('menu', { name: 'Density' })).toBeNull();
    expect(document.activeElement).toBe(row);
    await user.keyboard('{Enter}{ArrowDown}{Enter}');
    expect(onDensity).toHaveBeenCalledWith('compact');
    // choosing in a sub-menu closes the whole menu
    expect(screen.queryByRole('menu')).toBeNull();
    expect(onExport).not.toHaveBeenCalled();
  });
});

describe('Dialog', () => {
  it('is 540px by default, 440px narrow (a short confirm), 600px roomy (a list of choices), 720px wide', () => {
    const widths = (['narrow', 'roomy', 'wide'] as const).map((size) => {
      const { getByRole, unmount } = render(<Dialog title={size} size={size} onClose={() => undefined} />);
      const name = getByRole('dialog').className;
      unmount();
      return name;
    });
    expect(widths).toEqual(['dialog narrow', 'dialog roomy', 'dialog wide']);
    const { getByRole } = render(<Dialog title="Older spelling" wide onClose={() => undefined} />);
    expect(getByRole('dialog').className).toBe('dialog wide');
  });

  it('a title, a sub line, Cancel then the one danger button; Tab stays inside; Escape closes and focus goes back', async () => {
    const user = userEvent.setup();
    function Host() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" onClick={() => setOpen(true)}>
            Revoke
          </button>
          {open && (
            <Dialog title="Revoke token" sub="The machine stops sending to Acme Labs." onClose={() => setOpen(false)} actions={<DialogActions onCancel={() => setOpen(false)} confirm="Revoke token" onConfirm={() => setOpen(false)} danger />} />
          )}
        </>
      );
    }
    render(<Host />);
    const opener = screen.getByRole('button', { name: 'Revoke' });
    await user.click(opener);
    const dialog = screen.getByRole('dialog', { name: 'Revoke token' });
    expect(dialog.getAttribute('aria-describedby')).toBe(within(dialog).getByText('The machine stops sending to Acme Labs.').id);
    expect(dialog.querySelector('.dialog-title')?.tagName).toBe('H2');
    const buttons = within(dialog).getAllByRole('button');
    expect(buttons.map((b) => [b.textContent, b.className])).toEqual([
      ['Cancel', 'btn2'],
      ['Revoke token', 'btnd'],
    ]);
    expect(document.activeElement).toBe(buttons[0]);
    await user.tab();
    expect(document.activeElement).toBe(buttons[1]);
    await user.tab();
    expect(document.activeElement).toBe(buttons[0]);
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(buttons[1]);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(opener);
  });
  it('is 540px, or 720px when wide', () => {
    const { rerender } = render(<Dialog title="A" onClose={() => undefined} />);
    expect(screen.getByRole('dialog').className).toBe('dialog');
    rerender(<Dialog title="A" onClose={() => undefined} wide />);
    expect(screen.getByRole('dialog').className).toBe('dialog wide');
  });
});

describe('DetailRows', () => {
  it('a 200px label column by default; an empty value reads "Not set"', () => {
    const { container } = render(
      <DetailRows
        rows={[
          { label: 'Name', value: 'maya-mbp' },
          { label: 'Owner', value: undefined },
          { label: 'Notes', value: '' },
          { label: 'Token', value: 'om_mach_…3f1', mono: true },
        ]}
      />,
    );
    const dl = container.querySelector('dl');
    expect(dl?.className).toBe('kv');
    expect([...(dl?.querySelectorAll('dd') ?? [])].map((dd) => [dd.textContent, dd.className])).toEqual([
      ['maya-mbp', ''],
      ['Not set', 'kv-unset'],
      ['Not set', 'kv-unset'],
      ['om_mach_…3f1', 'mono'],
    ]);
  });
  it('a narrower column takes its class', () => {
    const { container } = render(<DetailRows labelWidth={120} rows={[{ label: 'A', value: 'b' }]} />);
    expect(container.querySelector('dl')?.className).toBe('kv k120');
  });
});

describe('Toast, StatusDot and FilterChip', () => {
  it('a toast is a status, an error toast an alert', () => {
    render(
      <ToastStack>
        <Toast title="Changes saved" sub="Machines pick it up within a minute." />
        <Toast title="Could not save" tone="bad" />
      </ToastStack>,
    );
    expect(screen.getByRole('status').textContent).toContain('Changes saved');
    expect(screen.getByRole('alert').className).toBe('toast bad');
  });
  it('a status dot is plain text after a dot in its tone', () => {
    render(<StatusDot tone="ok">Reporting</StatusDot>);
    expect(screen.getByText('Reporting').className).toBe('status-dot ok');
  });
  it('"+ Status" while unset; "Status: Failed" with a clear button once set', async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    const onClear = vi.fn();
    const { rerender } = render(<FilterChip name="Status" onOpen={onOpen} onClear={onClear} />);
    const add = screen.getByRole('button', { name: '+ Status' });
    expect(add.className).toBe('filter-chip');
    await user.click(add);
    expect(onOpen).toHaveBeenCalledTimes(1);
    rerender(<FilterChip name="Status" value="Failed" onOpen={onOpen} onClear={onClear} />);
    expect(screen.getByRole('button', { name: 'Status: Failed' }).parentElement?.className).toBe('filter-chip set');
    await user.click(screen.getByRole('button', { name: 'Clear Status' }));
    expect(onClear).toHaveBeenCalledTimes(1);
  });
});

describe('usePresence', () => {
  const original = Element.prototype.getAnimations;
  afterEach(() => {
    Element.prototype.getAnimations = original;
    vi.useRealTimers();
  });
  it('unmounts at once where nothing animates (jsdom, reduced motion)', () => {
    const { result, rerender } = renderHook(({ open }) => usePresence(open), { initialProps: { open: true } });
    expect(result.current.mounted).toBe(true);
    expect(result.current.props['data-state']).toBe('open');
    rerender({ open: false });
    expect(result.current.mounted).toBe(false);
  });
  it('keeps a closing part for its fade, marked closed, then removes it (at the latest after 250ms)', () => {
    vi.useFakeTimers();
    Element.prototype.getAnimations = () => [];
    const { result, rerender } = renderHook(({ open }) => usePresence(open), { initialProps: { open: true } });
    rerender({ open: false });
    expect(result.current.mounted).toBe(true);
    expect(result.current.props['data-state']).toBe('closed');
    act(() => {
      vi.advanceTimersByTime(260);
    });
    expect(result.current.mounted).toBe(false);
  });
});

describe('Button', () => {
  it('is 32px; `action` is the 36px one of a page’s main action, `lg` the 44px green one of sign-in', () => {
    render(
      <>
        <Button>Save</Button>
        <Button size="action">Invite team members</Button>
        <Button size="lg">Continue</Button>
      </>,
    );
    expect(screen.getByRole('button', { name: 'Save' }).className).toBe('btn');
    expect(screen.getByRole('button', { name: 'Invite team members' }).className).toBe('btn action');
    expect(screen.getByRole('button', { name: 'Continue' }).className).toBe('btn lg');
  });
});
