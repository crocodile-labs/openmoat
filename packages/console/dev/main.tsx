// The playground: the whole console on sample data. The bar at the top of the page
// switches the mode, the sample organisation, and makes every request fail, so each
// screen's states can be seen.
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/inter/700.css';
import '@fontsource/inter/800.css';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/500.css';
import '@fontsource/jetbrains-mono/700.css';
import '@openmoat/ui/tokens.css';
import '@openmoat/ui/base.css';
import '@openmoat/ui/components.css';
import './playground.css';

import { StrictMode, useMemo, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { BrowserRouter } from 'react-router';
import { ConsoleApp, createSampleData } from '../src';
import type { ConsoleMode, SampleScenario, Workspace } from '../src';

// Each sample workspace has its own address, as in Cloud: the switcher's links go there,
// and "Open in a new tab" opens the playground on that workspace.
const ACME: Workspace = {
  id: 'acme',
  name: 'Acme Labs',
  kind: 'team',
  role: 'Owner',
  plan: 'Teams',
  members: 6,
  href: '/?workspace=acme',
  live: { text: '2 waiting for you', tone: 'waiting' },
};
const MAYA: Workspace = { id: 'maya', name: 'Personal', kind: 'personal', role: 'Owner', plan: 'Personal', members: 1, href: '/?workspace=maya', live: { text: 'nothing waiting' } };
const NORTHWIND: Workspace = {
  id: 'northwind',
  name: 'Northwind',
  kind: 'team',
  role: 'Developer',
  plan: 'Business',
  href: '/?workspace=northwind',
  markTone: 'grey',
  needsSso: true,
  live: { text: 'needs company sign-in', tone: 'sign-in' },
};
const WORKSPACES: readonly Workspace[] = [MAYA, ACME, NORTHWIND];

function Playground() {
  const [mode, setMode] = useState<ConsoleMode>('cloud');
  const [scenario, setScenario] = useState<SampleScenario>(() => (new URLSearchParams(window.location.search).get('workspace') === 'maya' ? 'personal' : 'team'));
  const [failing, setFailing] = useState(false);
  const [relay, setRelay] = useState(false);
  const data = useMemo(() => createSampleData({ scenario: mode === 'local' ? 'personal' : scenario, relay }), [mode, scenario, relay]);
  data.failWith(failing ? 'offline' : null);
  const personal = mode === 'cloud' && scenario === 'personal';
  return (
    <>
      <div className="playground-bar" role="group" aria-label="Playground">
        <strong>Playground</strong>
        <label>
          Mode{' '}
          <select value={mode} onChange={(e) => setMode(e.target.value as ConsoleMode)}>
            <option value="cloud">Cloud</option>
            <option value="local">Local</option>
          </select>
        </label>
        <label>
          Sample{' '}
          <select value={scenario} disabled={mode === 'local'} onChange={(e) => setScenario(e.target.value as SampleScenario)}>
            <option value="team">Acme Labs (team)</option>
            <option value="personal">Maya (personal)</option>
            <option value="empty">No machines yet</option>
            <option value="enrolled">Enrolled, not sending yet</option>
          </select>
        </label>
        <label>
          <input type="checkbox" checked={failing} onChange={(e) => setFailing(e.target.checked)} /> Requests fail
        </label>
        <label>
          <input type="checkbox" checked={relay} disabled={mode === 'local'} onChange={(e) => setRelay(e.target.checked)} /> Approval relay (planned)
        </label>
      </div>
      <BrowserRouter>
        <ConsoleApp
          key={`${mode}-${scenario}-${String(relay)}`}
          data={data}
          mode={mode}
          capabilities={{ answerApprovals: relay }}
          clock={data.now}
          user={{ name: 'Maya R.', initials: 'MR', email: 'maya@acme.example' }}
          machineName="maya-mbp"
          topBarStart="Sample data"
          bellCount={5}
          onOpenNotifications={() => window.alert('The host app opens its notifications panel.')}
          links={{ upgrade: '/?page=plans', settings: '/?page=settings', account: '/?page=account', invite: '/?page=invite', newWorkspace: '/?page=new-workspace', newCase: '/?page=new-case', signOut: '/?page=signed-out', joinRequests: '/?page=join-requests', pendingChanges: '/?page=pending-changes', machineTokens: '/?page=tokens' }}
          accessContact="Maya R. (Owner), Lena W. or Arjun K. (Admins)"
          onSsoStepUp={(id) => window.alert(`The host app asks for ${id}'s company sign-in.`)}
          navBadges={{ 'machine-approvals': { count: 2, waiting: true } }}
          cacheScope={['org', `${mode}-${scenario}`]}
          workspace={personal ? MAYA : ACME}
          workspaces={WORKSPACES}
          onSwitchWorkspace={(id) => setScenario(id === 'maya' ? 'personal' : 'team')}
          onAction={(action) => window.alert(`The host app does this: ${JSON.stringify(action)}`)}
        />
      </BrowserRouter>
    </>
  );
}

const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Playground />
    </StrictMode>,
  );
}
