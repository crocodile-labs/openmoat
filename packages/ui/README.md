# @openmoat/ui

OpenMoat's design system: the colours, type, spacing and motion of openmoat.dev, and the
parts its pages are built from (buttons, cards, panels, tables, verdict pills, terminal
blocks and the rest), as plain CSS with two small DOM controls. The website, the local
console of `openmoat serve` and a later Cloud console are to be built on it, so all of
them look and behave the same (ADR-151). None of them uses it yet: the site moves into
this repository next and switches to it then.

The package is private and at version 0.0.0 until its first users are on it; it is not
on npm yet. Licence: MIT OR Apache-2.0.

## Why plain CSS

The parts are CSS classes over a set of CSS custom properties (the **tokens**), and the
markup each one expects is written out below. This was chosen over Web Components and
over components for one framework because:

- **Every user can take it as it is.** The Astro site writes the classes in its
  templates, a React console writes them in JSX (`className="btn btn-primary"`), and a
  page written by hand or generated in Rust writes them in HTML. Nothing has to be
  compiled, wrapped or rendered on a server first.
- **It needs no script and no dependency.** A page shows correctly before, or without,
  any JavaScript; the package adds nothing to a user's dependency tree.
- **Theming stays one switch.** Web Components with a shadow root would hide their
  insides from page styles, so every part would need its own way in for the theme; here
  `data-theme` on `<html>` changes every part at once.

Only two parts need a script to work (tab groups and copy buttons). `controls.js` wires
them for plain-HTML pages; a framework page keeps that state itself and needs only the
classes.

## Use it

Inside this repository, add `"@openmoat/ui": "workspace:*"` to the package's
`dependencies`, then load the CSS once per page. A bundler (Vite, which Astro uses too)
finds the files through the package's `exports`; a page without one links the files in
`src/` directly.

```css
@import '@openmoat/ui';                 /* tokens, base and components */
```

or pick the files you need:

```css
@import '@openmoat/ui/tokens.css';      /* the custom properties only */
@import '@openmoat/ui/base.css';        /* page defaults: body, links, focus, .wrap */
@import '@openmoat/ui/components.css';  /* the parts below */
```

Leave out `base.css` where another system owns the page's base styles (the docs'
Starlight theme); the components do not need it.

Set the theme on `<html>` before the page paints. Light is the default:

```html
<html data-theme="dark">
```

To follow the system's setting, set the attribute from
`matchMedia('(prefers-color-scheme: dark)')` in a small inline script in `<head>`.

Wire the tab groups and copy buttons of a plain-HTML page:

```js
import { tabs, copy } from '@openmoat/ui/controls';
tabs();
copy();
```

Each call wires only the elements it has not seen, so calling it again after new markup
arrives is safe. Both take an optional root element to search under (default
`document`).

## Tokens

Every token is a CSS custom property on `:root`: use it as `var(--name)`. Colours and
shadows have a light and a dark value; the rest are the same in both themes.
`scripts/check.mjs` holds the two themes to the same names and every text colour to a
contrast of at least 4.5:1 on its surfaces in both themes (WCAG 2.x AA for body text).

### Surfaces and lines

| Token | Light | Dark | Use |
|---|---|---|---|
| `--bg` | `#ffffff` | `#0f1115` | the page |
| `--bg-2` | `#f7f8fa` | `#13161b` | grey content areas, table header bands |
| `--surface` | `#ffffff` | `#171a20` | cards and panels |
| `--surface-2` | `#f3f4f6` | `#1e222a` | insets on a card: command lines, tab tracks, hover |
| `--line` | `#e5e7eb` | `#2a2f37` | borders and dividers |
| `--line-2` | `#d1d5db` | `#3a404a` | stronger borders: ghost buttons, hover |

### Text

| Token | Light | Dark | Use |
|---|---|---|---|
| `--ink` | `#111827` | `#f3f4f6` | headings and main text |
| `--ink-2` | `#374151` | `#d1d5db` | body text, table cells |
| `--muted` | `#5f6673` | `#9ca3af` | secondary lines, labels |
| `--faint` | `#5f6673` | `#9ca3af` | the least important text; kept at the same contrast as `--muted` |

### Brand, actions and focus

| Token | Light | Dark | Use |
|---|---|---|---|
| `--accent` | `#1f7a4f` | `#5fd39a` | links, the chosen chip |
| `--accent-strong` | `#165c3b` | `#a7f0c9` | links on hover |
| `--accent-soft` | `#e8f5ee` | `#0f2e1f` | the chosen chip's fill, tick circles |
| `--accent-line` | `#b7dfc9` | `#22553b` | the chosen chip's border |
| `--button` | `#1f7a4f` | `#5fd39a` | the primary button |
| `--button-hover` | `#165c3b` | `#a7f0c9` | the primary button on hover |
| `--on-button` | `#ffffff` | `#052e16` | text on the primary button |
| `--focus` | `#0f6e8c` | `#7dd3fc` | the keyboard focus ring |

### Charts

| Token | Light | Dark | Use |
|---|---|---|---|
| `--chart` | `#0f6e8c` | `#4cb8d8` | a chart's main series |
| `--chart-2` | `#5aa7c2` | `#2b7f99` | the second series |
| `--chart-3` | `#b9dbe7` | `#1d4552` | the third series, or the track behind a bar |
| `--seg-deny` | `#e11d48` | `#fb7185` | a bar segment of denied calls |
| `--seg-review` | `#f59e0b` | `#fbbf24` | held for review |
| `--seg-sandbox` | `#0f6e8c` | `#4cb8d8` | ran in a sandbox |
| `--seg-defer` | `#9ca3af` | `#6b7280` | left to the agent |

A chart segment's colour is never the only signal: always put its label and number
beside it.

### Status and verdicts

Each status is a text colour and the tint it sits on; pills and tiles use the pair.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--allow` / `--allow-bg` | `#1f7a4f` / `#e8f5ee` | `#86efac` / `#0f2e1f` | allowed, healthy |
| `--review` / `--review-bg` | `#b45309` / `#fdf3e1` | `#fcd34d` / `#33270d` | held for review, a warning |
| `--deny` / `--deny-bg` | `#be123c` / `#fde8ec` | `#fda4af` / `#3b1220` | denied, an error |
| `--defer` / `--defer-bg` | `#4b5563` / `#f3f4f6` | `#d1d5db` / `#23272e` | left to the agent, neutral |
| `--info` / `--info-bg` | `#0f6e8c` / `#e6f2f8` | `#7dd3fc` / `#0e2a36` | information |

### Terminal

Terminal blocks are dark in both themes.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--term` | `#0f1419` | `#0a0d10` | the terminal's background |
| `--term-2` | `#0a0e12` | `#070a0c` | a darker band inside it |
| `--term-line` | `rgba(255, 255, 255, 0.09)` | `rgba(255, 255, 255, 0.1)` | its border and dividers |
| `--term-raise` | `rgba(255, 255, 255, 0.06)` | same | a button's fill on it |
| `--term-raise-2` | `rgba(255, 255, 255, 0.12)` | same | that fill on hover |
| `--term-fg` | `#e5e9ee` | same | its text |
| `--term-dim` | `#9aa4af` | same | dimmed text |
| `--term-focus` | `#7dd3fc` | same | the focus ring on it |
| `--t-hi` | `#ffffff` | same | highlighted text |
| `--t-allow` | `#6ee7a8` | same | the prompt, success |
| `--t-deny` | `#fda4af` | same | a deny |
| `--t-review` | `#fcd34d` | same | a review |
| `--t-defer` | `#93c5fd` | same | a defer |

### Shadows

| Token | Use |
|---|---|
| `--shadow-sm` | a hairline lift |
| `--shadow` | cards, the chosen segmented tab |
| `--shadow-lg` | panels, a card on hover |
| `--shadow-term` | a terminal window floating over the page |

### Type

| Token | Value | Use |
|---|---|---|
| `--font` | `'Geist Sans', Inter, system-ui, …` | all text |
| `--mono` | `'Geist Mono', ui-monospace, …` | code, numbers in tables |
| `--text-xs` | `11px` | labels, table headers |
| `--text-sm` | `13px` | secondary text, tables, chips |
| `--text-md` | `14px` | buttons |
| `--text-lg` | `16px` | lead text |
| `--h1` | `clamp(2.4rem, 1.6rem + 3.2vw, 3.75rem)` | a landing page's title |
| `--h1-page` | `clamp(1.75rem, 1.4rem + 1.2vw, 2.1rem)` | an inner page's title |
| `--h2` | `clamp(1.75rem, 1.3rem + 1.6vw, 2.4rem)` | section titles |
| `--track-tight` | `-0.03em` | letter spacing of large titles |

The package does not load the Geist fonts: a page that wants them loads them itself, and
otherwise the system font is used.

### Space, shape and layout

| Token | Value |
|---|---|
| `--space-1` … `--space-9` | `4px`, `8px`, `12px`, `16px`, `24px`, `32px`, `48px`, `64px`, `96px` |
| `--radius-sm` | `8px`: buttons, tiles, command lines |
| `--radius` | `12px`: cards, panels, terminals |
| `--radius-lg` | `14px`: large surfaces |
| `--radius-pill` | `999px`: pills and chips |
| `--page-max` | `1200px`: the width of `.wrap` |

The space tokens one by one: `--space-1` 4px, `--space-2` 8px, `--space-3` 12px,
`--space-4` 16px, `--space-5` 24px, `--space-6` 32px, `--space-7` 48px, `--space-8` 64px,
`--space-9` 96px.

### Motion

| Token | Value | Use |
|---|---|---|
| `--dur-1` | `150ms` | hover and press |
| `--dur-2` | `300ms` | a card lifting, a pill popping in |
| `--dur-3` | `600ms` | a block rising into view |
| `--ease` | `cubic-bezier(0.22, 1, 0.36, 1)` | every transition and animation |

`components.css` defines four keyframes for entrances, `om-rise`, `om-pop`, `om-fade` and
`om-slide-right` (`animation: om-rise var(--dur-3) var(--ease) backwards`). They animate
transform and opacity only, and every animation and transition is turned off under
`prefers-reduced-motion: reduce`.

## Base

`base.css` sets box sizing, the body's font, size and colours, links, the focus ring and
code fonts, and adds two helpers:

```html
<main class="wrap">…</main>              <!-- a centred column, --page-max wide -->
<span class="sr-only">Opens in a new tab</span>   <!-- read by screen readers only -->
```

## Components

The classes below are in `components.css`. Each snippet is the full markup the part
expects.

### Page header

A page's title, one line under it, and its actions on the right (they wrap under it on
a narrow screen). `.back` is an optional link above the title; `.eyebrow` an optional
small line above it.

```html
<a class="back" href="/machines">← Machines</a>
<header class="page-head">
  <div class="titles">
    <p class="eyebrow">This machine</p>
    <h1>Decisions</h1>
    <p class="sub">Every tool call OpenMoat decided today.</p>
  </div>
  <div class="actions">
    <a class="btn btn-ghost" href="/report">Report</a>
    <button class="btn btn-primary" type="button">Export</button>
  </div>
</header>
```

Section headings: `<h2 class="h2">` for a large section title, `<h3 class="h3">` for a
card's or a group's. `<span class="label">` is a small uppercase label, the same style
as `.eyebrow`.

### Buttons

```html
<button class="btn btn-primary" type="button">Protect them</button>
<a class="btn btn-ghost" href="/docs">Read the docs</a>
<button class="btn btn-ghost btn-sm" type="button">Small</button>
<button class="btn btn-primary" type="button" disabled>Not now</button>
```

`.btn` needs one of `.btn-primary` (the page's one main action) or `.btn-ghost` (the
others); add `.btn-sm` for a compact one. `disabled` or `aria-disabled="true"` dims it.

### Cards

```html
<div class="card">…</div>
<a class="card" href="/agents/codex">…</a>            <!-- lifts on hover -->
<p class="card-title">Codex</p>
<p class="card-sub">Hook installed · protected</p>
```

A grid of linked cards, each a bold name and one line:

```html
<div class="link-cards">
  <a class="card" href="/docs/install"><b>Install</b><span>One command per system.</span></a>
  <a class="card" href="/docs/policy"><b>Policy</b><span>What is denied and why.</span></a>
</div>
```

### Stat cards

A label, a big number and a small line, on a card:

```html
<div class="card stat">
  <span class="l">Calls decided</span>
  <span class="v">1,284</span>
  <span class="s">in the last 24 hours</span>
</div>
```

### Panel

A card with a title bar (title, and an optional `.meta` on the right) and a body. The
body of a panel holding a table is the table itself.

```html
<section class="panel">
  <div class="panel-bar">
    <h2 class="card-title">Held calls</h2>
    <span class="meta">3 waiting</span>
  </div>
  <div class="panel-body">…</div>
</section>
<p class="caption">Held calls expire after 10 minutes.</p>
```

`.caption` is a small muted line under a panel or a figure.

### Table

A grey header band with small uppercase labels and thin row dividers. `.num` right-aligns
a number column in the monospace font; `.tbl-wrap` lets a wide table scroll sideways on
a narrow screen instead of the page.

```html
<div class="tbl-wrap">
  <table class="tbl">
    <thead><tr><th>Call</th><th>Verdict</th><th class="num">Time</th></tr></thead>
    <tbody>
      <tr><td><code>git push</code></td><td><span class="pill allow">allow</span></td><td class="num">2 ms</td></tr>
    </tbody>
  </table>
</div>
```

### Status tiles

A soft tint with the label on the left and a big number on the right. Pick one status:
`.allow`, `.review`, `.deny`, `.info` or `.defer`.

```html
<div class="tiles">
  <div class="tile deny">Denied <b>12</b></div>
  <div class="tile review">Held for review <b>3</b></div>
  <div class="tile allow">Allowed <b>1,269</b></div>
</div>
```

### Verdict pills

A verdict or status in a small rounded label. Pick one of `.allow`, `.review`, `.deny`,
`.defer`, `.info`, or `.neutral` (the same look as `.defer`, for a status that is not a
verdict). `.dot` adds a dot in the pill's colour.

```html
<span class="pill deny"><span class="dot"></span>deny</span>
<span class="pill review">review</span>
<span class="pill neutral">2 agents</span>
```

### Chips

Filters or choices. The chosen chip carries `aria-pressed="true"` (a toggle button) or
`aria-selected="true"` (an option); `.count` is an optional number inside it.

```html
<div class="chips">
  <button class="chip" type="button" aria-pressed="true">All <span class="count">1,284</span></button>
  <button class="chip" type="button" aria-pressed="false">Denied <span class="count">12</span></button>
</div>
```

### Segmented tabs

A `role="tablist"` of `role="tab"` buttons, each naming its `role="tabpanel"` with
`aria-controls`. `tabs()` from `controls.js` handles clicks, the arrow keys, Home and
End, hides the other panels and opens the tab a link's `#id` names; a framework page
sets `aria-selected` and `hidden` itself.

```html
<div class="seg" role="tablist" aria-label="Period">
  <button role="tab" id="t-day" aria-controls="p-day" aria-selected="true">Day</button>
  <button role="tab" id="t-week" aria-controls="p-week" aria-selected="false" tabindex="-1">Week</button>
</div>
<div role="tabpanel" id="p-day" aria-labelledby="t-day">…</div>
<div role="tabpanel" id="p-week" aria-labelledby="t-week" hidden>…</div>
```

A tab list with `aria-orientation="vertical"` takes the up and down arrows instead. Each
change fires an `om:tab` event on the list, with the chosen tab's index in
`event.detail.index`.

### Command line

One command on a light surface, in a card or a table:

```html
<code class="cmd">openmoat allow --last</code>
```

### Tick list

```html
<ul class="ticks">
  <li>No account needed</li>
  <li>Nothing leaves this machine</li>
</ul>
```

### Terminal block

Dark in both themes. `.p` is the prompt (not selected with the text), `.dim` dimmed
text, `.hi` highlighted text, `.ok` success, `.deny`, `.review` and `.defer` a verdict;
`.pre` keeps a line's spaces.

```html
<div class="term">
  <div><span class="p">$ </span>openmoat why --last</div>
  <div class="deny">deny · read ~/.ssh/id_ed25519</div>
  <div class="dim">rule secrets-paths</div>
</div>
```

### Copy button

A button on a terminal block that copies its `data-copy` text; `copy()` from
`controls.js` wires it. It shows "Copied" with a tick in its `.copy-text` for a moment
(`data-done` is set meanwhile), or "Select and copy" where the clipboard is refused.

```html
<button class="copy" type="button" data-copy="brew install crocodile-labs/tap/openmoat"
        aria-label="Copy the install command">
  <span class="copy-text">Copy</span>
</button>
```

## Checks

```sh
pnpm --filter @openmoat/ui check     # this package
pnpm -w check                        # every package, through Turborepo
```

`scripts/check.mjs` fails when:

- the light and the dark theme do not name the same tokens, or a theme repeats a
  theme-independent token;
- a text colour is below 4.5:1 on a surface it sits on, in either theme (the pairs are
  listed in the script: body text and links on every surface, each status on its tint,
  button text on the button, terminal text on the terminal);
- `base.css` or `components.css` writes a colour directly, or names a token that
  `tokens.css` lacks;
- this README leaves out a token or a component class;
- `controls.js` does not load or lacks `tabs` or `copy`.

## Adding a part

1. Add its classes to `components.css`, using tokens for every colour, size and
   duration; add a token to `tokens.css`, in both themes, if none fits.
2. Document it here with its full markup, and every new token in its table.
3. Run `pnpm -w check`.
