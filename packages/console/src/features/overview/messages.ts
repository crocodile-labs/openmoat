export const m = {
  title: 'Overview',
  noActivity: (machine: string) => `No agent activity has been recorded yet. Activity from ${machine} is reported here as it happens.`,
  setup: {
    title: 'Setup',
    progress: (done: number, total: number) => `${done} of ${total} done`,
    done: 'Done',
    connect: 'Connect a machine',
    connected: (machine: string) => `${machine} is connected.`,
    /** Not on the boards: an enrolled machine an admin has not approved yet. */
    pending: (machine: string) => `${machine} is waiting for an admin to approve it.`,
    /** Not on the boards: the same, to someone who may approve it, with where they do. */
    pendingYours: { before: (machine: string) => `${machine} is waiting for your approval in `, link: 'Machine approvals', after: '.' },
    /** A command and the words around it; the command is drawn as one piece. */
    connectMeta: { before: 'Run ', command: 'openmoat init', after: (team: string | null) => ` on your laptop. ${team === null ? 'The workspace' : team}’s policy applies to your agents from then on.` },
    connectButton: 'Connect',
    policy: 'Built-in policy',
    policyMeta: { before: 'Applied by ', command: 'openmoat init', after: '. Enforced on the machine, even offline.' },
    viewPolicy: 'View policy',
    invite: 'Invite your team',
    inviteMeta: 'Optional. Add the people who should review held calls.',
    inviteButton: 'Invite',
    complete: 'Setup is complete.',
    dismiss: 'Dismiss',
    /** Not on the boards: the browser refused to keep the dismissal. */
    dismissNotSaved: 'Hidden for this visit. This browser could not save that, so it shows again next time.',
  },
  activity: {
    title: 'Recent activity',
    openInbox: 'Open Inbox',
    none: 'No activity recorded yet.',
    who: (agent: string, machine: string) => `${agent} on ${machine}`,
  },
  machine: {
    title: 'Your machine',
    add: 'Add machine',
    connected: (os: string, when: string) => `${os} · Connected ${when}`,
    justNow: 'just now',
    online: 'Online',
    offline: 'Offline',
  },
  team: {
    title: 'Members',
    view: 'View members',
    members: (n: number) => (n === 1 ? '1 member' : `${n} members`),
    invitations: (n: number) => (n === 1 ? '1 invitation pending' : `${n} invitations pending`),
  },
} as const;
