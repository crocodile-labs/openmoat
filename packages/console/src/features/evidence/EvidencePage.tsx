// Evidence: an auditor's report for a period (SOC 2, ISO 27001, OWASP LLM), as a
// PDF and a pack that holds what `openmoat audit verify` checks offline, the control
// mapping with counts where the host has one, and witnessed checkpoints. Where the plan has only the summary, the
// pack is absent. Cloud only (`evidence`); needs `evidence.export`.

import { useState } from 'react';
import { Button } from '../../components/Button';
import { Callout, CmdBox, Kv, LoadingRows, Panel, Select, StateBlock } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useEvidence } from '../../data/hooks';
import type { EvidencePage as Evidence } from '../../data/types';
import { useConsoleConfig } from '../../lib/config';
import { formatCompact, formatCount, formatDay } from '../../lib/format';
import { m } from './messages';

function Generate({ page, onDone }: { readonly page: Evidence; readonly onDone: (kind: 'pdf' | 'pack') => void }) {
  const { onAction } = useConsoleConfig();
  const [period, setPeriod] = useState(page.periods[0]?.id ?? '');
  const [frameworks, setFrameworks] = useState<ReadonlySet<string>>(() => new Set(page.frameworks.filter((f) => f.on).map((f) => f.id)));
  const toggle = (id: string): void =>
    setFrameworks((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });
  const run = (kind: 'pdf' | 'pack'): void => {
    onAction({ type: 'evidence-report', kind, period, frameworks: [...frameworks] });
    onDone(kind);
  };
  return (
    <Panel title={m.newReport}>
      <Kv
        keyWidth={96}
        rows={[
          [
            m.period,
            <>
              <label className="sr-only" htmlFor="om-ev-period">
                {m.period}
              </label>
              <Select id="om-ev-period"  value={period} onChange={(e) => setPeriod(e.target.value)}>
                {page.periods.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </Select>
            </>,
          ],
          ...(page.frameworks.length === 0
            ? []
            : [
                [
                  m.frameworks,
                  <div key="f" className="col g6">
                    {page.frameworks.map((f) => (
                      <label key={f.id} className="row">
                        <input type="checkbox" checked={frameworks.has(f.id)} onChange={() => toggle(f.id)} />
                        {f.label}
                      </label>
                    ))}
                  </div>,
                ] as const,
              ]),
          [m.includes, page.frameworks.length === 0 ? m.includesValue : `${m.includesControls} · ${m.includesValue}`],
        ]}
      />
      <div className="row mt16">
        <Button onClick={() => run('pdf')}>{page.pack ? m.pdf : m.summary}</Button>
        {page.pack && (
          <Button variant="secondary" onClick={() => run('pack')}>
            {m.pack}
          </Button>
        )}
      </div>
    </Panel>
  );
}

/** How often the page looks for the report it asked for, while it is being made. */
const REPORT_REFRESH_MS = 5_000;

export default function EvidencePage() {
  const { onAction } = useConsoleConfig();
  /** The report asked for, and the reports there were then: a new one is it. */
  const [asked, setAsked] = useState<{ readonly kind: 'pdf' | 'pack'; readonly before: ReadonlySet<string> } | null>(null);
  const [known, setKnown] = useState<readonly Evidence['reports'][number][]>([]);
  const ready = asked === null ? null : (known.find((r) => !asked.before.has(r.id)) ?? null);
  const q = useEvidence(asked !== null && ready === null ? REPORT_REFRESH_MS : false);
  const page = q.data;
  // Keep the latest list for the check above (React's "adjusting state" pattern).
  if (page !== undefined && page.reports !== known) setKnown(page.reports);
  const done = asked?.kind ?? null;
  return (
    <div className="page">
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub}</p>
        </div>
        <Button variant="secondary" onClick={() => onAction({ type: 'evidence-share' })}>
          {m.share}
        </Button>
      </div>
      {done !== null && (
        <Callout tone="allow" role="status">
          {ready !== null ? m.ready(ready.period, ready.pages, ready.packBytes !== null) : done === 'pdf' ? m.pdfStarted : m.packStarted}
        </Callout>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : (
        <div className="split side-360">
          <div className="split-main">
            <Generate
              page={page}
              onDone={(kind) => {
                setAsked({ kind, before: new Set(page.reports.map((r) => r.id)) });
                // A host that makes the report at once has it on the first look.
                void q.refetch();
              }}
            />
            {!page.pack && <Callout icon="info">{m.summaryOnly}</Callout>}
            {page.controls.length === 0 && page.reports.length === 0 && (
              <div className="card flush">
                <StateBlock icon="evidence" title={m.empty.title} body={m.empty.body} />
              </div>
            )}
            {page.controls.length > 0 && (
              <Panel title={m.controls} flush>
                <table className="tbl dense">
                  <caption className="sr-only">{m.controls}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{m.cols.control}</th>
                      <th scope="col">{m.cols.name}</th>
                      <th scope="col">{m.cols.evidence}</th>
                      <th scope="col" className="n">{m.cols.count}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {page.controls.map((c) => (
                      <tr key={c.id}>
                        <td className="mono small">{c.id}</td>
                        <td>{c.name}</td>
                        <td className="meta">{c.evidence}</td>
                        <td className="n">{c.counts.map((n) => (n >= 1_000_000 ? formatCompact(n) : formatCount(n))).join(' / ')}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </Panel>
            )}
            {page.reports.length > 0 && (
              <Panel title={m.past} flush>
                <table className="tbl dense">
                  <caption className="sr-only">{m.past}</caption>
                  <thead>
                    <tr>
                      <th scope="col">{m.cols.report}</th>
                      <th scope="col">{m.cols.period}</th>
                      <th scope="col">{m.cols.by}</th>
                      <th scope="col">{m.cols.size}</th>
                      <th scope="col" className="row-act">
                        <span className="sr-only">{m.cols.actions}</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {page.reports.map((r) => (
                      <tr key={r.id}>
                        <td>{r.name}</td>
                        <td>{r.period}</td>
                        <td>{r.by}</td>
                        <td className="meta">{m.size(r.pages, r.packBytes)}</td>
                        <td className="row-act">
                          <Button variant="secondary" onClick={() => onAction({ type: 'evidence-download', report: r.id })}>
                            {m.download}
                          </Button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </Panel>
            )}
          </div>
          <div className="split-side">
            <Panel title={m.chain}>
              <Callout tone={page.chain.verified ? 'allow' : 'review'}>{page.chain.verified ? m.chainOk(formatCount(page.chain.entries), page.chain.gaps) : m.chainNot}</Callout>
              <p className="meta note-10 mb8">
                {m.verifyYourself}
              </p>
              <CmdBox lines={[m.verifyCommand]} />
            </Panel>
            <Panel title={m.witnessed}>
              {page.checkpoints.length === 0 ? (
                <p className="meta">{m.noCheckpoints}</p>
              ) : (
                page.checkpoints.map((c) => (
                  <div key={c.at} className="row">
                    <span className="meta day-label">
                      {formatDay(c.at)}
                    </span>
                    <span className="mono small grow wrap-any">{c.root}</span>
                    <Pill tone={c.witnesses > 0 ? 'ok' : 'warn'}>{m.witnesses(c.witnesses)}</Pill>
                  </div>
                ))
              )}
            </Panel>
          </div>
        </div>
      )}
    </div>
  );
}
