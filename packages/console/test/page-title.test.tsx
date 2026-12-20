// The browser tab's title: one rule, set by the shell, for every console route in both modes.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { documentTitle, pageLabel, titleNames, titleProduct } from '../src';
import { trimSlashes } from '../src/shell/title';
import { renderConsole, sample } from './helpers';

const require = createRequire(import.meta.url);

/** Every `<Route path="…">` the console declares, with each `:param` filled in. */
function consoleRoutes(): string[] {
  const source = readFileSync(require.resolve('../src/ConsoleApp.tsx'), 'utf8');
  const paths = [...source.matchAll(/<Route path=(?:"([^"]+)"|\{INBOX_PATH\})/g)].map((m) => m[1] ?? 'inbox');
  return paths.filter((p) => p !== '*').map((p) => p.replace(/:[A-Za-z]+/g, 'x'));
}

describe('the tab title', () => {
  it('reads a path without its outer slashes, in linear time on a long run of them', () => {
    expect(trimSlashes('/machines/m-1/')).toBe('machines/m-1');
    expect(trimSlashes('//')).toBe('');
    expect(trimSlashes('')).toBe('');
    expect(trimSlashes('a//b')).toBe('a//b');
    const hostile = `${'/'.repeat(100_000)}x${'/'.repeat(100_000)}y`;
    const started = performance.now();
    expect(trimSlashes(hostile)).toBe(hostile.slice(100_000));
    expect(pageLabel(hostile)).toBeNull();
    expect(performance.now() - started).toBeLessThan(1_000);
  });

  it('joins the page, the workspace and the product', () => {
    expect(documentTitle({ names: ['Machines'], workspace: 'Acme Labs', product: titleProduct('cloud') })).toBe('Machines · Acme Labs · OpenMoat Cloud');
    expect(documentTitle({ names: ['maya-macbook', 'Machines'], workspace: 'Acme Labs', product: titleProduct('cloud') })).toBe('maya-macbook · Machines · Acme Labs · OpenMoat Cloud');
    expect(documentTitle({ names: ['Machines'], workspace: null, product: titleProduct('local') })).toBe('Machines · OpenMoat');
    expect(documentTitle({ names: [], workspace: 'Acme Labs', product: 'OpenMoat Cloud' })).toBeNull();
  });

  it('names a page by its sidebar label, the deepest entry first, and a trail from its last crumb', () => {
    expect(pageLabel('')).toBe('Overview');
    expect(pageLabel('live')).toBe('Live');
    expect(pageLabel('mcp')).toBe('MCP');
    expect(pageLabel('machines/m-1/protection')).toBe('Machines');
    expect(pageLabel('analytics/usage')).toBe('Usage');
    expect(pageLabel('machinesx')).toBeNull();
    expect(titleNames('machines/m-1', [{ text: 'Machines' }, { text: 'maya-macbook' }])).toEqual(['maya-macbook', 'Machines']);
    expect(titleNames('live', null)).toEqual(['Live']);
  });

  it('has a name for every route the console declares', () => {
    const routes = consoleRoutes();
    expect(routes.length).toBeGreaterThan(25);
    const unnamed = routes.filter((r) => pageLabel(r === 'index' ? '' : r) === null);
    expect(unnamed).toEqual([]);
    expect(pageLabel('')).not.toBeNull();
  });

  it('is set by the shell: Cloud with the workspace, a detail page with its item, locally with the product only', async () => {
    renderConsole({ route: '/live' });
    await waitFor(() => expect(document.title).toBe('Live · Acme Labs · OpenMoat Cloud'));
  });

  it('puts a machine’s name before its page', async () => {
    renderConsole({ route: '/machines/maya-mbp', mode: 'local', data: sample({ scenario: 'personal' }) });
    await waitFor(() => expect(document.title).toMatch(/ · Machines · OpenMoat$/));
    expect(document.title.startsWith('Machines')).toBe(false);
  });

  it('names a local page without a workspace', async () => {
    renderConsole({ route: '/mcp', mode: 'local', data: sample({ scenario: 'personal' }) });
    await waitFor(() => expect(document.title).toBe('MCP · OpenMoat'));
  });
});
