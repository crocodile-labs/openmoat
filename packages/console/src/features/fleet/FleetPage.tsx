// Fleet health (Fleet-Health): what is wrong with which machines, each problem with the
// one command on the machine that fixes it. Only real commands: `openmoat doctor` (it
// lists every fix), `openmoat doctor --accept`, `openmoat status` and
// `brew upgrade openmoat`. The console never runs anything on a machine.

import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { ScoreMeter } from '../../components/charts/Meters';
import { CommandBox } from '../../components/CommandBox';
import { PageHeader } from '../../components/PageHeader';
import { Pill } from '../../components/Pill';
import type { Tone } from '../../components/Pill';
import { EmptyState, ErrorState, SkeletonBlock } from '../../components/States';
import { useFleet } from '../../data/hooks';
import type { FleetGroup, FleetIssue, FleetIssueKind } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { FIX_COMMAND } from '../../lib/ids';
import { formatCount, formatDay } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const ICON: Record<FleetIssueKind, { d: string; tone: Tone }> = {
  unprotected: { d: 'M12 4l9 16H3zM12 10v4M12 17v.5', tone: 'bad' },
  'not-trusted': { d: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4', tone: 'warn' },
  drift: { d: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z', tone: 'warn' },
  outdated: { d: 'M12 19V5M5 12l7-7 7 7', tone: 'info' },
  silent: { d: 'M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z', tone: 'grey' },
};

/** How many targets an issue card lists before "+N more". */
const SHOWN = 4;

function issueDetail(i: FleetIssue): string {
  switch (i.kind) {
    case 'outdated':
      return m.issue.outdated(i.latest ?? '');
    case 'silent':
      return m.issue.silent(i.since === undefined ? common.none : formatDay(i.since));
    default:
      return m.issue[i.kind];
  }
}

function GroupCard({ g }: { readonly g: FleetGroup }) {
  const to = usePath();
  const issues = (Object.entries(g.issues) as [FleetIssueKind, number][]).filter(([, n]) => n > 0);
  return (
    <section className="card col group-card" aria-label={g.name}>
      <div className="row">
        <Link className="strong" to={to('groups')}>
          {g.name}
        </Link>
        <Pill tone="grey">{m.group}</Pill>
        <span className="sm push">{m.groupMachines(g.machines)}</span>
      </div>
      <div className="row group-score">
        <span className="group-value">{g.score}</span>
        <span className="sm">{m.of100}</span>
      </div>
      <ScoreMeter value={g.score} label={m.groupScore(g.name, g.score)} />
      <span className="sm">{issues.length === 0 ? m.healthy : issues.map(([k, n]) => m.groupIssue[k](n)).join(' · ')}</span>
    </section>
  );
}

function IssueCard({ issue }: { readonly issue: FleetIssue }) {
  const to = usePath();
  const icon = ICON[issue.kind];
  const title = common.fleetIssue[issue.kind];
  const command = FIX_COMMAND[issue.kind];
  const shown = issue.targets.slice(0, SHOWN);
  return (
    <section className="card col issue-card" aria-label={title}>
      <div className="row">
        <span className={cx('inbox-icon', icon.tone)} aria-hidden="true">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
            <path d={icon.d} />
          </svg>
        </span>
        <span className="inbox-count">{formatCount(issue.targets.length)}</span>
        <div className="col">
          <span className="inbox-title">{title}</span>
          <span className="sm">{issueDetail(issue)}</span>
        </div>
      </div>
      <div className="row target-list">
        {shown.map((t) => (
          <Link key={`${t.machine}/${t.agent ?? ''}`} className="mono target" to={to(t.agent === null ? `machines/${encodeURIComponent(t.machine)}` : 'agents')}>
            {t.agent === null ? t.machine : `${t.machine} · ${t.agent}`}
          </Link>
        ))}
        {issue.targets.length > SHOWN && <span className="sm">{m.more(issue.targets.length - SHOWN)}</span>}
      </div>
      <CommandBox lines={[{ command }]} label={m.fixLabel(title)} />
    </section>
  );
}

export default function FleetPage() {
  const { mode, onAction } = useConsoleConfig();
  const q = useFleet();
  const to = usePath();
  const f = q.data;
  const needFix = f ? new Set(f.issues.flatMap((i) => i.targets.map((t) => t.machine))).size : 0;
  return (
    <div className="page">
      <PageHeader
        title={m.title}
        help={{ topic: m.help, href: 'https://openmoat.dev/docs/' }}
        sub={f ? (mode === 'local' ? m.subOne(formatCount(needFix)) : m.sub(formatCount(f.machines), formatCount(needFix))) : <span className="skel short" />}
        actions={
          mode === 'cloud' ? (
            <>
              <Link className="btn2" to={to('connect')}>
                {m.protect}
              </Link>
              {f && f.issues.length > 0 && (
                <Button onClick={() => onAction({ type: 'email-fixes', issues: f.issues.map((i) => i.kind) })} title={m.emailed}>
                  {m.emailFixes}
                </Button>
              )}
            </>
          ) : undefined
        }
      />
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.isPending && (
        <>
          <div className="grid4">
            {Array.from({ length: 4 }, (_, i) => (
              <SkeletonBlock key={i} lines={3} />
            ))}
          </div>
          <div className="grid2">
            <SkeletonBlock lines={4} />
            <SkeletonBlock lines={4} />
          </div>
        </>
      )}
      {f && (
        <>
          {f.groups.length > 0 && (
            <div className="grid4">
              {f.groups.map((g) => (
                <GroupCard key={g.name} g={g} />
              ))}
            </div>
          )}
          {f.issues.length === 0 ? (
            <section className="card">
              <EmptyState icon="shield" tone="ok" title={m.empty.title} body={m.empty.body} />
            </section>
          ) : (
            <div className="grid2" role="list" aria-label={m.issuesLabel}>
              {f.issues.map((i) => (
                <div key={i.kind} role="listitem">
                  <IssueCard issue={i} />
                </div>
              ))}
            </div>
          )}
          <p className="sm">{m.foot}</p>
        </>
      )}
    </div>
  );
}
