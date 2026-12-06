// Three parts drawn as the Final boards draw them, with @openmoat/ui's and the console's
// real style sheets loaded, so the cascade is the one a browser applies:
// - a page head's title and its line 2px apart (F-6-22, F-8-*) wherever it sits in the
//   console's 8px rows and columns, and the other parts' own gaps kept too;
// - ConnectedPanel as F-4-15: no steps of its own unless asked, a 28/36 600 title after a
//   24px tick, the first decisions in a six-column table;
// - PlannedTag (`.tb`) as the boards' dashed tag: 20px, 11px 500, the quiet ink.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { render, screen, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PageHeader, PlannedButton, PlannedTag } from '../src';
import type { Decision } from '../src';
import { ConnectedPanel } from '../src/screens';
import { renderConsole, sample } from './helpers';

const require = createRequire(import.meta.url);
const SHEETS = [require.resolve('@openmoat/ui/tokens.css'), require.resolve('@openmoat/ui/components.css'), require.resolve('../src/console.css')];

let style: HTMLStyleElement;
beforeAll(() => {
  // the documented order: tokens, components, then the console's own sheet
  style = document.createElement('style');
  style.textContent = SHEETS.map((path) => readFileSync(path, 'utf8')).join('\n');
  document.head.append(style);
});
afterAll(() => style.remove());

const css = (el: Element, prop: string): string => getComputedStyle(el).getPropertyValue(prop);
const one = (root: ParentNode, selector: string): Element => {
  const el = root.querySelector(selector);
  if (el === null) throw new Error(`no ${selector}`);
  return el;
};

async function firstDecisions(n = 4): Promise<readonly Decision[]> {
  return (await sample().decisions({ filter: {}, cursor: null, limit: n })).items;
}

describe('a page head inside the console’s rows and columns', () => {
  it('keeps its title and line 2px apart, directly in a page and nested in a .col', () => {
    const { container } = render(
      <MemoryRouter>
        <main className="main">
          <div className="page">
            <PageHeader title="Organisation" sub="Name, data, and what happens if you leave" />
          </div>
          <div className="col" data-testid="layout">
            <PageHeader title="Profile" sub="Your name and photo" />
          </div>
        </main>
      </MemoryRouter>,
    );
    const heads = container.querySelectorAll('.page-top > .col');
    expect(heads).toHaveLength(2);
    for (const head of heads) expect(css(head, 'gap')).toBe('2px');
    // the column it sits in keeps the console's 8px
    expect(css(screen.getByTestId('layout'), 'gap')).toBe('8px');
  });

  it('on every console page that has one', async () => {
    for (const route of ['/', '/findings', '/machines', '/policies', '/activity']) {
      const { container, unmount } = renderConsole({ route });
      await screen.findByRole('heading', { level: 1 });
      expect(css(one(container, '.page-top > .col'), 'gap')).toBe('2px');
      unmount();
    }
  });

  it('leaves the 8px default and the spacing classes as they were, and lets a part’s own gap apply', () => {
    const { container } = render(
      <main className="main">
        <div className="row" data-k="row" />
        <div className="col" data-k="col" />
        <div className="col g4" data-k="g4" />
        <div className="row g16" data-k="g16" />
        <div className="row held-line" data-k="held" />
        <ul>
          <li className="row list-line" data-k="list" />
        </ul>
      </main>,
    );
    const gap = (k: string) => css(one(container, `[data-k="${k}"]`), 'gap');
    expect(gap('row')).toBe('8px');
    expect(gap('col')).toBe('8px');
    expect(gap('g4')).toBe('4px');
    expect(gap('g16')).toBe('16px');
    // F-5-1's held-call line and F-5-8's list line: 12px and 10px on the boards
    expect(gap('held')).toBe('12px');
    expect(gap('list')).toBe('10px');
  });

  it('the default is one class heavy, so a part’s own two-class rule wins', () => {
    const own = readFileSync(require.resolve('../src/console.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    expect(own).toMatch(/\.main :where\(\.row, \.col\) \{\s*gap: 8px;\s*\}/);
    expect(own).not.toMatch(/\.main \.row,\s*\.main \.col/);
  });
});

describe('ConnectedPanel (F-4-15)', () => {
  it('draws no steps of its own by default: the host’s setup header shows them', async () => {
    render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Claude Code', 'Codex', 'Cursor']} first={await firstDecisions()} home="/acme-labs" />
      </MemoryRouter>,
    );
    expect(screen.queryByRole('list', { name: 'Setup progress' })).toBeNull();
    expect(document.querySelector('.connect-card')).toBeNull();
    expect(document.querySelector('.connect-done')).toBeNull();
  });

  it('draws the three steps, all done but the last, when `steps` is on', async () => {
    render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Codex']} first={await firstDecisions()} home="/" steps />
      </MemoryRouter>,
    );
    const steps = screen.getByRole('list', { name: 'Setup progress' });
    const items = within(steps).getAllByRole('listitem');
    expect(items.map((li) => li.textContent)).toEqual(['✓Sign up', '✓Connect a machine', '3Done']);
    expect(items[2]?.getAttribute('aria-current')).toBe('step');
  });

  it('a 24px tick, then the title at 28/36 600, and the 15/24 agents line', async () => {
    const { container } = render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Claude Code', 'Codex', 'Cursor']} first={await firstDecisions()} home="/acme-labs" />
      </MemoryRouter>,
    );
    const title = screen.getByRole('heading', { level: 1, name: 'maya-mbp is connected' });
    expect(title.className).toBe('h1 connected-title');
    expect(css(title, 'font-size')).toBe('28px');
    expect(css(title, 'line-height')).toBe('36px');
    expect(css(title, 'font-weight')).toBe('600');
    const tick = one(container, '.connected-head > .connected-tick svg');
    expect(tick.getAttribute('width')).toBe('24');
    expect(tick.getAttribute('aria-hidden')).toBe('true');
    expect(css(one(container, '.connected-head'), 'gap')).toBe('12px');
    expect(css(one(container, '.connected-head'), 'margin-bottom')).toBe('6px');
    const sub = screen.getByText('Claude Code, Codex and Cursor · metadata only · each call decided on the machine');
    expect(sub.className).toBe('sub connected-sub');
    expect(css(sub, 'font-size')).toBe('15px');
    expect(css(sub, 'line-height')).toBe('24px');
    expect(css(sub, 'margin-bottom')).toBe('28px');
  });

  it('the first decisions in a six-column table: keyed hashes, “path not sent” for file tools', async () => {
    const first = await firstDecisions(6);
    render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Codex']} first={first} home="/acme-labs" />
      </MemoryRouter>,
    );
    const card = screen.getByRole('region', { name: 'First decisions, live' });
    expect(card.className).toBe('card flush');
    expect(within(card).getByRole('heading', { level: 2, name: 'First decisions, live' })).toBeTruthy();
    expect(within(card).getByText('streaming')).toBeTruthy();
    const table = within(card).getByRole('table', { name: 'First decisions' });
    expect(table.className).toBe('tbl');
    expect(within(table).getAllByRole('columnheader').map((th) => th.textContent)).toEqual(['Time', 'Verdict', 'Agent', 'Tool', 'Call', 'Rule']);
    const rows = within(table).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(first.length);
    rows.forEach((row, i) => {
      const d = first[i];
      if (!d) throw new Error('a row per decision');
      const cells = within(row).getAllByRole('cell');
      expect(cells).toHaveLength(6);
      expect(cells[1]?.textContent).toBe(d.verdict);
      expect(cells[2]?.textContent).toBe(d.agent);
      const call = cells[4]?.firstElementChild;
      if (d.call.shown === 'text' || !['fs.read', 'fs.write'].includes(d.toolKind)) {
        expect(call?.className).toBe('mono small');
      } else {
        expect(call?.className).toBe('meta');
        expect(call?.textContent).toBe('path not sent');
      }
    });
    expect(rows[0]?.className).toBe('row-fresh');
  });

  it('“Go to the console ›” is the 44px primary button, with the invite hint 16px after it', async () => {
    const { container } = render(
      <MemoryRouter>
        <ConnectedPanel machine="maya-mbp" agents={['Codex']} first={await firstDecisions()} home="/acme-labs" />
      </MemoryRouter>,
    );
    const go = screen.getByRole('link', { name: 'Go to the console ›' });
    expect(go.getAttribute('href')).toBe('/acme-labs');
    expect(go.className).toBe('btn lg');
    expect(css(go, 'min-height')).toBe('44px');
    expect(css(go, 'font-size')).toBe('15px');
    const next = one(container, '.connected-next');
    expect(css(next, 'gap')).toBe('16px');
    expect(css(next, 'margin-top')).toBe('28px');
    expect(screen.getByText('Invite teammates from the “Get set up” card on the Inbox, when you want.').className).toBe('meta connected-hint');
  });

  it('the console’s own /connect draws the steps over the same panel once connected', async () => {
    renderConsole({ route: '/connect', data: sample({ scenario: 'empty', connectAfter: 0 }) });
    expect(await screen.findByRole('heading', { level: 1, name: 'maya-mbp is connected' })).toBeTruthy();
    expect(screen.getByRole('list', { name: 'Setup progress' })).toBeTruthy();
    expect(screen.getByRole('table', { name: 'First decisions' })).toBeTruthy();
  });
});

describe('PlannedTag (.tb)', () => {
  it('is the boards’ dashed tag: a 20px pill, 11px 500, the quiet ink on --bg-2', () => {
    render(<PlannedTag />);
    const tag = screen.getByText('Planned');
    expect(tag.tagName).toBe('SPAN');
    expect(tag.className).toBe('tb');
    expect(css(tag, 'display')).toBe('inline-flex');
    expect(css(tag, 'height')).toBe('20px');
    expect(css(tag, 'padding-left')).toBe('7px');
    expect(css(tag, 'font-size')).toBe('11px');
    expect(css(tag, 'font-weight')).toBe('500');
    expect(css(tag, 'border-top-style')).toBe('dashed');
    // #d1d5db, #4b5563 and #f7f8fa: the boards' dashed line, quiet ink and grey
    expect(css(tag, 'border-top-color')).toBe('rgb(209, 213, 219)');
    expect(css(tag, 'color')).toBe('rgb(75, 85, 99)');
    expect(css(tag, 'background-color')).toBe('rgb(247, 248, 250)');
  });

  it('the sizes it uses are the boards’', () => {
    const tokens = readFileSync(require.resolve('@openmoat/ui/tokens.css'), 'utf8');
    expect(tokens).toMatch(/--tag-h: 20px;/);
    expect(tokens).toMatch(/--text-xs: 11px;/);
    expect(tokens).toMatch(/--quiet: #4b5563;/);
    expect(tokens).toMatch(/--line-2: #d1d5db;/);
    expect(tokens).toMatch(/--bg-2: #f7f8fa;/);
  });

  it('takes its own words, and stays beside a planned button', () => {
    render(
      <>
        <PlannedTag>Planned (ADR-153)</PlannedTag>
        <PlannedButton label="Export CSV" />
      </>,
    );
    expect(screen.getByText('Planned (ADR-153)').className).toBe('tb');
    const button = screen.getByRole('button', { name: 'Export CSV' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    expect(button.closest('[data-planned="true"]')?.querySelector('.tb')?.textContent).toBe('Planned');
  });
});
