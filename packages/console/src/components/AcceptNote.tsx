// One sentence for the first set-up step that lists `openmoat doctor --accept` on its own
// line (F-3-1, F-3-2, F-3-3): the person accepts on the machine, that starts sending, and
// only a person at the terminal can run it (ADR-148 invariant 4).

import { parts } from '../messages';
import { CmdText } from './Parts';

export function AcceptNote({ className }: { readonly className?: string }) {
  const n = parts.acceptNote;
  return (
    <p className={className}>
      {n.before}
      <CmdText>{n.command}</CmdText>
      {n.after}
    </p>
  );
}
