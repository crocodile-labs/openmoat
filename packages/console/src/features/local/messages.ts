// The local console's own words.
export const m = {
  stopped: {
    title: 'This console stopped',
    runAgain: 'Run openmoat serve again for a new link.',
    command: 'openmoat serve',
    why: 'The server stopped (Ctrl-C), or this tab’s link expired.',
  },
  /** The top bar's quiet line: where this console's data is. */
  metaLine: 'Metadata only · on this machine',
  fullTextLine: 'Full text · on this machine',
} as const;
