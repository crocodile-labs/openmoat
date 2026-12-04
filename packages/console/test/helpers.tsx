import { QueryClient } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { ConsoleApp } from '../src';
import type { ConsoleAppProps, ConsoleData, SampleData, SampleOptions, Workspace } from '../src';
import { createSampleData } from '../src';

export const ACME: Workspace = {
  id: 'acme',
  name: 'Acme Labs',
  kind: 'team',
  role: 'Owner',
  plan: 'Teams',
  members: 6,
  href: '/acme-labs',
  live: { text: '2 waiting for you', tone: 'waiting' },
};
export const NORTHWIND: Workspace = {
  id: 'northwind',
  name: 'Northwind',
  kind: 'team',
  role: 'Developer',
  plan: 'Business',
  href: '/northwind',
  markTone: 'grey',
  needsSso: true,
  live: { text: 'needs company sign-in', tone: 'sign-in' },
};
export const MAYA: Workspace = { id: 'maya', name: 'Personal', kind: 'personal', role: 'Owner', plan: 'Personal', members: 1, href: '/~maya', live: { text: 'nothing waiting' } };
export const CONTOSO: Workspace = { id: 'contoso', name: 'Contoso', kind: 'team', role: 'Auditor', plan: 'Teams', href: '/contoso', live: { text: 'read-only' } };

/** The host's links, as Cloud passes them. */
export const LINKS = {
  upgrade: '/acme-labs/plans',
  settings: '/account/profile',
  invite: '/acme-labs/members/invite',
  newWorkspace: '/new',
  newCase: '/acme-labs/cases/new',
  notifications: '/acme-labs/notifications',
  signOut: '/signed-out',
} as const;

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
