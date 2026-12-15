// The checks of @openmoat/ui, run by `pnpm --filter @openmoat/ui check` and, through
// Turborepo, by `pnpm -w check`. Node's standard library only.
//
// 1. tokens.css has its three blocks; the light and the dark theme name exactly the same
//    tokens, and neither repeats a theme-independent one.
// 2. Every text colour meets WCAG's 4.5:1 contrast on the surfaces it sits on, in both
//    themes (the pairs are listed below).
// 3. components.css and base.css write no colour directly, name no token that tokens.css
//    lacks, define no token again (bar the font tokens the app's surfaces point to Inter
//    and JetBrains Mono), use no ID selector, and use `!important` only to switch motion
//    off and to hide a tab panel.
// 4. The README documents every token and every component class.
// 5. gallery/index.html shows every token and every component class, fetches nothing
//    from the network, and writes no colour directly.
// 6. controls.js loads and exports its functions.
// 7. The CSS loads fonts only from ./fonts/ files that exist (with their LICENSE), each
//    @font-face has font-display: swap and a unicode-range, and nothing is remote.
//
// Exits 1 with one line per problem.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const pkg = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => readFileSync(join(pkg, p), 'utf8');
const stripComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const problems = [];

// ---- 1. the blocks of tokens.css ----
const BLOCKS = {
  shared: ':root',
  light: ":root,:root[data-theme='light']",
  dark: ":root[data-theme='dark']",
};
/** @returns {Map<string, Map<string, string>>} selector -> token -> value */
function blocks(css) {
  const out = new Map();
  for (const m of stripComments(css).matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selector = m[1].replace(/\s+/g, '');
    const tokens = new Map();
    for (const d of m[2].matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) {
      if (tokens.has(d[1])) problems.push(`tokens.css: ${d[1]} twice in ${selector}`);
      tokens.set(d[1], d[2].trim());
    }
    if (out.has(selector)) problems.push(`tokens.css: the block ${selector} twice`);
    out.set(selector, tokens);
  }
  return out;
}
const found = blocks(read('src/tokens.css'));
for (const selector of found.keys()) {
  if (!Object.values(BLOCKS).includes(selector)) {
    problems.push(`tokens.css: unexpected block ${selector}`);
  }
}
const theme = {};
for (const [name, selector] of Object.entries(BLOCKS)) {
  theme[name] = found.get(selector) ?? new Map();
  if (!found.has(selector)) problems.push(`tokens.css: no ${selector} block`);
}
for (const [a, b] of [
  ['light', 'dark'],
  ['dark', 'light'],
]) {
  for (const t of theme[a].keys()) {
    if (!theme[b].has(t)) problems.push(`tokens.css: ${t} is in the ${a} theme, not the ${b}`);
  }
}
for (const t of theme.shared.keys()) {
  if (theme.light.has(t) || theme.dark.has(t)) {
    problems.push(`tokens.css: ${t} is theme-independent and also in a theme`);
  }
}
const allTokens = new Set([...theme.shared.keys(), ...theme.light.keys()]);

// ---- 2. contrast ----
/** WCAG 2.x relative luminance of #rrggbb. */
function luminance(hex) {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m) return null;
  const [r, g, b] = [0, 2, 4].map((i) => {
    const c = parseInt(m[1].slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(fg, bg) {
  const [a, b] = [luminance(fg), luminance(bg)];
  if (a === null || b === null) return null;
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
// The formula itself, against WCAG's end points and a known pair.
if (Math.abs(contrast('#000000', '#ffffff') - 21) > 1e-9) problems.push('contrast: black on white is not 21:1');
if (Math.abs(contrast('#777777', '#ffffff') - 4.48) > 0.01) problems.push('contrast: #777 on white is not 4.48:1');

const surfaces = ['--bg', '--bg-2', '--surface', '--surface-2', '--strip'];
const PAIRS = [
  // body text, links and labels on every surface
  ...['--ink', '--ink-2', '--muted', '--accent'].flatMap((fg) => surfaces.map((bg) => [fg, bg])),
  // the faintest text (a machine's kind, a KPI strip's dates, a table head): on the page,
  // cards and strips, a grey field, a hovered list item (--nav-hover), a selected table
  // row and an amber tint
  ...['--bg', '--bg-2', '--surface', '--surface-2', '--strip', '--accent-wash', '--nav-hover', '--row-selected', '--review-bg'].map((bg) => ['--faint', bg]),
  // the amber of a hold and its countdown (.review-text), on a card, the page, a strip, a
  // hovered or chosen list item and a selected row
  ...['--bg', '--bg-2', '--strip', '--nav-hover', '--row-selected', '--accent-wash'].map((bg) => ['--review', bg]),
  ['--accent-strong', '--bg'],
  ['--accent-strong', '--surface'],
  // a chosen chip, the current nav item, a chosen radio card, a done set-up step
  ['--accent', '--accent-soft'],
  ['--accent', '--accent-tint'],
  ['--ink', '--accent-wash'],
  ['--muted', '--accent-wash'],
  // the shell's sidebar: nav text, section labels, badges and the search field on every
  // sidebar fill (grey text there is --muted, never --faint); on the two darker fills (a
  // badge's, a selected list row's) the grey is --quiet, as --muted is below 4.5:1 there
  ...['--ink', '--ink-2'].flatMap((fg) => ['--sidebar', '--sidebar-field', '--nav-selected', '--nav-hover'].map((bg) => [fg, bg])),
  ...['--sidebar', '--nav-hover'].map((bg) => ['--muted', bg]),
  ...['--sidebar-field', '--nav-selected'].map((bg) => ['--quiet', bg]),
  // the amber "waiting" badge and the just-in-time elevation line
  ['--review-ink', '--review-bg'],
  // a grey team mark's letter
  ['--bg', '--ink-2'],
  // a selected table row
  ['--ink', '--row-selected'],
  ['--ink-2', '--row-selected'],
  // buttons, the step pill, the workspace initial
  ['--on-button', '--button'],
  ['--on-button', '--button-hover'],
  ['--on-action', '--action'],
  ['--on-action', '--action-hover'],
  // the console's pending primary: dark letters on the grey fill
  ['--button-ink', '--action-off'],
  ...['--surface', '--strip'].map((bg) => ['--button-ink', bg]),
  ['--on-deny', '--deny'],
  ['--on-deny', '--deny-strong'],
  // the danger button: red letters on its pale fill, and on a card
  ['--danger-soft-ink', '--danger-soft'],
  ['--danger-soft-ink', '--surface'],
  ['--on-info', '--info'],
  ['--bg', '--ink'],
  // the quiet grey: quiet buttons and actions on the page, a choice in the segmented
  // control's grey group, a quiet action hovered, the dashed "Planned" tag (.tb) on --bg-2
  ...['--bg', '--bg-2', '--surface', '--surface-2', '--nav-hover'].map((bg) => ['--quiet', bg]),
  // a person's initials on each avatar fill
  ...[1, 2, 3, 4, 5, 6, 7].map((n) => ['--on-avatar', `--avatar-${n}`]),
  // pills, tiles, notices and state icons: each status on its own tint
  ['--allow', '--allow-bg'],
  ['--review', '--review-bg'],
  ['--deny', '--deny-bg'],
  ['--defer', '--defer-bg'],
  ['--info', '--info-bg'],
  // an info callout's title, on its tint and on a card
  ['--info-ink', '--info-bg'],
  ['--info-ink', '--surface'],
  // a status as text on a card: KPI numbers, the danger-outline button, the consent lists
  ...['--allow', '--review', '--deny', '--info'].map((fg) => [fg, '--surface']),
  // the command box and its copy button
  ...['--code-fg', '--code-dim', '--code-prompt'].flatMap((fg) => ['--code', '--code-raise'].map((bg) => [fg, bg])),
  // terminal text
  ...['--term-fg', '--term-dim', '--t-hi', '--t-allow', '--t-deny', '--t-review', '--t-defer'].flatMap((fg) =>
    ['--term', '--term-2'].map((bg) => [fg, bg]),
  ),
];
const MIN = 4.5;
for (const name of ['light', 'dark']) {
  for (const [fg, bg] of PAIRS) {
    const ratio = contrast(theme[name].get(fg) ?? '', theme[name].get(bg) ?? '');
    if (ratio === null) {
      problems.push(`contrast (${name}): ${fg} or ${bg} is not a #rrggbb colour`);
    } else if (ratio < MIN) {
      problems.push(`contrast (${name}): ${fg} on ${bg} is ${ratio.toFixed(2)}:1, below ${MIN}:1`);
    }
  }
}

// ---- 3. the parts use tokens only ----
const componentFiles = ['src/base.css', 'src/components.css'];
// Tokens a part may point elsewhere inside it: the app's surfaces point the font tokens
// to Inter and JetBrains Mono. Any other token set outside tokens.css is a second
// definition of it.
const REBOUND = new Set(['--font', '--mono']);
// The only places `!important` may stand: the reduced-motion switch-off (it has to beat
// every part's own animation) and the hidden tab panel (it has to beat a part's display).
const IMPORTANT_OK = [
  /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{[^{}]*\{[^{}]*\}\s*\}/g,
  /\[role='tabpanel'\]\[hidden\]\s*\{[^{}]*\}/g,
];
const RAW_COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|lab|lch)\(/gi;
const classes = new Set();
for (const file of componentFiles) {
  const css = stripComments(read(file));
  const local = new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  for (const t of local) {
    if (allTokens.has(t) && !REBOUND.has(t)) problems.push(`${file}: ${t} is a token, defined again here`);
  }
  for (const m of css.matchAll(/var\(\s*(--[\w-]+)/g)) {
    if (!allTokens.has(m[1]) && !local.has(m[1])) problems.push(`${file}: var(${m[1]}) names no token`);
  }
  for (const m of css.matchAll(RAW_COLOUR)) {
    problems.push(`${file}: the colour ${m[0]} is written directly; use a token`);
  }
  let rest = css;
  for (const re of IMPORTANT_OK) rest = rest.replace(re, '');
  if (rest.includes('!important')) problems.push(`${file}: !important outside the reduced-motion and hidden-panel rules`);
  const selectorsOnly = css.replace(/\{[^{}]*\}/g, '{}');
  for (const m of selectorsOnly.matchAll(/(?:^|[\s,>+~}])#[\w-]+/g)) {
    problems.push(`${file}: the ID selector ${m[0].trim()}; use a class`);
  }
  if (file === 'src/components.css') {
    // class names in selectors only: drop the declarations first
    const selectors = css.replace(/\{[^{}]*\}/g, '{}').replace(/@keyframes[\s\S]*?\{\s*(?:[^{}]*\{\})*\s*\}/g, '');
    for (const m of selectors.matchAll(/\.([a-z][\w-]*)/gi)) classes.add(m[1]);
  }
}

// ---- 4. the README documents every token and class ----
const readme = read('README.md');
for (const t of allTokens) {
  if (!readme.includes(`\`${t}\``)) problems.push(`README.md: the token ${t} is not documented`);
}
for (const c of classes) {
  if (!new RegExp(`\\.${c}\\b|class="[^"]*\\b${c}\\b`).test(readme)) {
    problems.push(`README.md: the class .${c} is not documented`);
  }
}

// ---- 5. the gallery shows every token and class, offline ----
const gallery = read('gallery/index.html');
const shown = new Set(
  [...gallery.matchAll(/\bclass="([^"]*)"/g)].flatMap((m) => m[1].split(/\s+/).filter(Boolean)),
);
for (const c of classes) {
  if (!shown.has(c)) problems.push(`gallery/index.html: the class .${c} is not shown`);
}
for (const t of allTokens) {
  if (!gallery.includes(t)) problems.push(`gallery/index.html: the token ${t} is not shown`);
}
// it opens from file:// with no network: nothing is fetched from another host
for (const m of gallery.matchAll(/\b(?:src|href)="(?:https?:)?\/\/[^"]*"|@import\s+url\(\s*['"]?https?:/g)) {
  problems.push(`gallery/index.html: ${m[0]} fetches from the network`);
}
// its own layout styles take colours from the tokens too
const galleryStyles = [
  ...[...gallery.matchAll(/<style>([\s\S]*?)<\/style>/g)].map((m) => m[1]),
  ...[...gallery.matchAll(/\bstyle="([^"]*)"/g)].map((m) => m[1]),
].join('\n');
for (const m of stripComments(galleryStyles).matchAll(RAW_COLOUR)) {
  problems.push(`gallery/index.html: the colour ${m[0]} is written directly; use a token`);
}

// ---- 6. controls.js ----
const controls = await import(pathToFileURL(join(pkg, 'src/controls.js')).href);
for (const f of ['tabs', 'copy', 'theme']) {
  if (typeof controls[f] !== 'function') problems.push(`controls.js: no ${f}() export`);
}

// ---- 7. fonts: self-hosted, every file present, nothing remote ----
// A page with `font-src 'self'` must find every font next to the CSS; a remote URL (Google
// Fonts, a CDN) would be refused by that CSP and would tell a third party who opened it.
const FONT_DIR = 'src/fonts';
const fontFiles = new Set(readdirSync(join(pkg, FONT_DIR)));
if (!fontFiles.has('LICENSE')) problems.push(`${FONT_DIR}: no LICENSE (Inter is SIL OFL 1.1; it travels with the files)`);
const usedFonts = new Set();
for (const file of ['src/tokens.css', 'src/base.css', 'src/components.css']) {
  const css = stripComments(read(file));
  for (const m of css.matchAll(/@import\s+(?:url\()?\s*['"]?(?:https?:)?\/\//gi)) {
    problems.push(`${file}: ${m[0]} imports from another host`);
  }
  for (const m of css.matchAll(/url\(\s*['"]?([^'")]+)['"]?\s*\)/g)) {
    const ref = m[1].trim();
    if (ref.startsWith('data:')) continue;
    const local = /^\.\/fonts\/([\w.-]+\.woff2)$/.exec(ref);
    if (local === null) {
      problems.push(`${file}: url(${ref}) is not a ./fonts/*.woff2 file of this package`);
    } else if (!fontFiles.has(local[1])) {
      problems.push(`${file}: url(${ref}) names a file that is not in ${FONT_DIR}`);
    } else {
      usedFonts.add(local[1]);
    }
  }
  for (const face of css.matchAll(/@font-face\s*\{([^{}]*)\}/g)) {
    if (!/font-display:\s*swap/.test(face[1])) problems.push(`${file}: an @font-face without font-display: swap`);
    if (!/unicode-range:/.test(face[1])) problems.push(`${file}: an @font-face without unicode-range`);
  }
}
for (const f of fontFiles) {
  if (f.endsWith('.woff2') && !usedFonts.has(f)) problems.push(`${FONT_DIR}/${f}: shipped but no @font-face uses it`);
}

if (problems.length) {
  for (const p of problems) console.error(`✗ ${p}`);
  process.exit(1);
}
console.log(
  `✔ @openmoat/ui: ${allTokens.size} tokens, light and dark alike, each defined once; ${PAIRS.length} text pairs at ${MIN}:1 or more in both themes; ${classes.size} classes documented and shown in the gallery`,
);
