// Edits carry the version the person saw and are refused, not overwritten, when someone
// changed the same thing first; creates carry an idempotency key, so a retry or a
// double submit creates nothing twice.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, renderHook, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { ConflictNotice, ConsoleDataContext, ConsoleDataError, conflictOf, errorKind } from '../src';
import type { ConsoleData } from '../src';
import { useAnswerApproval } from '../src/data/hooks';
import { renderConsole, sample } from './helpers';

const MIN = 60_000;

async function firstFinding(data: ConsoleData) {
  const page = await data.findings({ view: 'needs-review', type: 'all' });
  const first = page.items[0];
  if (!first) throw new Error('the sample has findings');
  return first;
}

async function markFirst(title: string) {
  const user = userEvent.setup();
  await user.click((await screen.findAllByRole('checkbox', { name: `Select: ${title}` }))[0] as HTMLElement);
  await user.click(screen.getByRole('button', { name: /Mark 1 as reviewed/ }));
  await user.click(screen.getByRole('menuitem', { name: 'Mark the selected findings as reviewed' }));
  return user;
}

describe('ConsoleDataError conflict', () => {
  it('carries who changed it and when; conflictOf reads it, and nothing else', () => {
    const e = new ConsoleDataError('conflict', 'finding f1', { changedBy: 'Lena W.', changedAt: 5, version: 3, id: 'f1' });
    expect(errorKind(e)).toBe('conflict');
    expect(conflictOf(e)).toEqual({ changedBy: 'Lena W.', changedAt: 5, version: 3, id: 'f1' });
    expect(conflictOf(new ConsoleDataError('offline'))).toBeNull();
    expect(conflictOf(new Error('x'))).toBeNull();
  });

  it('the sample refuses a stale mark with a conflict and saves none of the marks', async () => {
    const data = sample();
    const page = await data.findings({ view: 'needs-review', type: 'all' });
    const [a, b] = page.items;
    if (!a || !b) throw new Error('the sample has two findings');
    expect(a.version).toBe(1);
    await data.markReviewed([{ id: a.id, ifVersion: 1 }]);
    const stale = data.markReviewed([
      { id: b.id, ifVersion: 1 },
      { id: a.id, ifVersion: 1 },
    ]);
    await expect(stale).rejects.toMatchObject({ kind: 'conflict', conflict: { changedBy: 'You', version: 2, id: a.id } });
    const after = await data.findings({ view: 'all', type: 'all' });
    expect(after.items.find((f) => f.id === b.id)?.status).not.toBe('reviewed');
    // Against the current version, it goes through.
    await data.markReviewed([{ id: a.id, ifVersion: 2 }]);
  });
});

describe('ConflictNotice', () => {
  it('says who changed it, when, that nothing was saved, and offers Review and Keep mine', async () => {
    const user = userEvent.setup();
    const onReview = vi.fn();
    const onKeepMine = vi.fn();
    const now = 1_000_000_000;
    render(<ConflictNotice conflict={{ changedBy: 'Lena W.', changedAt: now - 2 * MIN }} now={now} onReview={onReview} onKeepMine={onKeepMine} />);
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain('Lena W. changed this 2 min ago. Your change was not saved.');
    await user.click(within(alert).getByRole('button', { name: 'Review' }));
    await user.click(within(alert).getByRole('button', { name: 'Keep mine' }));
    expect(onReview).toHaveBeenCalledTimes(1);
    expect(onKeepMine).toHaveBeenCalledTimes(1);
  });
});

describe('marking findings with versions', () => {
  it('sends the version each row was drawn with', async () => {
    const data = sample();
    const first = await firstFinding(data);
    const mark = vi.spyOn(data, 'markReviewed');
    renderConsole({ route: '/findings', data });
    await markFirst(first.title);
    await waitFor(() => expect(mark).toHaveBeenCalledTimes(1));
    expect(mark.mock.calls[0]?.[0]).toEqual([{ id: first.id, ifVersion: 1 }]);
  });

  it('a conflict shows the notice; Keep mine sends again against the current version', async () => {
    const data = sample();
    const first = await firstFinding(data);
    const changedAt = data.now() - 2 * MIN;
    const mark = vi
      .spyOn(data, 'markReviewed')
      .mockRejectedValueOnce(new ConsoleDataError('conflict', 'stale', { changedBy: 'Lena W.', changedAt, version: 4, id: first.id }))
      .mockResolvedValueOnce(undefined);
    renderConsole({ route: '/findings', data });
    const user = await markFirst(first.title);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('Lena W. changed this 2 min ago. Your change was not saved.');
    await user.click(within(alert).getByRole('button', { name: 'Keep mine' }));
    await waitFor(() => expect(mark).toHaveBeenCalledTimes(2));
    expect(mark.mock.calls[1]?.[0]).toEqual([{ id: first.id, ifVersion: 4 }]);
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  it('Review drops the change and reloads the findings; nothing is sent again', async () => {
    const data = sample();
    const first = await firstFinding(data);
    const mark = vi
      .spyOn(data, 'markReviewed')
      .mockRejectedValueOnce(new ConsoleDataError('conflict', 'stale', { changedBy: 'Lena W.', changedAt: data.now() - MIN, version: 2, id: first.id }));
    const findings = vi.spyOn(data, 'findings');
    renderConsole({ route: '/findings', data });
    const user = await markFirst(first.title);
    const alert = await screen.findByRole('alert');
    const before = findings.mock.calls.length;
    await user.click(within(alert).getByRole('button', { name: 'Review' }));
    await waitFor(() => expect(findings.mock.calls.length).toBeGreaterThan(before));
    expect(screen.queryByRole('alert')).toBeNull();
    expect(mark).toHaveBeenCalledTimes(1);
  });

  it('another failure says the marks were not saved, without the conflict notice', async () => {
    const data = sample();
    const first = await firstFinding(data);
    vi.spyOn(data, 'markReviewed').mockRejectedValueOnce(new ConsoleDataError('offline'));
    renderConsole({ route: '/findings', data });
    await markFirst(first.title);
    expect((await screen.findByRole('alert')).textContent).toBe('The findings were not marked as reviewed. Try again.');
  });
});

describe('idempotent answers', () => {
  function wrapper(data: ConsoleData) {
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return ({ children }: { readonly children: ReactNode }) => (
      <QueryClientProvider client={qc}>
        <ConsoleDataContext.Provider value={data}>{children}</ConsoleDataContext.Provider>
      </QueryClientProvider>
    );
  }

  it('the same answer to the same call reuses its key; another answer gets a new one', async () => {
    const data = sample();
    const [held] = (await data.approvals()).waiting;
    if (!held) throw new Error('the sample has held calls');
    const answer = vi.spyOn(data, 'answerApproval');
    const { result } = renderHook(() => useAnswerApproval(), { wrapper: wrapper(data) });
    const approve = { id: held.id, digest: held.digest, answer: 'approve' as const };
    await result.current.mutateAsync(approve);
    await result.current.mutateAsync(approve);
    await result.current.mutateAsync({ ...approve, answer: 'decline' });
    const keys = answer.mock.calls.map((c) => c[1]?.idempotencyKey);
    expect(keys[0]).toMatch(/^[0-9a-f-]{36}$/);
    expect(keys[1]).toBe(keys[0]);
    expect(keys[2]).not.toBe(keys[0]);
  });

  it('the sample answers a repeated key with the first outcome, not a second answer', async () => {
    const data = sample();
    const [held] = (await data.approvals()).waiting;
    if (!held) throw new Error('the sample has held calls');
    const ans = { id: held.id, digest: held.digest, answer: 'decline' as const };
    const first = await data.answerApproval(ans, { idempotencyKey: 'k1' });
    expect(first.status).toBe('accepted');
    expect(await data.answerApproval(ans, { idempotencyKey: 'k1' })).toEqual(first);
    // Without the key, a second answer to the same call is refused as used.
    expect(await data.answerApproval(ans)).toMatchObject({ status: 'refused', reason: 'used' });
    // The same key for a different answer is refused.
    await expect(data.answerApproval({ ...ans, answer: 'approve' }, { idempotencyKey: 'k1' })).rejects.toBeInstanceOf(ConsoleDataError);
  });
});
