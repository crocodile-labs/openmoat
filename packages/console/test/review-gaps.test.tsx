// The design review's gaps (changelog 953): identifiers on one line, the Approvals list
// head, the Inbox week label, commands never split inside a word or a flag, controls that
// are off but stay focusable and say why, approvals v1 read-only until the relay,
// and the sample's sign-in methods.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Button } from '../src/components/Button';
import { Seg } from '../src/components/Parts';
import { Toggle } from '../src/components/Toggle';
import { renderConsole, sample } from './helpers';

type User = ReturnType<typeof userEvent.setup>;

/** The text an element's aria-describedby points at: what a screen reader reads after its name. */
function description(el: Element): string {
  return (el.getAttribute('aria-describedby') ?? '')
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? '')
    .join(' ');
}

/** Presses Tab until `el` has the focus (or gives up after `max` presses). */
async function tabTo(user: User, el: Element, max = 80): Promise<void> {
  for (let i = 0; i < max && document.activeElement !== el; i++) await user.tab();
  expect(document.activeElement).toBe(el);
}

const css = (path: string): string => readFileSync(join(__dirname, '..', path), 'utf8');
/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(source: string, selector: string): string {
  const start = source.indexOf(`\n${selector} {`);
  if (start < 0) throw new Error(`no rule ${selector}`);
  return source.slice(start, source.indexOf('}', start));
}

describe('identifiers stay on one line', () => {
  it('Machines: each name is one line with its whole value in its title and name; the OS and kind on one line under it', async () => {
    renderConsole({ route: '/machines' });
    const link = await screen.findByRole('link', { name: 'ci-runner-02' });
    expect(link.classList.contains('ident')).toBe(true);
    expect(link.getAttribute('title')).toBe('ci-runner-02');
    const row = link.closest('tr');
    if (!row) throw new Error('a row');
    const os = within(row).getByText('Ubuntu 24.04 · CI · ½ seat');
    expect(os.classList.contains('nowrap')).toBe(true);
    expect(os.previousElementSibling).toBe(link);
    expect(row.classList.contains('two')).toBe(true);
  });

  it('the .ident rule: no wrapping, an ellipsis, a bounded width', () => {
    const r = rule(css('src/console.css'), '.ident');
    expect(r).toContain('white-space: nowrap');
    expect(r).toContain('text-overflow: ellipsis');
    expect(r).toContain('overflow: hidden');
    expect(r).toMatch(/max-width: \d+px/);
  });

  it('Sessions, Agents and Machine approvals use it for machine names', async () => {
    const { unmount } = renderConsole({ route: '/sessions' });
    await screen.findByRole('table');
    expect(screen.getAllByTitle('sam-thinkpad')[0]?.classList.contains('ident')).toBe(true);
    unmount();
    const agents = renderConsole({ route: '/agents' });
    expect((await screen.findAllByRole('link', { name: 'maya-mbp' }))[0]?.getAttribute('title')).toBe('maya-mbp');
    agents.unmount();
    renderConsole({ route: '/machine-approvals' });
    expect((await screen.findByTitle('lena-mini')).classList.contains('ident')).toBe(true);
  });
});

describe('the Approvals list head', () => {
  it('has no "Waiting · 3" heading; the Waiting tab carries the count, as the Inbox’s tabs do', async () => {
    renderConsole({ route: '/approvals' });
    const list = await screen.findByRole('region', { name: 'Held calls' });
    expect(within(list).queryByRole('heading')).toBeNull();
    expect(list.textContent).not.toContain('Waiting ·');
    const tab = within(list).getByRole('button', { name: 'Waiting 3' });
    expect(tab.getAttribute('aria-pressed')).toBe('true');
  });
});

describe('the Inbox week strip', () => {
  it('shows a whole label on one line, the dates beside it on one line', async () => {
    renderConsole({ route: '/' });
    // Complete words, no trailing ellipsis that reads as cut off; the numbers say the rest.
    const label = await screen.findByRole('heading', { name: 'This week' });
    expect(label.textContent).not.toContain('…');
    expect(label.classList.contains('nowrap')).toBe(true);
    expect(label.nextElementSibling?.classList.contains('nowrap')).toBe(true);
  });
});

describe('the sidebar’s plan tags (248px)', () => {
  it('beside a tag the label keeps its width and the tag gives way, cut with an ellipsis', () => {
    const ui = css('../ui/src/components.css');
    const label = rule(ui, '.nav-label:has(+ .nav-tag)');
    expect(label).toContain('flex-shrink: 0');
    expect(label).toContain('max-width: 75%');
    const tag = rule(ui, '.nav-tag');
    expect(tag).toContain('min-width: 0');
    expect(tag).toContain('text-overflow: ellipsis');
  });
});

describe('commands are never split inside a word or a flag', () => {
  it('command boxes keep each line whole and scroll sideways', () => {
    const consoleCss = css('src/console.css');
    const ui = css('../ui/src/components.css');
    for (const r of [rule(consoleCss, '.cmd-box pre'), rule(ui, '.code-text'), rule(ui, '.cmd')]) {
      expect(r).toContain('white-space: pre;');
      expect(r).toContain('overflow-x: auto');
      expect(r).not.toContain('overflow-wrap: anywhere');
    }
    expect(rule(ui, 'pre.code-text')).toContain('white-space: pre;');
  });

  it('a command named in a sentence is one unbreakable piece, copied as written', async () => {
    renderConsole({ route: '/machines', data: sample({ scenario: 'enrolled' }) });
    const cmd = (await screen.findAllByText('openmoat doctor --accept'))[0];
    expect(cmd?.tagName).toBe('CODE');
    expect(cmd?.classList.contains('cmd-text')).toBe(true);
    expect(rule(css('src/console.css'), 'code.cmd-text,\n.tbl code.cmd-text')).toContain('white-space: nowrap');
    expect(css('../ui/src/base.css')).toMatch(/:not\(pre\) > code,\s*kbd \{\s*white-space: nowrap;/);
  });

  it('the set-up card keeps "doctor --accept" whole', async () => {
    renderConsole({ route: '/', data: sample({ scenario: 'empty' }) });
    const step = await screen.findByText('doctor --accept');
    expect(step.classList.contains('nowrap')).toBe(true);
    expect(step.parentElement?.textContent).toBe('openmoat cloud enrol, then doctor --accept');
  });
});

describe('a control that is off stays focusable and says why', () => {
  it('Button: Tab reaches it, its reason describes it, and Enter, Space or a click do nothing', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    const onSubmit = vi.fn((e: { preventDefault(): void }) => e.preventDefault());
    render(
      <form onSubmit={onSubmit}>
        <button type="button">Before</button>
        <Button type="submit" disabled reason="This workspace is read-only: billing is paused." onClick={onClick}>
          Save
        </Button>
      </form>,
    );
    const save = screen.getByRole('button', { name: 'Save' });
    await tabTo(user, save);
    expect(save.getAttribute('aria-disabled')).toBe('true');
    expect(save.hasAttribute('disabled')).toBe(false);
    expect(description(save)).toBe('This workspace is read-only: billing is paused.');
    // The reason is drawn beside the button (not inside its dimmed box) and shown on focus.
    expect(save.parentElement?.classList.contains('off-wrap')).toBe(true);
    await user.keyboard('{Enter}');
    await user.keyboard(' ');
    await user.click(save);
    expect(onClick).not.toHaveBeenCalled();
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it('Toggle: focusable, described, and Space changes nothing', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Toggle label="Share usage" checked={false} onChange={onChange} disabled reason="Only an Admin can change this." />);
    const sw = screen.getByRole('switch', { name: 'Share usage' });
    await tabTo(user, sw);
    expect(sw.getAttribute('aria-disabled')).toBe('true');
    expect(description(sw)).toBe('Only an Admin can change this.');
    await user.keyboard(' ');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('Seg: an off choice is focusable, shows its reason while focused, and is never chosen', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Seg label="Approvers" value="1" onChange={onChange} choices={[{ value: '1', label: '1 approver' }, { value: '2', label: '2 approvers', off: 'Planned.' }]} />);
    const two = screen.getByRole('button', { name: '2 approvers' });
    await tabTo(user, two);
    expect(two.getAttribute('aria-disabled')).toBe('true');
    expect(description(two)).toBe('Planned.');
    const why = document.getElementById(two.getAttribute('aria-describedby') ?? '');
    expect(why?.classList.contains('shown')).toBe(true);
    await user.keyboard('{Enter}');
    await user.click(two);
    expect(onChange).not.toHaveBeenCalled();
    await user.tab();
    expect(why?.classList.contains('shown')).toBe(false);
  });

  it('a Planned button in a page (Revoke) is reached by Tab and says why', async () => {
    const user = userEvent.setup();
    const data = sample();
    const revoke = vi.spyOn(data, 'revokeMachine');
    renderConsole({ route: '/machines/ravi-mbp', data, capabilities: { revokeMachines: false } });
    await screen.findByRole('heading', { level: 1, name: 'ravi-mbp' });
    const button = screen.getByRole('button', { name: 'Revoke token…' });
    await tabTo(user, button);
    expect(description(button)).toMatch(/planned, not available in this workspace yet/);
    expect(button.hasAttribute('title')).toBe(false);
    await user.keyboard('{Enter}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(revoke).not.toHaveBeenCalled();
  });
});

describe('approvals v1: read-only until the relay', () => {
  it('approval settings: "2 approvers" is off with its reason and tagged Planned', async () => {
    renderConsole({ route: '/approvals/settings' });
    const two = await screen.findByRole('button', { name: '2 approvers' });
    expect(two.getAttribute('aria-disabled')).toBe('true');
    expect(description(two)).toMatch(/2 approvers: planned\./);
    const group = two.closest('.off-wrap')?.parentElement;
    expect(group?.textContent).toContain('Planned');
  });

  it('the own-call rule says where it holds', async () => {
    renderConsole({ route: '/approvals/settings' });
    expect(await screen.findByText('Nobody approves their own call from the console or Slack')).toBeTruthy();
    expect(screen.getByText('At your own terminal, or in your own Telegram chat, you can, for your own machine.')).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/On every plan|can’t be turned off/);
  });
});

describe('the sample’s sign-in methods', () => {
  it('no one signs in with a passkey: the log’s people use an authenticator', async () => {
    const data = sample();
    const entries = await Promise.all(['a-4812', 'a-4811', 'a-4805'].map((id) => data.activityEntry(id)));
    expect(entries.map((e) => e.signIn)).toEqual(['Authenticator', 'Authenticator', 'Authenticator']);
    renderConsole({ route: '/activity/a-4807', data });
    const entry = await screen.findByRole('dialog', { name: 'Entry' });
    expect(await within(entry).findByText(/^Authenticator · session/)).toBeTruthy();
    expect(entry.textContent).not.toMatch(/passkey/i);
  });
});
