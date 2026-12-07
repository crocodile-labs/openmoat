// "Get set up" (F-3-2, F-3-3, and on the Inbox until set-up is done): the steps as a list
// in a card, each with its number (a tick once done), what it is and its one action.
// Install, connect a machine and the first decision are required; inviting is optional
// (and counted apart in a Personal workspace, where it makes the workspace a team).

import { Link } from 'react-router';
import type { ReactNode } from 'react';
import { CopyButton, Panel } from '../../components/Parts';
import type { SetupState } from '../../data/types';
import { hostHref, useConsoleConfig, usePath } from '../../lib/config';
import { cx } from '../../lib/cx';
import { formatCount, formatDay, formatDayTime, formatHm } from '../../lib/format';
import { m } from './messages';

interface Step {
  readonly key: string;
  readonly name: string;
  readonly done: boolean;
  readonly optional: boolean;
  readonly meta: ReactNode;
  readonly act?: ReactNode;
}

const s = m.setup;

/**
 * "brew install, then openmoat init": each command one unbreakable piece, in the line's
 * own font as the boards draw it (F-3-2), so a narrow card never splits "--accept".
 */
function TwoCommands({ cmds }: { readonly cmds: { readonly first: string; readonly then: string; readonly second: string } }) {
  return (
    <>
      <span className="nowrap">{cmds.first}</span>
      {cmds.then}
      <span className="nowrap">{cmds.second}</span>
    </>
  );
}

export function SetupCard({ setup, personal, now, enrol }: { readonly setup: SetupState; readonly personal: boolean; readonly now: number; readonly enrol: string | null }) {
  const { mode, links } = useConsoleConfig();
  const to = usePath();
  const sameDay = (t: number): boolean => formatDay(t) === formatDay(now);
  const installed = setup.machines > 0 || setup.installedOn !== null;
  const invite = mode === 'cloud' ? (hostHref(links.invite) ?? (personal ? null : to('members'))) : null;
  const joined = setup.joined ?? 0;
  const steps: Step[] = [
    {
      key: 'install',
      name: s.install,
      done: installed,
      optional: false,
      meta: setup.machines > 0 ? s.machines(formatCount(setup.machines)) : setup.installedOn !== null ? s.doneOn(setup.installedOn) : <TwoCommands cmds={s.installMeta} />,
      ...(installed ? {} : { act: <CopyButton command={m.noMachines.install} label={s.copy} /> }),
    },
    {
      key: 'connect',
      name: s.connect,
      done: setup.firstMachine !== null,
      optional: false,
      meta: setup.firstMachine ? s.connectedOn(setup.firstMachine.name, sameDay(setup.firstMachine.at) ? s.today : formatDay(setup.firstMachine.at)) : <TwoCommands cmds={s.connectMeta} />,
      ...(setup.firstMachine === null && enrol !== null ? { act: <CopyButton command={enrol} label={s.copyCommand} /> } : {}),
    },
    {
      key: 'first',
      name: s.first,
      done: setup.firstDecisionAt !== null,
      optional: false,
      meta: setup.firstDecisionAt !== null ? (sameDay(setup.firstDecisionAt) ? `${s.today} ${formatHm(setup.firstDecisionAt)}` : formatDayTime(setup.firstDecisionAt)) : s.afterStep(2),
    },
    {
      key: 'invite',
      name: personal ? s.invitePersonal : s.invite,
      done: joined > 0,
      optional: true,
      meta: joined > 0 ? s.joined(formatCount(joined)) : s.optional,
      ...(joined === 0 && invite !== null ? { act: <Link to={invite}>{s.inviteLink}</Link> } : {}),
    },
  ];
  // A team counts every step; a Personal workspace counts the required ones and names the optional one apart.
  const counted = personal ? steps.filter((x) => !x.optional) : steps;
  const done = counted.filter((x) => x.done).length;
  const progress = personal ? s.progressPersonal(done, counted.length, steps.length - counted.length) : s.progress(done, counted.length);
  const current = steps.findIndex((x) => !x.done && !x.optional);

  return (
    <Panel title={s.title} aside={<span className="meta">{progress}</span>} flush>
      <ol className="setup-list">
        {steps.map((step, i) => (
          <li key={step.key} className={cx(step.done && 'done')} aria-current={i === current ? 'step' : undefined}>
            <span className="setup-mark" aria-hidden="true">
              {step.done ? '✓' : i + 1}
            </span>
            <span className="row-main">
              <span className="row-title">{step.name}</span>
              <span className="meta">{step.meta}</span>
            </span>
            {step.act !== undefined && <span className="row-end">{step.act}</span>}
          </li>
        ))}
      </ol>
    </Panel>
  );
}
