// The tabs of Findings when the host adds its own kinds (Cloud: repositories): the
// machines' first, then the host's, each a page of its own. Nothing without host tabs.

import { useConsoleConfig, usePath } from '../lib/config';
import { parts } from '../messages';
import { TabsLine } from './Parts';

/** `current`: the shown tab's `path`, or `''` for the machines' own. */
export function FindingsTabs({ current }: { readonly current: string }) {
  const { findingsTabs } = useConsoleConfig();
  const to = usePath();
  if (findingsTabs.length === 0) return null;
  const items = [{ id: '', label: parts.findingsTabs.machines, to: to('findings') }, ...findingsTabs.map((t) => ({ id: t.path, label: t.label, to: to(`findings/${encodeURIComponent(t.path)}`) }))];
  return <TabsLine label={parts.findingsTabs.label} items={items} current={current} />;
}
