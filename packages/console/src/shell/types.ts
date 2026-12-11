// What a host tells the shell: the workspace and the person's others, the links of the
// workspace menu, the bell, a just-in-time elevation, and what the person may do. The
// shell decides nothing about access: it shows what the host passes, and every address
// is checked to stay in the host's origin before it becomes a link (lib/href.ts).

import type { ReactNode } from 'react';
import type { ExtraNavItem } from './nav';

/**
 * The colour of a team's mark, in the status names; `info` (blue) is the default.
 * `name` picks one of the avatar fills from the workspace's name (`markFill`), so each
 * organisation keeps its own colour: Acme Labs blue, Northwind ink.
 */
export type WorkspaceMarkTone = 'info' | 'ok' | 'warn' | 'bad' | 'grey' | 'name';

/** A workspace's live line in the menu ("2 waiting for you", "nothing waiting"), as text. */
export interface WorkspaceLive {
  readonly text: string;
  /** `waiting`: amber, something waits for this person; `sign-in`: a lock, company sign-in first. */
  readonly tone?: 'plain' | 'waiting' | 'sign-in';
}

export interface Workspace {
  readonly id: string;
  readonly name: string;
  readonly kind: 'personal' | 'team';
  /** The signed-in person's role in it ("Owner", "Admin", "Developer"). */
  readonly role: string;
  /** Its plan ("Teams", "Personal"); rows above it carry a plan tag (`PLANS`). */
  readonly plan: string;
  /** Its address in the host's router (`/acme-labs`, `/~maya`), or a full URL of the same origin. Any other is dropped. */
  readonly href: string;
  /** A team's mark colour; a Personal workspace's mark is round, with the person's initials. */
  readonly markTone?: WorkspaceMarkTone;
  /** The number of members, for "Teams · 6 members". */
  readonly members?: number;
  /** Its live line; `null` when it failed to load (shown as "—"); left out, no line. */
  readonly live?: WorkspaceLive | null;
  /** Choosing it needs the company's sign-in first: the shell calls `onSsoStepUp` instead of navigating. */
  readonly needsSso?: boolean;
}

export interface ConsoleUser {
  readonly name: string;
  readonly initials: string;
  /** Shown in the profile menu's head, under the name. */
  readonly email?: string;
}

/** What the person's role allows, as the host's permission names. Left out: every row the host links. */
export type ShellPermission = 'billing.manage' | 'members.manage' | 'policies.edit' | 'cases.manage';

/** The host's own pages the shell links to. Each must be a same-origin address; a row without one is not shown. */
export interface ShellLinks {
  /** The plans page: a plan state's "Compare plans". */
  readonly upgrade?: string;
  /** The workspace's settings: "Workspace settings" in the workspace menu. */
  readonly settings?: string;
  /** The person's own settings: "Account settings" in the profile menu. */
  readonly account?: string;
  /** Invite members, or name the team first from a Personal workspace. */
  readonly invite?: string;
  /** Sign in as another account, when the host has no `onSwitchAccount`. */
  readonly switchAccount?: string;
  /** Create a workspace. */
  readonly newWorkspace?: string;
  /** The signed-out page, when the host has no `onSignOut`. */
  readonly signOut?: string;
  /** The notifications panel or page. */
  readonly notifications?: string;
  /** A new case. */
  readonly newCase?: string;
  /** The join requests to answer, for the inbox's "asked to join" row. */
  readonly joinRequests?: string;
  /** The changes waiting for a second admin, for the inbox's four-eyes row. */
  readonly pendingChanges?: string;
  /**
   * One pending change, as a template with `{id}` where the change's id goes
   * (`/acme-labs/changes/{id}`). The inbox's four-eyes row opens it when the row names its
   * change (`changeId`); otherwise the row falls back to `pendingChanges`.
   */
  readonly pendingChange?: string;
  /** The team's signing key, for the Policies page's "Signing key" link. */
  readonly signingKey?: string;
  /** Tokens and enrol keys, a quiet action on Machines. */
  readonly machineTokens?: string;
  /** Slack approvals, named on Approvals. */
  readonly slack?: string;
}

/** A just-in-time role the person holds for a while (Enterprise, `rbac.jit`). */
export interface ShellElevation {
  /** The role held ("Admin"). */
  readonly role: string;
  /** When it ends, in the console clock's milliseconds. */
  readonly endsAt: number;
  /** "End now": gives the access back at once; asks nothing. */
  readonly onEnd: () => void;
}

/** A count on a nav row; `waiting` draws it amber. */
export interface NavBadge {
  readonly count: number;
  readonly waiting?: boolean;
}

export type ThemeChoice = 'light' | 'dark' | 'system';

export interface ConsoleShellProps {
  /** The workspace on screen (Cloud mode): the sidebar's footer and its menu show it. */
  readonly workspace?: Workspace;
  /** Every workspace of the person, each a link to its own address. */
  readonly workspaces?: readonly Workspace[];
  /** Told which workspace the person switches to in this tab, before the navigation. */
  readonly onSwitchWorkspace?: (id: string) => void;
  /** A row that needs company sign-in was chosen: show the step-up. */
  readonly onSsoStepUp?: (id: string) => void;
  /** The signed-in person: the avatar at the top right and its profile menu. */
  readonly user?: ConsoleUser;
  /** The host's pages in the workspace and profile menus, the bell and New. */
  readonly links?: ShellLinks;
  /** What the person's role allows; left out, every linked row shows. */
  readonly permissions?: readonly ShellPermission[];
  /** Signs the person out (a button); `links.signOut` is the link form. */
  readonly onSignOut?: () => void;
  /** Signs out and in as another account (a button); `links.switchAccount` is the link form. */
  readonly onSwitchAccount?: () => void;
  /** Unread notifications on the bell. */
  readonly bellCount?: number;
  /** Opens the notifications panel on a plain click of the bell (the link opens it otherwise). */
  readonly onOpenNotifications?: () => void;
  /** A just-in-time role in force: the amber line above the sidebar's footer. */
  readonly elevation?: ShellElevation | null;
  /** The workspace is still loading: skeleton rows in the nav. */
  readonly navLoading?: boolean;
  /** Nav row ids the person's role cannot use: hidden, not greyed out. */
  readonly hiddenNav?: readonly string[];
  /** Counts on rows the host owns (Machine approvals: `{ count: 2, waiting: true }`). */
  readonly navBadges?: Readonly<Record<string, NavBadge>>;
  readonly extraNav?: readonly ExtraNavItem[];
  /** Local mode: this machine's name, for the sidebar's footer ("maya-mbp"). */
  readonly machineName?: string;
  /** Quiet actions at the right of the top bar (a page's or the host's). */
  readonly topBarActions?: ReactNode;
  /**
   * A quiet note after the breadcrumb (a host's notice, the playground's "Sample data").
   * The top bar's right side stays for the page's own actions.
   */
  readonly topBarStart?: ReactNode;
  /**
   * A strip across the page under the top bar, above the page's content (a billing
   * banner, a preview note). The host draws the strip itself
   * and gives it its role (`status`, or `alert` for one the person must act on now); it
   * stays while the person moves between pages. Left out, nothing is drawn.
   */
  readonly banner?: ReactNode;
  readonly theme?: ThemeChoice;
  readonly onThemeChange?: (theme: ThemeChoice) => void;
  readonly children: ReactNode;
}
