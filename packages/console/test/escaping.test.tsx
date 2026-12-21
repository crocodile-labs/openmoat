// Text from data is rendered as text: markup in a command, a machine name or a reason
// shows as characters and never becomes an element.
import { screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Decision } from '../src';
import { renderConsole, sample } from './helpers';

const HOSTILE = '<img src=x onerror="window.__pwned=1"><script>window.__pwned=1</script>';

describe('text from data is escaped', () => {
  it('a command, machine and rule with markup render as text in Live', async () => {
    const data = sample();
    const evil: Decision = {
      id: 'ev_evil',
      at: data.now(),
      machine: `${HOSTILE}-host`,
      agent: HOSTILE,
      toolKind: 'shell',
      tool: HOSTILE,
      call: { shown: 'text', text: HOSTILE },
      verdict: 'deny',
      rules: [HOSTILE],
      session: '0'.repeat(64),
      checkMs: 1,
    };
    vi.spyOn(data, 'decisions').mockResolvedValue({ items: [evil], next: null });
    const { container } = renderConsole({ route: '/live', data });
    expect((await screen.findAllByText(HOSTILE)).length).toBeGreaterThan(0);
    expect(container.querySelector('img')).toBeNull();
    expect(container.querySelector('main script')).toBeNull();
    expect((window as unknown as { __pwned?: number }).__pwned).toBeUndefined();
  });

  it('a held call’s text and reason with markup render as text in Approvals', async () => {
    const data = sample();
    const page = await data.approvals();
    const [held] = page.waiting;
    if (!held) throw new Error('the sample has held calls');
    vi.spyOn(data, 'approvals').mockResolvedValue({
      ...page,
      waiting: [{ ...held, text: { text: HOSTILE, cut: false, redacted: false }, reason: HOSTILE, machine: HOSTILE }],
    });
    const { container } = renderConsole({ route: '/approvals', data });
    expect((await screen.findAllByText(HOSTILE)).length).toBeGreaterThan(0);
    expect(screen.getAllByText((t) => t.includes(HOSTILE)).length).toBeGreaterThan(1);
    expect(container.querySelector('img')).toBeNull();
  });

  it('a metadata-only call never shows text: only the hash’s first digits', async () => {
    const data = sample();
    const page = await data.decisions({ filter: {}, cursor: null, limit: 50 });
    const hashed = page.items.find((d) => d.call.shown === 'hash' && d.toolKind === 'shell');
    if (!hashed || hashed.call.shown !== 'hash') throw new Error('the sample has metadata-only calls');
    renderConsole({ route: '/live', data });
    expect((await screen.findAllByText(`cmd#${hashed.call.hash.slice(0, 4)}…${hashed.call.hash.slice(-4)}`)).length).toBeGreaterThan(0);
    expect(screen.queryByText(hashed.call.hash)).toBeNull();
  });
});
