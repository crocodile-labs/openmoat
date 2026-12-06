// The workspace menu (F-0-2), opened from a page: a host's page inside the shell asks for
// it with `useWorkspaceMenu().open()` (Cloud's F-2-5 "Go to your workspaces"). The shell
// provides it; outside a shell, or where the shell has no menu, `available` is false and
// `open` does nothing.

import { createContext, useContext } from 'react';

export interface WorkspaceMenuControl {
  /** Whether the shell has a menu to open: a workspace (Cloud) or this machine (local). */
  readonly available: boolean;
  /** Opens the menu; Escape or a choice closes it, and focus goes back to what had it. */
  readonly open: () => void;
}

export const WorkspaceMenuContext = createContext<WorkspaceMenuControl>({ available: false, open: () => undefined });

/** Opens the shell's workspace menu from a page (F-0-2). */
export function useWorkspaceMenu(): WorkspaceMenuControl {
  return useContext(WorkspaceMenuContext);
}
