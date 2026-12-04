// One session's replay (Session-Detail): the verdicts over its time, each call with why
// it was decided, the taint chain that made it stricter, what it wrote and, where the
// agent reports it, its tokens.
//
// The taint chain shows rule ids and kinds only (ADR-153 §3), never a path, URL, host or
// call text, even from a machine that sends full text: a rule id is shown only in the
// shape `openmoat-protocol` gives it, and each step's kind from a closed list.

import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { StackBars } from '../../components/charts/StackBars';
import { DataTable } from '../../components/DataTable';
import { Tabs } from '../../components/Filters';
import { Pill, RuleTag, VerdictPill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import { useSession } from '../../data/hooks';
import type { Decision, SessionDetail, TaintLink } from '../../data/types';
import { callLabel } from '../../lib/calls';
import { useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { isRuleId, keyed } from '../../lib/ids';
import { formatClock, formatCount, formatHm, formatHoursMinutes, formatMinSec, formatTokens } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';
import { modelOf } from './SessionsPage';

type Tab = 'all' | 'verdicts' | 'files' | 'approvals' | 'mcp';
const d = m.detail;
const t = d.taint;

/** A rule id as the chain may show it: only in its protocol shape. */
function RuleId({ rule }: { readonly rule: string }) {
  return isRuleId(rule) ? <span className="mono">{rule}</span> : <span className="faint">{common.ruleHidden}</span>;
}

function kindWord(kind: string): string {
  return (common.toolKind as Readonly<Record<string, string>>)[kind] ?? common.toolKind['tool.unknown'];
}

function taintWord(kind: string): string {
  return (common.taintKind as Readonly<Record<string, string>>)[kind] ?? common.taintKind.untrusted_content;
}

function chainState(chain: readonly TaintLink[]): { tone: Tone; text: string } {
  if (chain.some((l) => l.link === 'stricter' && l.verdict === 'deny')) return { tone: 'bad', text: t.stopped };
  if (chain.some((l) => l.link === 'stricter')) return { tone: 'warn', text: t.held };
  if (chain.length > 0) return { tone: 'warn', text: t.tainted };
  return { tone: 'ok', text: t.clean };
}

function LinkStep({ link }: { readonly link: TaintLink }) {
  if (link.link === 'source') {
    return (
      <li className="taint-step taint-info">
        <span className="taint-dot" aria-hidden="true" />
        <span className="taint-title">
          <span className="mono">{formatHm(link.at)}</span> · <b>{taintWord(link.taint)}</b>
        </span>
        <span className="sm">
          <RuleId rule={link.rule} /> · {t.kind(kindWord(link.toolKind))} · {t.marked}
        </span>
      </li>
    );
  }
  const deny = link.verdict === 'deny';
  const a = link.answer;
  const after =
    a === null
      ? deny
        ? t.neverRan
        : t.waiting
      : a.outcome === 'expired'
        ? t.expired(formatMinSec(a.afterMs))
        : t.answered(a.by ?? '', t.outcome[a.outcome], formatMinSec(a.afterMs)).trim();
  return (
    <li className={cx('taint-step', deny ? 'taint-deny' : 'taint-review')}>
      <span className="taint-dot" aria-hidden="true" />
      <span className="taint-title">
        <span className="mono">{formatHm(link.at)}</span> · <b>{deny ? t.deniedTitle : t.heldTitle(kindWord(link.toolKind))}</b>
      </span>
      <span className="sm">
        <RuleId rule={link.rule} /> · {t.kind(kindWord(link.toolKind))} · {after}
      </span>
    </li>
  );
}

function TaintCard({ s }: { readonly s: SessionDetail }) {
  const chain = s.taint;
  const state = chain === null ? null : chainState(chain);
  return (
    <section className="card col" aria-labelledby="om-taint" data-testid="taint-chain">
      <div className="row">
        <h2 className="h2" id="om-taint">
          {t.title}
        </h2>
        {state && (
          <Pill tone={state.tone} className="push">
            {state.text}
          </Pill>
        )}
      </div>
      {chain === null ? (
        <p className="sm">{t.off}</p>
      ) : chain.length === 0 ? (
        <p className="sm">{t.none}</p>
      ) : (
        <ol className="plain-list col taint-chain" aria-label={t.label}>
          {chain.map((l, i) => (
            <LinkStep key={i} link={l} />
          ))}
        </ol>
      )}
      <span className="sm faint">{t.foot}</span>
    </section>
  );
}

function FilesCard({ s }: { readonly s: SessionDetail }) {
  const f = d.files;
  const more = Math.max(0, s.files.written - s.files.hashes.length);
  return (
    <section className="card col" aria-labelledby="om-files">
      <div className="row">
        <h2 className="h2" id="om-files">
          {f.title}
        </h2>
        <Pill tone="grey" className="push">
          {f.tag}
        </Pill>
      </div>
      <span>
        <b>{formatCount(s.files.written)}</b> <span className="sm">{f.written}</span>
      </span>
      {s.files.hashes.length > 0 && (
        <ul className="plain-list col file-hashes" aria-label={f.label}>
          {s.files.hashes.map((h) => (
            <li key={h} className="mono small">
              {keyed('path', h)}
            </li>
          ))}
        </ul>
      )}
      <span className="sm">{more > 0 ? f.more(more) : f.namesOnly}</span>
    </section>
  );
}

function UsageCard({ s }: { readonly s: SessionDetail }) {
  const u = d.usage;
  const usage = s.usage;
  const reported = usage !== null && [usage.input, usage.output, usage.cached, usage.reasoning].some((x) => x !== null);
  return (
    <section className="card col" aria-labelledby="om-usage">
      <div className="row">
        <h2 className="h2" id="om-usage">
          {u.title}
        </h2>
        <Pill tone="grey" className="push">
          {common.optIn}
        </Pill>
      </div>
      {reported && usage ? (
        <dl className="usage-grid">
          {(['input', 'output', 'cached', 'reasoning'] as const).map((k) => (
            <div key={k} className="usage-cell">
              <dt className="sm">{u[k]}</dt>
              <dd className="usage-value">{usage[k] === null ? <span className="faint not-reported">{common.notReported}</span> : formatTokens(usage[k] ?? 0)}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className="sm">{u.notReported(s.session.agent)}</p>
      )}
    </section>
  );
}

function filterCalls(events: readonly Decision[], tab: Tab): readonly Decision[] {
  switch (tab) {
    case 'verdicts':
      return events.filter((e) => e.verdict !== 'allow');
    case 'files':
      return events.filter((e) => e.toolKind === 'fs.write');
    case 'approvals':
      return events.filter((e) => e.verdict === 'review');
    case 'mcp':
      return events.filter((e) => e.toolKind === 'mcp');
    default:
      return events;
  }
}

export default function SessionDetailPage() {
  const { sessionId = '' } = useParams();
  const { mode, capabilities, onAction, workspaceName } = useConsoleConfig();
  const q = useSession(sessionId);
  const now = useNow(30_000);
  const to = usePath();
  const [tab, setTab] = useState<Tab>('all');
  const crumb = (id: string | null) => (
    <nav className="row crumbs" aria-label={d.back}>
      <Link to={to('sessions')}>{d.back}</Link>
      <span aria-hidden="true">›</span>
      {id !== null && <span className="mono">{d.crumb(keyed('sess', id, 4))}</span>}
    </nav>
  );
  if (q.isError) {
    return (
      <div className="page page-tight">
        {crumb(null)}
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      </div>
    );
  }
  const s = q.data;
  if (!s) {
    return (
      <div className="page page-tight">
        {crumb(null)}
        <SkeletonBlock lines={3} />
        <SkeletonBlock lines={2} />
        <div className="grid-wide">
          <SkeletonBlock lines={8} />
          <SkeletonBlock lines={6} />
        </div>
      </div>
    );
  }
  const row = s.session;
  const v = row.verdicts;
  const model = modelOf(row);
  const calls = filterCalls(s.events, tab);
  const c = d.chart;
  return (
    <div className="page page-tight">
      <div className="col">
        {crumb(row.id)}
        <div className="page-top">
          <div className="col">
            <h1 className="h1 session-title" tabIndex={-1}>
              {d.heading(row.agent)}
              <span className="mono">{row.machine}</span>
            </h1>
            <p className="sub">
              {d.sub(formatCount(row.calls), formatCount(v.review), formatCount(v.deny))} · {s.fullText ? d.fullText : d.metadataOnly}
            </p>
          </div>
          {capabilities.cases && (
            <div className="row push">
              <Button variant="secondary" onClick={() => onAction({ type: 'open-case', from: { session: row.id } })}>
                {d.openCase}
              </Button>
            </div>
          )}
        </div>
      </div>
      <Tabs
        label={d.tabs}
        value={tab}
        onChange={setTab}
        choices={[
          { value: 'all', label: d.tab.all },
          { value: 'verdicts', label: d.tab.verdicts, count: <span className="pill grey xs">{formatCount(s.events.filter((e) => e.verdict !== 'allow').length)}</span> },
          { value: 'files', label: d.tab.files, count: <span className="pill grey xs">{formatCount(s.files.written)}</span> },
          { value: 'approvals', label: d.tab.approvals, count: <span className="pill grey xs">{formatCount(s.events.filter((e) => e.verdict === 'review').length)}</span> },
          { value: 'mcp', label: d.tab.mcp, count: <span className="pill grey xs">{formatCount(s.events.filter((e) => e.toolKind === 'mcp').length)}</span> },
        ]}
      />
      <section className="card session-meta" aria-label={d.heading(row.agent) + row.machine}>
        <dl className="kv-columns">
          <div>
            <dt>{d.person}</dt>
            <dd>{row.person}</dd>
          </div>
          <div>
            <dt>{d.machine}</dt>
            <dd>
              <Link className="mono" to={to(`machines/${encodeURIComponent(row.machine)}`)}>
                {row.machine}
              </Link>
              {s.os !== '' && ` · ${s.os}`}
            </dd>
          </div>
          <div>
            <dt>{d.agent}</dt>
            <dd>
              {`${row.agent} ${s.agentVersion}`.trim()} <span className="sm">· {common.protection[s.protection]}</span>
            </dd>
          </div>
          <div>
            <dt>{d.model}</dt>
            <dd>
              {model ?? common.notReported} <Pill tone="grey">{common.optIn}</Pill>
            </dd>
          </div>
          <div>
            <dt>{d.time}</dt>
            <dd>
              {row.live ? d.timeLive(formatHm(row.startedAt)) : d.timeRange(formatHm(row.startedAt), formatHm(row.lastCallAt))}
              <b>{formatHoursMinutes((row.live ? now : row.lastCallAt) - row.startedAt)}</b>
            </dd>
          </div>
          {mode === 'cloud' && workspaceName !== null && (
            <div>
              <dt>{d.workspace}</dt>
              <dd>{workspaceName}</dd>
            </div>
          )}
          <div>
            <dt>{d.repository}</dt>
            <dd>
              {s.repository === null ? (
                <span className="faint">{d.noRepository}</span>
              ) : s.repository.name !== null ? (
                <span className="mono">{s.repository.name}</span>
              ) : (
                <>
                  <span className="mono">{keyed('repo', s.repository.hash)}</span> <span className="sm">{d.repoHashOnly}</span>
                </>
              )}
            </dd>
          </div>
        </dl>
      </section>
      <div className="grid-detail">
        <div className="col">
          <Card
            title={c.title}
            aside={
              <span className="legend" aria-hidden="true">
                <span>
                  <span className="key" />
                  {c.allow(formatCount(v.allow + v.defer))}
                </span>
                <span>
                  <span className="key warn" />
                  {c.review(formatCount(v.review))}
                </span>
                <span>
                  <span className="key bad" />
                  {c.deny(formatCount(v.deny))}
                </span>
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
          </Card>
          <section className="card card-flush" aria-labelledby="om-calls">
            <div className="row card-bar">
              <h2 className="h2" id="om-calls">
                {d.calls}
              </h2>
              <span className="row push">
                <span className="sm">{d.fullTextLabel}</span>
                <Pill tone={s.fullText ? 'info' : 'grey'}>{s.fullText ? d.fullTextOn(row.machine) : d.fullTextOff(row.machine)}</Pill>
              </span>
            </div>
            <DataTable<Decision>
              caption={d.callsCaption}
              rows={calls}
              rowKey={(e) => e.id}
              empty={d.noCalls}
              columns={[
                { key: 'time', header: d.col.time, className: 'mono', cell: (e) => formatClock(e.at) },
                { key: 'verdict', header: d.col.verdict, cell: (e) => <VerdictPill verdict={e.verdict} /> },
                {
                  key: 'rule',
                  header: d.col.rule,
                  cell: (e) => (
                    <span className="col">
                      {e.rules.map((r) => (
                        <RuleTag key={r}>{r}</RuleTag>
                      ))}
                    </span>
                  ),
                },
                { key: 'call', header: d.col.call, className: 'mono clip', cell: (e) => callLabel(e.call, e.toolKind) },
                {
                  key: 'why',
                  header: d.col.why,
                  className: 'sm',
                  cell: (e) => (
                    <span className="col">
                      <span>{e.why ?? common.none}</span>
                      {e.shadow?.map((x) => (
                        <span key={x.rule} className="small faint">
                          {d.shadow(x.rule, common.verdictWord[x.would])}
                        </span>
                      ))}
                    </span>
                  ),
                },
              ]}
            />
          </section>
        </div>
        <div className="col">
          <TaintCard s={s} />
          <FilesCard s={s} />
          <UsageCard s={s} />
        </div>
      </div>
    </div>
  );
}
