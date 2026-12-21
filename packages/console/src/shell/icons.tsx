// The shell's outline icons: 24×24 paths drawn with the current
// colour at a 1.5 stroke.

export const ICON = {
  collapse: 'M4 5h16v14H4zM9.5 5v14',
  expand: 'M4 5h16v14H4zM9.5 5v14M13 10l2 2-2 2',
  bell: 'M6 9a6 6 0 0 1 12 0c0 6 2.5 7.5 2.5 7.5h-17S6 15 6 9zM10 20a2 2 0 0 0 4 0',
  new: 'M12 20h8M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z',
  search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4',
  help: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.6.3-1 .8-1 1.5v.4M12 16.8v.2',
  chevud: 'M8 9l4-4 4 4M8 15l4 4 4-4',
  chevr: 'M9 6l6 6-6 6',
  chevd: 'M6 9l6 6 6-6',
  check: 'M5 12l5 5L20 7',
  plus: 'M12 5v14M5 12h14',
  upgrade: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 16V8M8.5 11.5L12 8l3.5 3.5',
  settings:
    'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19 12a7 7 0 0 0-.1-1.2l2-1.6-2-3.4-2.4 1a7 7 0 0 0-2-1.2L14 3h-4l-.5 2.6a7 7 0 0 0-2 1.2l-2.4-1-2 3.4 2 1.6A7 7 0 0 0 5 12c0 .4 0 .8.1 1.2l-2 1.6 2 3.4 2.4-1a7 7 0 0 0 2 1.2L10 21h4l.5-2.6a7 7 0 0 0 2-1.2l2.4 1 2-3.4-2-1.6c.1-.4.1-.8.1-1.2z',
  userplus: 'M15 19v-1a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v1M9 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM19 8v6M16 11h6',
  users: 'M16 19v-1a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v1M9.5 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM21 19v-1a4 4 0 0 0-3-3.9M15.5 3.1a3.5 3.5 0 0 1 0 6.8',
  switch: 'M16 3l4 4-4 4M20 7H9M8 21l-4-4 4-4M4 17h11',
  logout: 'M14 4h5v16h-5M10 8l-4 4 4 4M6 12h10',
  clock: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z',
  lock: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5z',
  shield: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4',
  rule: 'M6 3h9l4 4v14H6zM9 12h7M9 16h5',
  case: 'M4 7h16v13H4zM9 7V4h6v3M4 12h16',
  user: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0',
  machine: 'M3 4h18v12H3zM8 20h8M12 16v4',
  laptop: 'M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM2 20h20',
  session: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z',
  page: 'M6 3h9l4 4v14H6zM14 3v5h5',
  moon: 'M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z',
  stop: 'M6 6h12v12H6z',
  approvals: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4',
  members:
    'M16 19v-1a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v1M9.5 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM21 19v-1a4 4 0 0 0-3-3.9M15.5 3.1a3.5 3.5 0 0 1 0 6.8',
  // The pages' own icons (the inbox rows, states and buttons).
  mcp: 'M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4',
  agents: 'M4 5h16v14H4zM8 10l2 2-2 2M12 14h4',
  rollout: 'M4 12h12M12 6l6 6-6 6M20 4v16',
  fleet: 'M3 12h4l3-8 4 16 3-8h4',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  alert: 'M12 4l9 16H3zM12 10v4M12 17v.5',
  info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8v.5',
  x: 'M6 6l12 12M18 6L6 18',
  ext: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6',
  refresh: 'M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7',
  mail: 'M3 5h18v14H3zM3 6l9 7 9-7',
  evidence: 'M6 3h9l4 4v14H6zM9 13l2 2 4-4',
  library: 'M4 4h4v16H4zM10 4h4v16h-4zM16 5l4 1-3 15-4-1z',
  analytics: 'M4 20V11M10 20V5M16 20v-6M21 20H3',
  usage: 'M4 19h16M7 15l4-4 3 3 5-6',
  live: 'M3 12h3l2-5 3 10 2-5h8',
  prompt: 'M4 5h16v11H8l-4 4zM8 10h8',
  ci: 'M6 3v12M18 9v12M6 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM18 3a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM6 15c0-4 12-2 12-6',
} as const;

export type IconName = keyof typeof ICON;

/** An outline icon, by name or by an SVG path of a 24×24 box. */
export function Icon({ name, d, size = 18, strokeWidth = 1.5, dash }: { readonly name?: IconName; readonly d?: string; readonly size?: number; readonly strokeWidth?: number; readonly dash?: string | undefined }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={strokeWidth} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={name !== undefined ? ICON[name] : (d ?? '')} strokeDasharray={dash} />
    </svg>
  );
}
