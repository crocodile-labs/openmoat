// A session's Overview (board 88): the open findings its calls count in, its calls by tool
// kind with the held and denied ones, how it got stricter (rule ids and kinds only, never a
// path, host or text), and its verdicts over time.

import { Link } from 'react-router';
import { ACTIVITY_GROUPS, activityOf } from '../../data/filters';
import type { SessionDetail, TaintLink } from '../../data/types';
import { useProduct } from '../../brand';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatCount, formatHm, percent } from '../../lib/format';
import { isRuleId } from '../../lib/ids';
import { ruleTitle } from '../../lib/rules';
import { common } from '../../messages';
import { m } from './messages';

const d = m.detail;
/** The tool kinds the Overview's tiles count, in the board's order (Other is left out). */
const TILE_GROUPS = ACTIVITY_GROUPS.filter((g) => g !== 'other');

function Findings({ s }: { readonly s: SessionDetail }) {
  const to = usePath();
  const list = s.findings ?? [];
  if (list.length === 0) return null;
  const f = d.findings;
  return (
    <section className="ss-cd ss-cd-bad" aria-labelledby="ss-findings">
      <h2 id="ss-findings" className="ss-cdh">
        {f.title}
        <span>{f.open(formatCount(list.length))}</span>
      </h2>
      {list.map((x) => (
        <Link key={x.id} className="ss-fl ss-flink" to={to(`findings/${encodeURIComponent(x.id)}`)}>
          <span className={`ss-sev ${x.severity}`}>
            <i aria-hidden="true" />
            {f.severity[x.severity]}
          </span>
          <b>{ruleTitle(x.ruleId) ?? x.ruleId}</b>
          <span className="mono ss-meta">{x.ruleId}</span>
          <span className="ss-go">{f.view}</span>
        </Link>
      ))}
    </section>
  );
}

function Tiles({ s }: { readonly s: SessionDetail }) {
  const r = s.session;
  const groups = activityOf(r);
  const t = d.tiles;
  return (
    <dl className="ss-kp ss-kp-8" aria-label={d.tilesLabel}>
      <div>
        <dt>{t.calls}</dt>
        <dd>{formatCount(r.calls)}</dd>
      </div>
      {TILE_GROUPS.map((g) => (
        <div key={g}>
          <dt>{m.activity[g]}</dt>
          <dd>{groups === null ? common.none : formatCount(groups[g])}</dd>
        </div>
      ))}
      <div>
        <dt>{t.held}</dt>
        <dd>{formatCount(r.verdicts.review)}</dd>
      </div>
      <div>
        <dt>{t.denied}</dt>
        <dd>{formatCount(r.verdicts.deny)}</dd>
        <dd className="ss-kpem">{t.neverRan}</dd>
      </div>
    </dl>
  );
}

/** One step of the chain: its kind or verdict, its rule id and time. Nothing from the call itself. */
function Step({ link, n }: { readonly link: TaintLink; readonly n: number }) {
  // A rule id and a kind from the protocol's closed lists only: anything else a host put
  // there (a path, a host) is not shown.
  const rule = isRuleId(link.rule) ? link.rule : common.ruleHidden;
  const what = link.link === 'source' ? (Object.hasOwn(common.taintKind, link.taint) ? common.taintKind[link.taint] : common.none) : m.detail.calls.verdicts[link.verdict];
  return (
    <li className={link.link === 'stricter' && link.verdict === 'deny' ? 'bad' : undefined}>
      <b>
        {formatCount(n)} · {what}
      </b>
      <span>
        {formatHm(link.at)} · {common.toolKind[link.toolKind]} · <span className="mono">{rule}</span>
      </span>
    </li>
  );
}

function Taint({ s }: { readonly s: SessionDetail }) {
  const p = useProduct();
  const { mode } = useConsoleConfig();
  const t = d.taint;
  return (
    <section className="ss-cd" aria-labelledby="ss-taint">
      <h2 id="ss-taint" className="ss-cdh">
        {t.title}
        <span>{t.aside}</span>
      </h2>
      {s.taint === null || s.taint.length === 0 ? (
        <p className="ss-cdfoot ss-pad">{s.taint !== null ? t.clean : mode === 'local' ? t.notLocal(p) : t.notShared}</p>
      ) : (
        <ol className="ss-esc" aria-label={t.title}>
          {s.taint.map((l, i) => (
            <Step key={`${String(l.at)}-${String(i)}`} link={l} n={i + 1} />
          ))}
        </ol>
      )}
    </section>
  );
}

/** The session's verdicts in equal stretches of its time: allowed under held under denied. */
function Chart({ s }: { readonly s: SessionDetail }) {
  const c = d.chart;
  const v = s.session.verdicts;
  const allowed = formatCount(v.allow + v.defer);
  const top = Math.max(1, ...s.timeline.map((b) => b.allow + b.review + b.deny));
  const first = s.timeline[0];
  const middle = s.timeline[Math.floor(s.timeline.length / 2)];
  const last = s.timeline[s.timeline.length - 1];
  const height = (n: number) => (el: HTMLElement | null) => el?.style.setProperty('height', `${percent(n, top)}%`);
  return (
    <section className="ss-cd" aria-labelledby="ss-chart">
      <h2 id="ss-chart" className="ss-cdh">
        {c.title}
        <span className="ss-legend">
          <span className="ss-pv allow">
            <i aria-hidden="true" />
            {c.allowed(allowed)}
          </span>
          <span className="ss-pv review">
            <i aria-hidden="true" />
            {c.held(formatCount(v.review))}
          </span>
          <span className="ss-pv deny">
            <i aria-hidden="true" />
            {c.denied(formatCount(v.deny))}
          </span>
        </span>
      </h2>
      <div className="ss-chart" role="img" aria-label={c.label(allowed, formatCount(v.review), formatCount(v.deny))}>
        {s.timeline.map((b) => (
          <div key={b.start} title={c.bucket(formatHm(b.start), formatCount(b.allow), formatCount(b.review), formatCount(b.deny))}>
            <i className="allow" ref={height(b.allow)} />
            <i className="review" ref={height(b.review)} />
            <i className="deny" ref={height(b.deny)} />
          </div>
        ))}
      </div>
      {first !== undefined && middle !== undefined && last !== undefined && (
        <div className="ss-axis" aria-hidden="true">
          <span>{formatHm(first.start)}</span>
          <span>{formatHm(middle.start)}</span>
          <span>{formatHm(last.start)}</span>
        </div>
      )}
    </section>
  );
}

export function SessionOverview({ s }: { readonly s: SessionDetail }) {
  return (
    <>
      <Findings s={s} />
      <Tiles s={s} />
      <Taint s={s} />
      <Chart s={s} />
    </>
  );
}
