// The local console when `openmoat serve` is gone (F-10-6, a): the server stopped (Ctrl-C),
// or this tab's link has no token. It names the one next step and says the machine is
// still protected; the page reads nothing and needs no data.

import { useBrand } from '../../brand';
import { CmdBox } from '../../components/Parts';
import { m } from './messages';

export function LocalStopped() {
  const brand = useBrand();
  return (
    <main className="stopped-page">
      <span className="row">
        {brand.logo}
        <span className="strong">{brand.productName}</span>
      </span>
      <section className="stopped-card" aria-labelledby="om-stopped">
        <h1 className="h1" id="om-stopped">
          {m.stopped.title}
        </h1>
        <p className="sub mt4">{m.stopped.runAgain}</p>
        <div className="mt16">
          <CmdBox lines={[m.stopped.command]} />
        </div>
        <p className="meta stopped-why">{m.stopped.why}</p>
      </section>
    </main>
  );
}
