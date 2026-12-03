// "Get set up" (Console-Overview, Console-EmptyMachines, Console-Overview-Personal):
// five steps, the first one not done marked as the current step.

import { Link } from 'react-router';
import type { ReactNode } from 'react';
import { Progress } from '../../components/charts/Progress';
import { ToBuild } from '../../components/Pill';
import { common } from '../../messages';
import type { SetupState } from '../../data/types';
import { useConsoleConfig, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatCount, formatDay, formatDayTime, formatHm } from '../../lib/format';
import { m } from './messages';

interface Step {
  readonly key: string;
  readonly name: string;
  readonly done: boolean;
  readonly optional: boolean;
  readonly act: ReactNode;
}

const s = m.setup;

export function SetupCard({ setup, personal, now, onHide }: { readonly setup: SetupState; readonly personal: boolean; readonly now: number; readonly onHide: () => void }) {
  const { mode, capabilities } = useConsoleConfig();
  const to = usePath();
  const sameDay = (t: number): boolean => formatDay(t) === formatDay(now);
  const installed = setup.machines > 0 || setup.installedOn !== null;
  const inviteLink = mode === 'cloud' ? <Link to={to('members')}>{s.inviteLink}</Link> : null;
  const slackIsNext = installed && setup.firstMachine !== null && setup.firstDecisionAt !== null && (setup.joined ?? 0) > 0;
  const steps: Step[] = [
    {
      key: 'install',
      name: s.install,
      done: installed,
      optional: false,
      act: personal ? setup.installedOn : setup.machines > 0 ? s.machines(formatCount(setup.machines)) : setup.installedOn !== null ? s.doneOn(setup.installedOn) : null,
    },
    {
      key: 'connect',
      name: s.connect,
      done: setup.firstMachine !== null,
      optional: false,
      act: setup.firstMachine ? s.connectedOn(setup.firstMachine.name, sameDay(setup.firstMachine.at) ? s.today : formatDay(setup.firstMachine.at)) : s.copyCommand,
    },
    {
      key: 'first',
      name: s.first,
      done: setup.firstDecisionAt !== null,
      optional: false,
      act: setup.firstDecisionAt !== null ? (sameDay(setup.firstDecisionAt) ? `${s.today} ${formatHm(setup.firstDecisionAt)}` : formatDayTime(setup.firstDecisionAt)) : s.afterStep(2),
    },
    {
      key: 'invite',
      name: personal ? s.invitePersonal : s.invite,
      done: (setup.joined ?? 0) > 0,
      optional: true,
      act: personal ? s.optional : (setup.joined ?? 0) > 0 ? s.joined(formatCount(setup.joined ?? 0)) : inviteLink,
    },
    {
      key: 'slack',
      name: personal ? s.slackPersonal : s.slack,
      done: setup.slackConnected,
      optional: true,
      act: personal ? s.forTeams : slackIsNext || capabilities.slack ? s.connectSlack : common.toBuild,
    },
  ];
  const required = steps.filter((x) => !x.optional);
  const counted = personal ? required : steps;
  const done = counted.filter((x) => x.done).length;
  const currentIndex = personal ? -1 : steps.findIndex((x) => !x.done);
  const progress = personal ? s.progressPersonal(done, counted.length, steps.length - required.length) : s.progress(done, counted.length);
  const allRequiredDone = required.every((x) => x.done);

  return (
    <section className="card setup-card" aria-labelledby="om-getset">
      <div className="col setup-summary">
        <h2 className="h2" id="om-getset">
          {s.title}
        </h2>
        <span className="sm">{progress}</span>
        <Progress value={done} max={counted.length} label={progress} />
      </div>
      <ol className="setup-steps">
        {steps.map((step, i) => {
          const current = i === currentIndex && (allRequiredDone || !step.optional);
          return (
            <li key={step.key} className={cx('setup-step', step.done && 'done', personal && step.optional && 'optional')} aria-current={current ? 'step' : undefined}>
              <span className="mark" aria-hidden="true">
                {step.done ? '✓' : i + 1}
              </span>
              <span className="text">
                <span className="name">{step.name}</span>
                <span className="act">{step.act}</span>
              </span>
            </li>
          );
        })}
      </ol>
      {!personal && allRequiredDone && !setup.slackConnected && (
        <div className="col setup-aside">
          {!capabilities.slack && <ToBuild>{s.slackToBuild}</ToBuild>}
          <button type="button" className="link-button" onClick={onHide}>
            {s.hide}
          </button>
        </div>
      )}
    </section>
  );
}
