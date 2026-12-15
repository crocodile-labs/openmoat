// The workspace's home (boards 5, 5b, 23g, 23l): what is left to set up, then the
// person's own machine. Once every step is done, "Setup is complete." until dismissed,
// the recent activity, the machine and the team in numbers. Every step's state comes from
// the service (`ConsoleData.overview`); nothing is ticked by a click here.

import { useState, type ReactNode } from 'react';
import { Link } from 'react-router';
import { Button } from '../../components/Button';
import { CmdText } from '../../components/Parts';
import { Pill, VerdictPill } from '../../components/Pill';
import { ErrorState, SkeletonBlock } from '../../components/States';
import type { Decision, Overview, OverviewMachine, OverviewSetup } from '../../data/types';
import { useOverview, useRecentDecisions } from '../../data/hooks';
import { hostHref, useCan, useConsoleConfig, useNow, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { useDismissed } from '../../lib/dismissals';
import { formatAgo, formatWhen } from '../../lib/format';
import { INBOX_PATH } from '../../shell/nav';
import { Icon } from '../../shell/icons';
import { m } from './messages';

/** How many decisions "Recent activity" lists. */
const RECENT_ACTIVITY = 5;
/** Under a minute since a machine connected reads "just now". */
const JUST_NOW_MS = 60_000;

interface Step {
  readonly id: 'connect' | 'policy' | 'invite';
  readonly title: string;
  readonly meta: ReactNode;
  readonly done: boolean;
  /** What sits at the row's end: its action, or "Done". */
  readonly end: ReactNode;
}

/**
 * A change the step or section offers: its link, or, while the workspace takes no changes,
 * the same control off with the reason (OffReason).
 */
function ChangeLink({ to, className = 'btn2', children }: { readonly to: string; readonly className?: string; readonly children: ReactNode }) {
  const { readOnly } = useConsoleConfig();
  if (readOnly !== null) {
    return (
      <Button variant="secondary" className={className === 'btn2' ? undefined : className} disabled reason={readOnly}>
        {children}
      </Button>
    );
  }
  return (
    <Link className={className} to={to}>
      {children}
    </Link>
  );
}

/** Words around a command, the command drawn as one piece. */
function WithCommand({ before, command, after }: { readonly before: string; readonly command: string; readonly after: string }) {
  return (
    <>
      {before}
      <CmdText>{command}</CmdText>
      {after}
    </>
  );
}

/** The setup's steps for who the person is; none where there is nothing to set up. */
function useSteps(setup: OverviewSetup | null): readonly Step[] {
  const { capabilities, links, workspaceName } = useConsoleConfig();
  const to = usePath();
  const can = useCan();
  const s = m.setup;
  if (setup === null) return [];
  const approves = capabilities.machineApprovals && can('machines.manage');
  const doneMark = <span className="overview-done">{s.done}</span>;
  const connect: Step = {
    id: 'connect',
    title: s.connect,
    meta:
      setup.connected !== null ? (
        s.connected(setup.connected)
      ) : setup.pending !== null ? (
        approves ? (
          <>
            {s.pendingYours.before(setup.pending)}
            <Link to={to('machine-approvals')}>{s.pendingYours.link}</Link>
            {s.pendingYours.after}
          </>
        ) : (
          s.pending(setup.pending)
        )
      ) : (
        <WithCommand before={s.connectMeta.before} command={s.connectMeta.command} after={s.connectMeta.after(workspaceName)} />
      ),
    done: setup.connected !== null,
    end:
      setup.connected !== null ? (
        doneMark
      ) : (
        <ChangeLink to={to('connect')}>{s.connectButton}</ChangeLink>
      ),
  };
  switch (setup.kind) {
    case 'member':
      return [connect];
    case 'owner': {
      const invite = hostHref(links.invite);
      return [
        connect,
        {
          id: 'policy',
          title: s.policy,
          meta: <WithCommand before={s.policyMeta.before} command={s.policyMeta.command} after={s.policyMeta.after} />,
          done: setup.policyApplied,
          end: (
            <Link className="btn2" to={to('policies')}>
              {s.viewPolicy}
            </Link>
          ),
        },
        {
          id: 'invite',
          title: s.invite,
          meta: s.inviteMeta,
          done: setup.invited,
          end: setup.invited
            ? doneMark
            : invite !== null && <ChangeLink to={invite}>{s.inviteButton}</ChangeLink>,
        },
      ];
    }
  }
}

/** The section's head: its title, and a link or a count at the right. */
function SectionHead({ id, title, aside }: { readonly id: string; readonly title: string; readonly aside?: ReactNode }) {
  return (
    <div className="overview-section-head">
      <h2 id={id} className="overview-section-title">
        {title}
      </h2>
      {aside}
    </div>
  );
}

function SetupSection({ steps }: { readonly steps: readonly Step[] }) {
  const done = steps.filter((x) => x.done).length;
  return (
    <section className="overview-section overview-setup" aria-labelledby="overview-setup">
      <SectionHead id="overview-setup" title={m.setup.title} aside={<span className="overview-aside">{m.setup.progress(done, steps.length)}</span>} />
      <ol className="overview-steps">
        {steps.map((step) => (
          <li key={step.id} className={cx('overview-step', step.done && 'done')}>
            <span className="overview-mark" aria-hidden="true">
              {step.done && <Icon name="check" size={12} strokeWidth={3} />}
            </span>
            <span className="overview-row-main">
              <span className="overview-row-title">{step.title}</span>
              <span className="overview-row-sub">{step.meta}</span>
            </span>
            {step.end}
          </li>
        ))}
      </ol>
    </section>
  );
}

function SetupComplete({ onDismiss }: { readonly onDismiss: () => void }) {
  return (
    <div className="overview-complete" role="status">
      <span className="overview-mark" aria-hidden="true">
        <Icon name="check" size={12} strokeWidth={3} />
      </span>
      <span className="grow">{m.setup.complete}</span>
      <button type="button" className="btn2" onClick={onDismiss}>
        {m.setup.dismiss}
      </button>
    </div>
  );
}

function ActivityRow({ decision, now }: { readonly decision: Decision; readonly now: number }) {
  return (
    <li className="overview-row">
      <span className="overview-row-main">
        <span className="overview-row-title">{m.activity.who(decision.agent, decision.machine)}</span>
        <span className="overview-row-sub">{formatWhen(decision.at, now)}</span>
      </span>
      <VerdictPill verdict={decision.verdict} />
    </li>
  );
}

function ActivitySection({ items, now }: { readonly items: readonly Decision[]; readonly now: number }) {
  const to = usePath();
  return (
    <section className="overview-section" aria-labelledby="overview-activity">
      <SectionHead
        id="overview-activity"
        title={m.activity.title}
        aside={
          <Link className="overview-link" to={to(INBOX_PATH)}>
            {m.activity.openInbox}
          </Link>
        }
      />
      {items.length === 0 ? (
        <p className="overview-row overview-none">{m.activity.none}</p>
      ) : (
        <ul className="overview-list">
          {items.map((d) => (
            <ActivityRow key={d.id} decision={d} now={now} />
          ))}
        </ul>
      )}
    </section>
  );
}

function MachineSection({ machine, now }: { readonly machine: OverviewMachine; readonly now: number }) {
  const { mode } = useConsoleConfig();
  const to = usePath();
  const when = machine.connectedAt === null ? null : now - machine.connectedAt < JUST_NOW_MS ? m.machine.justNow : formatAgo(machine.connectedAt, now);
  return (
    <section className="overview-section" aria-labelledby="overview-machine">
      <SectionHead
        id="overview-machine"
        title={m.machine.title}
        aside={
          mode === 'cloud' && (
            <ChangeLink className="overview-link" to={to('connect')}>
              {m.machine.add}
            </ChangeLink>
          )
        }
      />
      <div className="overview-row">
        <Icon name="laptop" size={18} strokeWidth={1.75} />
        <span className="overview-row-main">
          <span className="overview-row-title">{machine.name}</span>
          <span className="overview-row-sub">{when === null ? machine.os : m.machine.connected(machine.os, when)}</span>
        </span>
        {machine.online ? (
          <Pill tone="ok">
            <span className="dot" />
            {m.machine.online}
          </Pill>
        ) : (
          <Pill tone="grey">
            <span className="dot" />
            {m.machine.offline}
          </Pill>
        )}
      </div>
    </section>
  );
}

function TeamSection({ team }: { readonly team: NonNullable<Overview['team']> }) {
  const to = usePath();
  return (
    <section className="overview-section" aria-labelledby="overview-team">
      <SectionHead
        id="overview-team"
        title={m.team.title}
        aside={
          <Link className="overview-link" to={to('members')}>
            {m.team.view}
          </Link>
        }
      />
      <div className="overview-row">
        <span className="overview-row-main">
          <span className="overview-row-title">{m.team.members(team.members)}</span>
          {team.invitations > 0 && <span className="overview-row-sub">{m.team.invitations(team.invitations)}</span>}
        </span>
      </div>
    </section>
  );
}

/** The page once its data is in: the setup while a step is left, else the rest. */
function OverviewBody({ overview }: { readonly overview: Overview }) {
  const { mode } = useConsoleConfig();
  const now = useNow(JUST_NOW_MS / 4);
  const recent = useRecentDecisions(RECENT_ACTIVITY);
  const [dismissed, dismiss] = useDismissed('setup-complete');
  const [notSaved, setNotSaved] = useState(false);
  const steps = useSteps(overview.setup);
  const settingUp = steps.some((x) => !x.done);
  const items = recent.data?.items ?? [];
  const quiet = recent.isSuccess && items.length === 0;
  return (
    <>
      <div className="overview-head">
        <h1 className="h1">{m.title}</h1>
        {quiet && overview.machine !== null && <p className="sub">{m.noActivity(overview.machine.name)}</p>}
      </div>
      {settingUp ? (
        <SetupSection steps={steps} />
      ) : (
        <>
          {overview.setup !== null && !dismissed && <SetupComplete onDismiss={() => setNotSaved(!dismiss())} />}
          {notSaved && (
            <p className="overview-aside" role="status">
              {m.setup.dismissNotSaved}
            </p>
          )}
          {recent.isError ? <ErrorState error={recent.error} onRetry={() => void recent.refetch()} /> : recent.isPending ? <SkeletonBlock lines={2} /> : <ActivitySection items={items} now={now} />}
        </>
      )}
      {overview.machine !== null && <MachineSection machine={overview.machine} now={now} />}
      {!settingUp && mode === 'cloud' && overview.team !== null && <TeamSection team={overview.team} />}
    </>
  );
}

export default function OverviewPage() {
  const q = useOverview();
  return (
    <div className="page overview">
      {q.isError ? (
        <>
          <h1 className="h1">{m.title}</h1>
          <ErrorState error={q.error} onRetry={() => void q.refetch()} />
        </>
      ) : q.data === undefined ? (
        <>
          <h1 className="h1">{m.title}</h1>
          <SkeletonBlock lines={6} />
        </>
      ) : (
        <OverviewBody overview={q.data} />
      )}
    </div>
  );
}
