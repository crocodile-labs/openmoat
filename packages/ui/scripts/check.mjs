// The checks of @openmoat/ui, run by `pnpm --filter @openmoat/ui check` and, through
// Turborepo, by `pnpm -w check`. Node's standard library only.
//
// 1. tokens.css has its three blocks; the light and the dark theme name exactly the same
//    tokens, and neither repeats a theme-independent one.
// 2. Every text colour meets WCAG's 4.5:1 contrast on the surfaces it sits on, in both
//    themes (the pairs are listed below).
// 3. components.css and base.css write no colour directly and name no token that
//    tokens.css lacks.
// 4. The README documents every token and every component class.
// 5. controls.js loads and exports its functions.
//
// Exits 1 with one line per problem.
import { readFileSync } from 'node:fs';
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

const surfaces = ['--bg', '--bg-2', '--surface', '--surface-2'];
const PAIRS = [
  // body text, links and labels on every surface
  ...['--ink', '--ink-2', '--muted', '--faint', '--accent'].flatMap((fg) => surfaces.map((bg) => [fg, bg])),
  ['--accent-strong', '--bg'],
  ['--accent-strong', '--surface'],
  // a chosen chip
  ['--accent', '--accent-soft'],
  // buttons
  ['--on-button', '--button'],
  ['--on-button', '--button-hover'],
  // pills and tiles: each status on its own tint
  ['--allow', '--allow-bg'],
  ['--review', '--review-bg'],
  ['--deny', '--deny-bg'],
  ['--defer', '--defer-bg'],
  ['--info', '--info-bg'],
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
const classes = new Set();
for (const file of componentFiles) {
  const css = stripComments(read(file));
  const local = new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  for (const m of css.matchAll(/var\(\s*(--[\w-]+)/g)) {
    if (!allTokens.has(m[1]) && !local.has(m[1])) problems.push(`${file}: var(${m[1]}) names no token`);
  }
  for (const m of css.matchAll(/#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|lab|lch)\(/gi)) {
    problems.push(`${file}: the colour ${m[0]} is written directly; use a token`);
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

// ---- 5. controls.js ----
const controls = await import(pathToFileURL(join(pkg, 'src/controls.js')).href);
for (const f of ['tabs', 'copy']) {
  if (typeof controls[f] !== 'function') problems.push(`controls.js: no ${f}() export`);
}

if (problems.length) {
  for (const p of problems) console.error(`✗ ${p}`);
  process.exit(1);
}
console.log(
  `✔ @openmoat/ui: ${allTokens.size} tokens, light and dark alike; ${PAIRS.length} text pairs at ${MIN}:1 or more in both themes; ${classes.size} classes documented`,
);
