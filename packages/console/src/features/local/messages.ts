// The local console's own words (chapter 10).
export const m = {
  stopped: {
    title: 'This console stopped',
    runAgain: 'Run openmoat serve again in your terminal; it opens a new link.',
    command: 'openmoat serve',
    why: 'Your machine keeps protecting. This page only reads, and it stopped because the server stopped (Ctrl-C) or this tab’s link is gone.',
  },
  /** The top bar's quiet line: where this console's data is. */
  metaLine: 'Metadata only · on this machine',
  fullTextLine: 'Full text · on this machine',
} as const;
