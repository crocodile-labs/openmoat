// A session (F-5-7; local F-10-4): its replay of verdicts, its calls, and its taint chain
// as rule ids and kinds only (secret_read, untrusted_content, injected_input), never a
// path, host or text. What the machine did not send is "not reported by this machine"
// (Cloud) or "not recorded on this machine" (local), never "none" or 0 (ADR-157 §2).

import { useState } from 'react';
import type { ReactNode } from 'react';
import { Link, useParams } from 'react-router';
import { useProduct } from '../../brand';
import { StackBars } from '../../components/charts/StackBars';
import { Callout, CmdText, Ident, Kv, LoadingRows, Panel, Person, TabsFilter, useTrail } from '../../components/Parts';
import { Pill, VerdictPill } from '../../components/Pill';
import { PlannedButton } from '../../components/Planned';
import { ErrorState } from '../../components/States';
import { Button } from '../../components/Button';
import { useSession, useVerifySession } from '../../data/hooks';
import type { Decision, SessionDetail, TaintLink, TokenCounts } from '../../data/types';
import { callLabel } from '../../lib/calls';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { formatClock, formatCount, formatDuration, formatHm, formatTokens } from '../../lib/format';
import { isModelName, isRuleId, keyed } from '../../lib/ids';
import { common, parts } from '../../messages';
import { shell } from '../../shell/messages';
import { m } from './messages';

const d = m.detail;
type Tab = 'all' | 'verdicts' | 'files' | 'mcp';

function inTab(e: Decision, tab: Tab): boolean {
  if (tab === 'verdicts') return e.verdict === 'review' || e.verdict === 'deny';
  if (tab === 'files') return e.toolKind === 'fs.write';
  if (tab === 'mcp') return e.toolKind === 'mcp';
  return true;
}

/** A call as a keyed hash, its text from a full-text machine, or "path not sent". */
function callCell(e: Decision): string {
  return e.call.shown === 'hash' && e.toolKind !== 'fs.read' && e.toolKind !== 'fs.write' ? keyed('cmd', e.call.hash) : callLabel(e.call, e.toolKind);
}

/** One step of the chain: its time, its rule id and kind, and what happened. Nothing else is shown. */
function TaintStep({ link }: { readonly link: TaintLink }) {
  const t = d.taint;
  const what =
    link.link === 'source'
      ? t.allowedTainted
      : link.verdict === 'deny'
        ? t.neverRan
        : link.answer === null
          ? t.waiting
          : t.answered(t.outcome[link.answer.outcome], link.answer.by, formatDuration(link.answer.afterMs));
  // A rule id and a kind from the protocol's closed lists only: anything else a host put
  // there (a path, a host) is not shown.
  const kind = link.link === 'source' && Object.hasOwn(common.taintKind, link.taint) ? link.taint : null;
  const rule = isRuleId(link.rule) ? link.rule : common.ruleHidden;
  return (
    <li className="row taint-row">
      <span className={link.link === 'stricter' && link.verdict === 'deny' ? 'timeline-dot deny' : 'timeline-dot'} aria-hidden="true" />
      <span className="col g0">
        <span>
          <span className="num">{formatHm(link.at)}</span> · <span className="mono small strong">{rule}</span>
          {kind !== null && (
            <>
              {' · '}
              <span className="mono small">{kind}</span>
            </>
          )}
        </span>
        <span className="meta">{what}</span>
      </span>
    </li>
  );
}

function Taint({ s, local }: { readonly s: SessionDetail; readonly local: boolean }) {
  const p = useProduct();
  const t = d.taint;
  if (s.taint === null) {
    return (
      <Panel title={t.title} aside={<span className="meta">{local ? parts.notRecorded : parts.notReportedMachine}</span>}>
        <p className="sub m0">
          {local ? t.notLocal(p) : t.notShared}
        </p>
      </Panel>
    );
  }
  const stopped = s.taint.some((l) => l.link === 'stricter' && l.verdict === 'deny');
  return (
    <Panel title={t.title} aside={s.taint.length === 0 ? <Pill tone="ok">{t.clean}</Pill> : <Pill tone={stopped ? 'bad' : 'warn'}>{stopped ? t.stopped : t.held}</Pill>}>
      {s.taint.length === 0 ? (
        <p className="sub m0">
          {t.none}
        </p>
      ) : (
        <ul className="plain-list" aria-label={t.label}>
          {s.taint.map((l, i) => (
            <TaintStep key={i} link={l} />
          ))}
        </ul>
      )}
      <p className="meta note-8">
        {t.foot}
      </p>
    </Panel>
  );
}

function Usage({ usage, local }: { readonly usage: TokenCounts | null; readonly local: boolean }) {
  const u = d.usage;
  const nr = local ? parts.notRecorded : parts.notReportedMachine;
  if (usage === null) {
    return (
      <Panel title={local ? u.titleLocal : u.title} aside={<span className="meta">{nr}</span>}>
        <p className="sub m0">
          {u.localNote}
        </p>
      </Panel>
    );
  }
  const cell = (v: number | null, label: string) => (
    <span className="col g0">
      <b className="num">{v === null ? common.notReported : formatTokens(v)}</b>
      <span className="meta">{label}</span>
    </span>
  );
  return (
    <Panel title={u.title}>
      <div className="row g20">
        {cell(usage.input, u.input)}
        {cell(usage.output, u.output)}
        {cell(usage.cached, u.cached)}
        {cell(usage.reasoning, u.reasoning)}
      </div>
      <p className="meta note-8">
        {u.reported}
      </p>
    </Panel>
  );
}

function Calls({ s, tab, local }: { readonly s: SessionDetail; readonly tab: Tab; readonly local: boolean }) {
  const rows = s.events.filter((e) => inTab(e, tab));
  return (
    <Panel
      title={d.calls}
      flush
      aside={<span className="meta">{local ? d.newest(rows.length, s.session.calls) : s.fullText ? d.fullTextOn(s.session.machine) : d.fullTextOff(s.session.machine)}</span>}
    >
      <table className="tbl dense">
        <caption className="sr-only">{d.callsCaption}</caption>
        <thead>
          <tr>
            <th scope="col">{d.col.time}</th>
            {local && <th scope="col">{d.col.kind}</th>}
            {local && <th scope="col">{d.col.call}</th>}
            <th scope="col">{d.col.verdict}</th>
            <th scope="col">{d.col.rule}</th>
            {!local && <th scope="col">{d.col.call}</th>}
            {!local && <th scope="col">{d.col.why}</th>}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 ? (
            <tr>
              <td colSpan={5} className="empty-row">
                {d.noCalls}
              </td>
            </tr>
          ) : (
            rows.map((e) => (
              <tr key={e.id}>
                <td className="meta num">{formatClock(e.at)}</td>
                {local && <td>{common.toolKind[e.toolKind]}</td>}
                {local && <td className="mono small clip">{callCell(e)}</td>}
                <td>
                  <VerdictPill verdict={e.verdict} />
                </td>
                <td className="mono small">
                  <Ident value={e.rules[0] ?? common.none} />
                </td>
                {!local && <td className="mono small clip">{callCell(e)}</td>}
                {!local && (
                  <td className="clip">
                    {e.why ?? ''}
                    {e.shadow?.map((x) => (
                      <span key={x.rule} className="meta">
                        {' '}
                        · {d.shadow(x.rule, x.would)}
                      </span>
                    ))}
                  </td>
                )}
              </tr>
            ))
          )}
        </tbody>
      </table>
    </Panel>
  );
}

function Chart({ s }: { readonly s: SessionDetail }) {
  const c = d.chart;
  const v = s.session.verdicts;
  return (
    <Panel
      title={c.title}
      aside={
        <span className="row g6">
          <Pill tone="ok">{c.allow(formatCount(v.allow + v.defer))}</Pill>
          <Pill tone="warn">{c.review(formatCount(v.review))}</Pill>
          <Pill tone="bad">{c.deny(formatCount(v.deny))}</Pill>
        </span>
      }
    >
      <StackBars
        label={c.label(formatCount(v.allow + v.defer), formatCount(v.review), formatCount(v.deny))}
        bucketHeader={c.time}
        series={[
          { key: 'allow', label: c.allowWord, tone: 'ok' },
          { key: 'review', label: c.reviewWord, tone: 'warn' },
          { key: 'deny', label: c.denyWord, tone: 'bad' },
        ]}
        buckets={s.timeline.map((b) => ({ key: String(b.start), label: formatHm(b.start), values: { allow: b.allow, review: b.review, deny: b.deny } }))}
      />
    </Panel>
  );
}

function Tile({ label, value }: { readonly label: string; readonly value: ReactNode }) {
  return (
    <div className="kpis-cell local-tile">
      <span className="meta">{label}</span>
      <span className="kpis-v">{value}</span>
    </div>
  );
}

function LocalSession({ s }: { readonly s: SessionDetail }) {
  const nr = <span className="meta">{parts.notRecorded}</span>;
  const v = s.session.verdicts;
  return (
    <>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">
            {d.headingLocal} <span className="mono">{keyed('sess', s.session.id)}</span>
          </h1>
          <p className="sub">{d.subLocal(s.session.agent, s.session.machine, formatHm(s.session.startedAt))}</p>
        </div>
      </div>
      <div className="row g12 stretch">
        <Tile label={d.tiles.calls} value={formatCount(s.session.calls)} />
        <Tile label={d.tiles.denied} value={formatCount(v.deny)} />
        <Tile label={d.tiles.held} value={formatCount(v.review)} />
        <Tile label={d.tiles.taint} value={s.taint === null ? nr : formatCount(s.taint.length)} />
        <Tile label={d.tiles.tokens} value={s.usage === null ? nr : formatTokens((s.usage.input ?? 0) + (s.usage.output ?? 0))} />
      </div>
      <Calls s={s} tab="all" local />
      <Taint s={s} local />
      <Usage usage={s.usage} local />
    </>
  );
}

function CloudSession({ s }: { readonly s: SessionDetail }) {
  const { capabilities, onAction } = useConsoleConfig();
  const to = usePath();
  const now = useNow(30_000);
  const [tab, setTab] = useState<Tab>('all');
  const verify = useVerifySession();
  const r = s.session;
  const count = (t: Tab): number => s.events.filter((e) => inTab(e, t)).length;
  return (
    <>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{d.heading(r.agent, r.machine)}</h1>
          <p className="sub">{d.sub(formatCount(r.calls), formatCount(r.verdicts.review), formatCount(r.verdicts.deny), s.fullText ? d.fullText : d.metadataOnly)}</p>
        </div>
        <div className="row">
          {verify === null ? (
            <PlannedButton label={d.verify} />
          ) : (
            <Button
              variant="secondary"
              pending={verify.isPending}
              onClick={() => {
                onAction({ type: 'verify-session', session: r.id });
                verify.mutate(r.id);
              }}
            >
              {d.verify}
            </Button>
          )}
          {capabilities.evidence && (
            <Link className="btn2" to={to('evidence')}>
              {d.export}
            </Link>
          )}
          {capabilities.cases && <Button onClick={() => onAction({ type: 'open-case', from: { session: r.id } })}>{d.openCase}</Button>}
        </div>
      </div>
      {verify !== null && verify.data !== undefined && (
        <Callout tone={verify.data.intact ? 'allow' : 'deny'} role="status" icon={verify.data.intact ? 'check' : 'alert'}>
          {verify.data.intact ? (
            d.intact(formatCount(verify.data.entries), verify.data.machine)
          ) : (
            <>
              {d.broken(formatCount(verify.data.brokenAt))} <CmdText>{d.brokenCommand}</CmdText>.
            </>
          )}
        </Callout>
      )}
      {verify !== null && verify.isError && (
        <Callout tone="deny" role="alert">
          {d.verifyFailed}
        </Callout>
      )}
      <TabsFilter
        label={d.tabs}
        value={tab}
        onChange={setTab}
        choices={[
          { value: 'all', label: d.tab.all },
          { value: 'verdicts', label: d.tab.verdicts, count: count('verdicts') },
          { value: 'files', label: d.tab.files, count: s.files.written },
          { value: 'mcp', label: d.tab.mcp, count: count('mcp') },
        ]}
      />
      <div className="split side-360">
        <div className="split-main">
          <Chart s={s} />
          <Calls s={s} tab={tab} local={false} />
        </div>
        <div className="split-side">
          <section className="card" aria-label={d.machine}>
            <Kv
              keyWidth={96}
              rows={[
                [d.person, <Person key="p" name={r.person} />],
                [d.machine, `${r.machine} · ${s.os}`],
                [d.agent, `${r.agent} ${s.agentVersion} · ${common.protection[s.protection]}`],
                [
                  d.model,
                  r.model !== null && isModelName(r.model) ? (
                    <>
                      <span className="mono">{r.model}</span> <span className="meta">{d.modelReported}</span>
                    </>
                  ) : (
                    <span className="meta">{parts.notReportedMachine}</span>
                  ),
                ],
                [d.time, r.live ? d.timeLive(formatHm(r.startedAt), formatDuration(now - r.startedAt)) : d.timeRange(formatHm(r.startedAt), formatHm(r.lastCallAt), formatDuration(r.lastCallAt - r.startedAt))],
                [
                  d.repository,
                  s.repository === null ? (
                    <span className="meta">{parts.notReportedMachine}</span>
                  ) : (
                    <>
                      <span className="mono">{s.repository.name ?? keyed('repo', s.repository.hash)}</span> {s.repository.name === null && <span className="meta">{d.repoHashOnly}</span>}
                    </>
                  ),
                ],
              ]}
            />
          </section>
          <Taint s={s} local={false} />
          <Panel title={d.files.title}>
            <div className="row g20 mb8">
              <span>
                <b className="num">{formatCount(s.files.written)}</b> <span className="meta">{d.files.written}</span>
              </span>
            </div>
            {s.files.hashes.slice(0, 3).map((h) => (
              <div key={h} className="row mono small">
                {keyed('path', h)}
              </div>
            ))}
            <span className="meta">{s.files.written > 3 ? d.files.more(s.files.written - 3) : d.files.namesOnly}</span>
          </Panel>
          <Usage usage={s.usage} local={false} />
        </div>
      </div>
    </>
  );
}

export default function SessionDetailPage() {
  const { sessionId = '' } = useParams();
  const { mode } = useConsoleConfig();
  const to = usePath();
  const q = useSession(sessionId);
  useTrail([{ text: shell.nav.sessions, to: to('sessions') }, { text: keyed('sess', sessionId, 4) }]);
  return (
    <div className="page">
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !q.data ? (
        <div className="card flush">
          <LoadingRows rows={8} />
        </div>
      ) : mode === 'local' ? (
        <LocalSession s={q.data} />
      ) : (
        <CloudSession s={q.data} />
      )}
    </div>
  );
}
