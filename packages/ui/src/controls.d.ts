/** Wires every `[role="tablist"]` under `root` (default `document`) once. */
export function tabs(root?: ParentNode): void;
/** Wires every `[data-copy]` button under `root` (default `document`) once. */
export function copy(root?: ParentNode): void;
/** The localStorage key under which `theme()` keeps the person's choice. */
export const THEME_KEY: 'openmoat-theme';
/** Wires every `[data-theme-toggle]` button under `root` (default `document`) once. */
export function theme(root?: ParentNode): void;
