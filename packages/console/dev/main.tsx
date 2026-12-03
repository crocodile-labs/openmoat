// The playground: the whole console on sample data. The bar at the top of the page
// switches the mode, the sample organisation, and makes every request fail, so each
// screen's states can be compared with its board.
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
import type { ConsoleMode, SampleScenario } from '../src';

function Playground() {
  const [mode, setMode] = useState<ConsoleMode>('cloud');
  const [scenario, setScenario] = useState<SampleScenario>('team');
  const [failing, setFailing] = useState(false);
  const data = useMemo(() => createSampleData({ scenario: mode === 'local' ? 'personal' : scenario }), [mode, scenario]);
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
          </select>
        </label>
        <label>
          <input type="checkbox" checked={failing} onChange={(e) => setFailing(e.target.checked)} /> Requests fail
        </label>
      </div>
      <BrowserRouter>
        <ConsoleApp
          key={`${mode}-${scenario}`}
          data={data}
          mode={mode}
          clock={data.now}
          user={{ name: 'Maya R.', initials: 'MR' }}
          topBarStart="Sample data"
          workspace={personal ? { id: 'maya', name: 'Maya', plan: 'Personal', kind: 'personal' } : { id: 'acme', name: 'Acme Labs', plan: 'Teams', kind: 'team' }}
          workspaces={[
            { id: 'acme', name: 'Acme Labs', plan: 'Teams', kind: 'team' },
            { id: 'maya', name: 'Maya', plan: 'Personal', kind: 'personal' },
          ]}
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
