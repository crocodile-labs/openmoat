import { QueryClient } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { ConsoleApp } from '../src';
import type { ConsoleAppProps, ConsoleData, SampleData, SampleOptions, Workspace } from '../src';
import { createSampleData } from '../src';

export const ACME: Workspace = { id: 'acme', name: 'Acme Labs', kind: 'team', role: 'Admin', plan: 'Teams', href: '/acme-labs' };
export const NORTHWIND: Workspace = { id: 'northwind', name: 'Northwind', kind: 'team', role: 'Member', plan: 'Business', href: '/northwind', markTone: 'ok' };
export const MAYA: Workspace = { id: 'maya', name: 'Maya', kind: 'personal', role: 'Owner', plan: 'Personal', href: '/~maya' };

/** Sample data with no delay, a fixed clock and no live stream: tests decide when things happen. */
export function sample(options: SampleOptions = {}): SampleData {
  return createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0, ...options });
}

/** A ConsoleData whose every request stays pending: the loading state. */
export function pendingData(): ConsoleData {
  const never = (): Promise<never> => new Promise<never>(() => undefined);
  return new Proxy({} as ConsoleData, {
    get: (_t, key) => (key === 'subscribeDecisions' ? () => () => undefined : never),
  });
}

export function renderConsole(
  { route = '/', data = sample(), mode = 'cloud', ...rest }: Partial<ConsoleAppProps> & { readonly route?: string } = {},
) {
  const clock = 'now' in data && typeof data.now === 'function' ? (data as SampleData).now : () => Date.now();
  return render(
    <MemoryRouter initialEntries={[route]}>
      <ConsoleApp
        data={data}
        mode={mode}
        clock={clock}
        queryClient={new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: Infinity } } })}
        user={{ name: 'Maya R.', initials: 'MR' }}
        workspace={ACME}
        {...rest}
      />
    </MemoryRouter>,
  );
}
