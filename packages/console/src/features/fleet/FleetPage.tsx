// Fleet health (F-5-13; local: this machine): unprotected agents, a hook that can fail
// open, outdated, silent and drifted machines, each with its real fix command, run on the
// machine. Groups and "E-mail fixes" are Cloud's.

import { useState } from 'react';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { Callout, CmdInline, LoadingRows, QuietAction, RowsCard, StateBlock, TopBarActions } from '../../components/Parts';
import { ErrorState } from '../../components/States';
import { useFleet } from '../../data/hooks';
import type { FleetIssue, FleetIssueKind } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { formatDayTime } from '../../lib/format';
import { common } from '../../messages';
import { m } from './messages';

const SHOWN = 4;

function detail(i: FleetIssue, p: string): string {
  if (i.kind === 'unprotected') return m.issue.unprotected(p);
  if (i.kind === 'outdated') return m.issue.outdated(i.latest ?? '');
  if (i.kind === 'silent') return m.issue.silent(i.since === undefined ? common.none : formatDayTime(i.since));
  return m.issue[i.kind];
}

function Issue({ issue }: { readonly issue: FleetIssue }) {
  const p = useProduct();
  const targets = issue.targets.map((t) => (t.agent === null ? t.machine : `${t.machine} · ${t.agent}`));
  return (
    <li className="issue">
      <span className="num issue-count">{issue.targets.length}</span>
      <span className="row-main g4">
        <span className="strong">{common.fleetIssue[issue.kind]}</span>
        <span className="meta">{detail(issue, p)}</span>
        <span className="row g6 wrap">
          {targets.slice(0, SHOWN).map((t) => (
            <span key={t} className="pill line">
              {t}
            </span>
          ))}
          {targets.length > SHOWN && <span className="pill line">{m.more(targets.length - SHOWN)}</span>}
        </span>
      </span>
      <span className="row-end fix-col">
        {m.fixes[issue.kind].map((c) => (
          <CmdInline key={c} command={c} />
        ))}
      </span>
    </li>
  );
}

export default function FleetPage() {
  const { mode, onAction } = useConsoleConfig();
  const to = usePath();
  const q = useFleet();
  const [emailed, setEmailed] = useState<number | null>(null);
  const f = q.data;
  const cloud = mode === 'cloud';
  const fix = f ? new Set(f.issues.flatMap((i) => i.targets.map((t) => t.machine))).size : 0;
  const people = fix;
  return (
    <div className="page">
      {cloud && (
        <TopBarActions>
          <QuietAction icon="shield" to={to('connect')}>
            {m.protect}
          </QuietAction>
        </TopBarActions>
      )}
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{f ? (cloud ? m.sub(f.machines, fix) : m.subLocal(fix)) : <span className="skel short" />}</p>
        </div>
        {cloud && f && f.issues.length > 0 && (
          <Button
            onClick={() => {
              onAction({ type: 'email-fixes', issues: f.issues.map((i): FleetIssueKind => i.kind) });
              setEmailed(people);
            }}
          >
            {m.emailFixes}
          </Button>
        )}
      </div>
      {emailed !== null && (
        <Callout tone="allow" role="status">
          {m.emailed(emailed)}
        </Callout>
      )}
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !f ? (
        <div className="card flush">
          <LoadingRows rows={5} />
        </div>
      ) : (
        <>
          {f.groups.length > 0 && (
            <div className="cards4">
              {f.groups.map((g) => {
                const issues = (Object.entries(g.issues) as [FleetIssueKind, number][]).filter(([, n]) => n > 0).map(([k, n]) => m.groupIssue[k](n));
                return (
                  <section key={g.name} className="card" aria-label={m.groupScore(g.name, g.score)}>
                    <div className="row">
                      <span className="strong grow">{g.name}</span>
                      <b className="big-num">
                        {g.score}
                      </b>
                      <span className="meta">{m.of100}</span>
                    </div>
                    <span className="meta">{m.groupLine(g.machines, issues.length === 0 ? m.healthy : issues.join(' · '))}</span>
                  </section>
                );
              })}
            </div>
          )}
          {f.issues.length === 0 ? (
            <div className="card flush">
              <StateBlock icon="check" tone="allow" title={m.empty.title} body={m.empty.body(f.machines)} />
            </div>
          ) : (
            <RowsCard label={m.issuesLabel}>
              {f.issues.map((i) => (
                <Issue key={i.kind} issue={i} />
              ))}
            </RowsCard>
          )}
          <p className="meta m0">
            {m.foot}
          </p>
        </>
      )}
    </div>
  );
}
