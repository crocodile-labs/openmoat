// The local console's page: what `openmoat serve` embeds and serves (ADR-157). It reads
// the run's token from the link, then runs ConsoleApp in local mode on the API of this
// machine. Fonts are the Latin subsets only, to keep the binary small.
import '@fontsource/inter/latin-400.css';
import '@fontsource/inter/latin-500.css';
import '@fontsource/inter/latin-600.css';
import '@fontsource/inter/latin-700.css';
import '@fontsource/jetbrains-mono/latin-400.css';
import '@openmoat/ui/tokens.css';
import '@openmoat/ui/base.css';
import '@openmoat/ui/components.css';
import './local.css';

import { StrictMode, useMemo } from 'react';
import { createRoot } from 'react-dom/client';
import { BrowserRouter } from 'react-router';
import { ConsoleApp, createLocalData, readToken } from '../src';

function NoToken() {
  return (
    <main className="local-no-token">
      <h1>OpenMoat</h1>
      <p>
        This page needs the link <code>openmoat serve</code> opened, which carries the run&apos;s token. Run{' '}
        <code>openmoat serve</code> at your terminal and open the link it prints.
      </p>
    </main>
  );
}

function Local({ token }: { readonly token: string }) {
  const data = useMemo(() => createLocalData({ token }), [token]);
  return (
    <BrowserRouter>
      <ConsoleApp data={data} mode="local" user={{ name: 'You', initials: 'Y' }} topBarStart="This machine" />
    </BrowserRouter>
  );
}

const token = readToken(window);
const root = document.getElementById('root');
if (root) {
  createRoot(root).render(<StrictMode>{token === null ? <NoToken /> : <Local token={token} />}</StrictMode>);
}
