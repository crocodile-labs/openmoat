# @openmoat/ui

OpenMoat's design system: the colours, type, spacing and motion of OpenMoat's screens,
and the parts they are built from, as plain CSS with three small DOM controls. The
website, the local console of `openmoat serve` and OpenMoat Cloud are to be built on it,
so all of them look and behave the same (ADR-151). None of them uses it yet: the site
moves into this repository next and switches to it then, and the console and Cloud are
built on it from the start.

The console, the sign-in pages, the account pages and Cloud share one CSS vocabulary of
short class names (`.btn`, `.btn2`, `.card`, `.pill.ok`, `.bn.warn`, `.code`, `.tbl`,
`tr.sel`, `.kv`, `.radio.on`, `.tg.off` and the rest), so every app's markup reads the
same. Larger parts (the sign-in card, the console shell, KPI tiles) have plain names of
their own. The website's own parts (page header, link cards, panels, chips, terminal
blocks) keep the names they had.

[`gallery/index.html`](gallery/index.html) shows every token and every part, each
labelled with where it is used, and rebuilds four full screens from the package's classes
alone (log in, verify, an account page with the seat banner, the console's page states).
Open it from disk to check a change.

The package is private and at version 0.0.0 until its first users are on it; it is not
on npm yet. Licence: MIT OR Apache-2.0.

## Why plain CSS

The parts are CSS classes over a set of CSS custom properties (the **tokens**), and the
markup each one expects is written out below. This was chosen over Web Components and
over components for one framework because:

- **Every user can take it as it is.** The Astro site writes the classes in its
  templates, a React console writes them in JSX (`className="btn2"`), and a page written
  by hand or generated in Rust writes them in HTML. Nothing has to be compiled, wrapped or
  rendered on a server first.
- **It needs no script and no dependency.** A page shows correctly before, or without,
  any JavaScript; the package adds nothing to a user's dependency tree.
- **Theming stays one switch.** Web Components with a shadow root would hide their
  insides from page styles, so every part would need its own way in for the theme; here
  `data-theme` on `<html>` changes every part at once.

Only three parts need a script (tab groups, copy buttons and the theme switch).
`controls.js` wires them for plain-HTML pages; a framework page keeps that state itself
and needs only the classes. React wrappers belong to the apps, not to this package.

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

### Theme

Light is the default theme. Set the theme on `<html>` before the page
paints, so it never flashes the wrong one; this inline script in `<head>` applies the
choice `theme()` stored, or else the system's setting:

```html
<script>
  try {
    var t = localStorage.getItem('openmoat-theme');
    if (t !== 'dark' && t !== 'light') t = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    document.documentElement.dataset.theme = t;
  } catch (e) {}
</script>
```

### Controls

Wire the tab groups, copy buttons and theme switches of a plain-HTML page:

```js
import { tabs, copy, theme } from '@openmoat/ui/controls';
tabs();
copy();
theme();
```

Each call wires only the elements it has not seen, so calling it again after new markup
arrives is safe. Each takes an optional root element to search under (default
`document`).

`theme()` wires every `[data-theme-toggle]` button: a click flips `data-theme` between
light and dark, keeps the choice in `localStorage` under `THEME_KEY`
(`openmoat-theme`; where storage is refused the choice lasts for the page), sets
`aria-pressed` to whether dark is on, and fires `om:theme` on `<html>`.

```html
<button class="icon-btn" type="button" data-theme-toggle aria-label="Dark theme">…</button>
```

### Fonts

Text is set in **Inter** everywhere (`--font` on the website, `--font-app` on the app's
surfaces), and the package ships it: `base.css` declares it with `@font-face` from the
files in `src/fonts/`, next to the CSS. A page that loads `base.css` (or `index.css`)
therefore gets Inter from its own origin. Its Content Security Policy needs only
`font-src 'self'`, and nothing is fetched from Google Fonts or any other host. A bundler
(Vite, Astro) copies the files it references and serves them with the page.

- **What is shipped:** four weights (400, 500, 600 and 700), upright, each in two subsets:
  Latin (about 24 KB a weight) and Latin Extended (about 36 KB). Each `@font-face` has a
  `unicode-range`, so a browser downloads a subset only when the page shows one of its
  characters; an English page needs only the Latin files. `font-display: swap` shows the
  system font until Inter arrives, so text is never invisible while it loads. Nothing is
  preloaded; a page may preload `inter-latin-400-normal.woff2` if it wants, and nothing else.
- **Fallback:** where Inter is missing, the stack falls back to the system's UI font
  (`system-ui`, `-apple-system`, `'Segoe UI'`, Roboto, `'Helvetica Neue'`, Arial). The
  gallery opens from `file://` and shows the shipped font.
- **Source:** the `.woff2` files are copied unchanged from the npm package
  `@fontsource/inter` **5.3.0** (`files/inter-latin-{400,500,600,700}-normal.woff2` and
  `files/inter-latin-ext-{400,500,600,700}-normal.woff2`), whose tarball has the integrity
  `sha512-RofMylZmjlJEfELXeNHFWBRcSs75rGU/6bV2S2jfnvv/3rPXPGe0LgUJTklcHZ9lM4OZmAVFhcJPnACfb91A3g==`.
  To check them, download that version (`npm pack @fontsource/inter@5.3.0`), compare the
  tarball's sha512 with this string, and compare the files byte for byte.
- **Licence:** Inter is © The Inter Project Authors, under the SIL Open Font License 1.1.
  The licence travels with the files (`src/fonts/LICENSE`). The OFL allows bundling the
  fonts with software of any licence; it forbids selling the fonts on their own, and
  using the name Inter for a modified version.
- **Monospace:** the package names the families but does not ship them. The website uses
  Geist Mono (`--mono`), the app's surfaces JetBrains Mono (`--mono-app`); an app loads
  them itself, for example with `import '@fontsource/jetbrains-mono/400.css'`.

`pnpm --filter @openmoat/ui check` fails on an `@font-face` URL that is not a `./fonts/`
file of this package, on one that names a missing file, on a remote `@import`, on a face
without `font-display: swap` or `unicode-range`, on a shipped file that no face uses, and
on a missing `LICENSE`.

## Tokens

Every token is a CSS custom property on `:root`: use it as `var(--name)`. Colours and
shadows have a light and a dark value; the rest are the same in both themes. The light
values are the app's; the dark values are the website's dark theme,
and for the app's new surfaces values derived from it. `scripts/check.mjs` holds the two
themes to the same names, every token to one definition, and every text colour to a
contrast of at least 4.5:1 on the surfaces it sits on in both themes (WCAG 2.x AA for
body text).

### Surfaces and lines

| Token | Light | Dark | Use |
|---|---|---|---|
| `--bg` | `#ffffff` | `#0f1115` | the website's page |
| `--bg-2` | `#f7f8fa` | `#13161b` | the app's page, grey content areas |
| `--surface` | `#ffffff` | `#171a20` | cards, the sidebar, the top bar |
| `--surface-2` | `#f3f4f6` | `#1e222a` | insets: command lines, tab tracks, hover |
| `--strip` | `#f9fafb` | `#13161b` | table header bands, the sign-in card's foot, key hints |
| `--row-selected` | `#eef7f2` | `#132a1f` | a selected table row (`tr.sel`) |
| `--line` | `#e4e7ec` | `#2a2f37` | a card's and a table frame's 1px border, dividers |
| `--line-2` | `#d0d5dd` | `#3a404a` | radio dots, dashed empty states |
| `--line-soft` | `#eaecf0` | `#23272e` | table row dividers, chart grid lines |
| `--button-line` | `#d0d5dd` | `#3a404a` | the 1px inset ring of a secondary button (`.btn2`) |
| `--button-ink` | `#344054` | `#d1d5db` | a secondary button's letters, and a pending primary's |
| `--control-ring` | `#d0d5dd` | `rgba(255, 255, 255, 0.16)` | the 1px inset ring of a field (`.in`), a select and the search field; the dashed "+ Filter" chip |
| `--menu-line` | `rgba(0, 0, 47, 0.15)` | `rgba(255, 255, 255, 0.1)` | a menu's separator (`.menu-sep`, `.shell-menu-div`) |
| `--th-bg` | `rgba(0, 0, 85, 0.024)` | `rgba(255, 255, 255, 0.03)` | a table's header row (`.tbl th`) |
| `--danger-soft` / `--danger-soft-ink` | `#fff7f8` / `#c3264c` | `#3b1220` / `#fda4af` | the danger button (`.btnd`): a pale red fill, red letters |
| `--sidebar` | `#f2f4f7` | `#0f1115` | the shell's grey sidebar and rail |
| `--sidebar-line` | `#e4e7ec` | `#2a2f37` | the sidebar's 1px edge, the line under its top row, the rail's dividers, the frame of Search and of the shell's marks |
| `--sidebar-field` | `#eaecf0` | `#1e222a` | a count's pill on a nav row, a mark in the switcher |
| `--sidebar-hover` | `#e4e7ec` | `#1e222a` | a sidebar row on hover |
| `--sidebar-selected` | `#e4e7ec` | `#262b33` | the current sidebar row |
| `--nav-selected` | `#efeff1` | `#262b33` | an open menu's button |
| `--nav-hover` | `#f5f5f6` | `#1e222a` | a menu item on hover, the switcher's current workspace |
| `--scrim` | `rgba(29, 41, 57, 0.2)` | `rgba(0, 0, 0, 0.5)` | the page behind a dialog, a drawer or the palette |

### Text

| Token | Light | Dark | Use |
|---|---|---|---|
| `--ink` | `#1d2939` | `#f3f4f6` | headings and main text |
| `--ink-2` | `#344054` | `#d1d5db` | body text, table cells, labels |
| `--muted` | `#667085` | `#9ca3af` | secondary text: a page's grey sentence (`.sub`), a detail row's label, a dialog's sub line (on a selected list row, `--quiet`; see Deviations) |
| `--quiet` | `#475467` | `#c4c9d1` | the quiet grey: `.btn2.quiet`, `.quiet-action`, a `.seg` choice not chosen |
| `--faint` | `#646a76` | `#9ca3af` | the least important text (not `#9ca3af`, see Deviations); on the page, cards, strips, `--surface-2`, a hovered list item, a selected row and the amber tint |

### Brand, actions and focus

| Token | Light | Dark | Use |
|---|---|---|---|
| `--accent` | `#1f7a4f` | `#5fd39a` | links, the current nav item, chosen states |
| `--accent-strong` | `#165c3b` | `#a7f0c9` | links on hover |
| `--accent-soft` | `#e7f5ee` | `#0f2e1f` | the chosen chip's fill, tick circles |
| `--accent-tint` | `#ecf6f0` | `#123323` | the current nav item's fill |
| `--accent-wash` | `#f6fbf8` | `#0f241a` | a chosen radio card, a done set-up step |
| `--accent-wash-line` | `#d7ecdf` | `#1d4a33` | a done set-up step's border |
| `--accent-line` | `#b7dfc9` | `#22553b` | the chosen chip's border |
| `--accent-halo` | `rgba(31, 122, 79, 0.1)` | `rgba(95, 211, 154, 0.18)` | the ring round the current set-up step |
| `--glow` | `rgba(31, 122, 79, 0.13)` | `rgba(95, 211, 154, 0.1)` | the green glow behind the sign-in card |
| `--button` | `#1f7a4f` | `#5fd39a` | the sign-in and set-up pages' green button (`.btn.lg`), the website's `.btn-primary`, the avatar |
| `--action` / `--action-hover` / `--on-action` | `#344054` / `#1d2939` / `#ffffff` | `#e4e7ec` / `#ffffff` / `#111827` | the console's primary button (`.btn`): its fill, on hover, its letters |
| `--action-off` / `--on-action-off` | `#eaecf0` / `#667085` | `#262b33` / `#9ca3af` | the console's primary, disabled (a pending one keeps `--button-ink` letters) |
| `--button-hover` | `#165c3b` | `#a7f0c9` | the primary button on hover |
| `--on-button` | `#ffffff` | `#052e16` | text on the primary button |
| `--focus` | `#0f6e8c` | `#7dd3fc` | the keyboard focus ring |
| `--logo-green` / `--logo-blue` | `#2f9a62` / `#2b7fb8` | same | the logo's body and water |
| `--logo-eye` / `--logo-pupil` | `#ffffff` / `#111827` | same | the logo's eyes |
| `--knob` | `#ffffff` | `#f3f4f6` | a switch's knob |

### Status and verdicts

Each status is a text colour, the tint it sits on and that tint's border; pills, banners,
tiles and state icons use the set. The classes call them `ok`, `warn`, `bad`, `info` and
`grey`; the tokens keep the verdict names.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--allow` / `--allow-bg` / `--allow-line` | `#067647` / `#ecfdf3` / `#abefc6` | `#86efac` / `#0f2e1f` / `#22553b` | ok, allowed, healthy |
| `--allow-dot` | `#17b26a` | `#86efac` | the dot of an ok pill (`.pill.ok .dot`) |
| `--review` / `--review-bg` / `--review-line` | `#a94e08` / `#fffaeb` / `#f6d8a8` | `#fcd34d` / `#33270d` / `#5c4415` | warn, held for review, a hold's countdown (not `#b45309`, see Deviations) |
| `--review-ink` | `#92400e` | `#fcd34d` | text on `--review-bg` in the shell: the "waiting" badge, the elevation line |
| `--deny` / `--deny-bg` / `--deny-line` | `#b42318` / `#fef3f2` / `#f3c6cf` | `#fda4af` / `#3b1220` / `#6b2236` | bad, denied, an error |
| `--deny-strong` / `--on-deny` | `#9f1239` / `#ffffff` | `#fecdd3` / `#1a0a0f` | the danger button on hover / its text |
| `--defer` / `--defer-bg` | `#4b5563` / `#f1f2f4` | `#d1d5db` / `#23272e` | grey, left to the agent, neutral |
| `--draft-line` | `#cbd5e1` | `#4b5563` | a dashed draft border for a host's own parts (`.tb` draws `--line-2` on `--bg-2`) |
| `--info` / `--info-bg` / `--info-line` | `#0f6e8c` / `#e6f2f8` / `#bfe0ee` | `#7dd3fc` / `#0e2a36` / `#1d4b5e` | information, silent machines |
| `--on-info` | `#ffffff` | `#0f1115` | text on `--info` (the workspace mark) |
| `--info-ink` | `#0c4a5e` | `#bae6fd` | an info callout's title on `--info-bg` (8.6:1 light, 11.4:1 dark) |
| `--avatar-1` … `--avatar-7` | `#be123c` `#7c3aed` `#4b5563` `#c2410c` `#1f7a4f` `#0f6e8c` `#111827` | the same, `--avatar-7` `#374151` | a person's avatar fill (`.avatar.a1` … `.a7`), picked from the name |
| `--on-avatar` | `#ffffff` | `#ffffff` | the initials on every avatar fill |

The avatar fills one by one: `--avatar-1` red, `--avatar-2` violet, `--avatar-3` grey,
`--avatar-4` orange, `--avatar-5` green, `--avatar-6` blue, `--avatar-7` ink; each keeps
4.5:1 under white initials.

### Charts and loading

| Token | Light | Dark | Use |
|---|---|---|---|
| `--chart` | `#0f6e8c` | `#4cb8d8` | a chart's main series |
| `--chart-2` | `#5aa7c2` | `#2b7f99` | the second series |
| `--chart-3` | `#b9dbe7` | `#1d4552` | the third series, or the track behind a bar |
| `--seg-deny` | `#e11d48` | `#fb7185` | a bar segment of denied calls |
| `--seg-review` | `#f79009` | `#fbbf24` | held for review; MCP calls in a session's Activity bar |
| `--seg-sandbox` | `#0f6e8c` | `#4cb8d8` | ran in a sandbox |
| `--seg-defer` | `#9ca3af` | `#6b7280` | left to the agent |
| `--seg-read` / `--seg-write` / `--seg-fetch` | `#2e90fa` / `#7a5af8` / `#0ba5ec` | `#53b1fd` / `#9b8afb` / `#36bffa` | a session's file reads, file writes and fetches (the Activity bar and its legend) |
| `--skeleton` / `--skeleton-hi` | `#eef0f3` / `#f7f8fa` | `#23272e` / `#2c313a` | a loading placeholder and its shimmer |

A chart segment's colour is never the only signal: always put its label and number
beside it.

### Command box and terminal

Both are dark in both themes. The command box (`.code`) is the app's; the terminal
block (`.term`) is the website's.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--code` | `#111827` | `#0b0f14` | the command box |
| `--code-raise` | `#1f2937` | `#1a1f27` | its copy button |
| `--code-line` | `#374151` | `#2f3541` | the copy button's border, its hover |
| `--code-fg` | `#e5e7eb` | same | its text |
| `--code-dim` | `#9ca3af` | same | a comment in it (`.d`) |
| `--code-prompt` | `#34d399` | same | the `$` prompt, "Copied" |
| `--term` | `#0f1419` | `#0a0d10` | the terminal's background |
| `--term-2` | `#0a0e12` | `#070a0c` | a darker band inside it |
| `--term-line` | `rgba(255, 255, 255, 0.09)` | `rgba(255, 255, 255, 0.1)` | its border and dividers |
| `--term-raise` | `rgba(255, 255, 255, 0.06)` | same | a button's fill on it |
| `--term-raise-2` | `rgba(255, 255, 255, 0.12)` | same | that fill on hover |
| `--term-fg` | `#e5e9ee` | same | its text |
| `--term-dim` | `#9aa4af` | same | dimmed text |
| `--term-focus` | `#7dd3fc` | same | the focus ring on it and on the command box |
| `--t-hi` | `#ffffff` | same | highlighted text |
| `--t-allow` | `#6ee7a8` | same | the prompt, success |
| `--t-deny` | `#fda4af` | same | a deny |
| `--t-review` | `#fcd34d` | same | a review |
| `--t-defer` | `#93c5fd` | same | a defer |

### Shadows

| Token | Light | Use |
|---|---|---|
| `--shadow-sm` | `0 1px 2px rgba(16, 24, 40, 0.04)` | a hairline lift |
| `--shadow` | two soft layers | the chosen segmented tab |
| `--shadow-lg` | `0 12px 32px …` with a 2px layer | panels, a card on hover |
| `--shadow-term` | `0 12px 32px rgba(16, 24, 40, 0.14)` | a terminal window over the page |
| `--shadow-card` | `0 1px 2px rgba(17, 24, 39, 0.03)` | cards, KPI tiles |
| `--shadow-raised` | `0 12px 32px rgba(17, 24, 39, 0.08)` | the sign-in card |
| `--shadow-popover` | `0 0 0 1px rgba(0, 9, 50, 0.12), 0 12px 60px rgba(0, 0, 0, 0.15), 0 12px 32px -16px rgba(0, 9, 50, 0.12)` | what floats over the page: every menu, picker list, sub-menu and toast |
| `--shadow-dialog` | the same value | a dialog, a drawer, the palette |
| `--shadow-modal` | `var(--shadow-dialog)` | the former name of a dialog's shadow |
| `--shadow-menu` | `var(--shadow-popover)` | the former name of a menu's shadow |
| `--shadow-palette` | `var(--shadow-dialog)` | the former name of the palette's shadow |

The elevation ladder is `--shadow-popover`, then `--shadow-dialog`: one soft shadow
today, each with its own 1px ring, so a menu or a dialog needs no border. The dark theme
uses a white ring and black layers of the same shapes.

### Type

| Token | Value | Use |
|---|---|---|
| `--font` | `Inter, system-ui, -apple-system, 'Segoe UI', …` | all text; inside the app's surfaces it points to `--font-app` |
| `--mono` | `'Geist Mono', ui-monospace, …` | code; inside the app's surfaces it points to `--mono-app` |
| `--font-app` | `Inter, system-ui, -apple-system, 'Segoe UI', …` | the app's text |
| `--mono-app` | `'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace` | the app's code |
The product has one type scale, the console boards', and nothing else: 12/16 small text
and a table head (500), 13/18 secondary text (an address under a name, a count, a
description) and a button's label (500), 14/20 body and a card title, 16/24 a short
confirm's title, 18/28 a dialog title, 20/26 a record's name, 24/32 a page title. Titles
are 600; an active tab, the current nav row and a form label are 600.
The older size names below all land on one of these sizes, so CSS written against them
follows the scale; new CSS uses `--text-body`, `--text-meta` and the title tokens.

| Token | Value | Use |
|---|---|---|
| `--text-xs` | `12px` | small labels, nav sections (was 11px) |
| `--text-tiny` | `12px` | key hints, the note under the sign-in card (was 11.5px) |
| `--text-meta` | `12px` | small text: badges, chips, KPI foot lines (12/16 with `--lh-meta`) |
| `--text-small` | `12px` | KPI labels, the copy button (was 12.5px) |
| `--text-secondary` / `--lh-secondary` | `13px` / `18px` | secondary text: `.meta`, `.sm` |
| `--text-button` | `13px` | a button's label (`.btn`, `.btn2`, `.btnd`, `.btnd2`; 500) |
| `--text-sm` | `14px` | the same as `--text-body` (was 13px) |
| `--text-body` | `14px` | the app's body: buttons, tables, menu items, inputs, banners (14/20 with `--lh-body`) |
| `--text-2xs` | `11.5px` | the boards' small-capitals heading of a toolbar filter's list |
| `--text-note` | `12.5px` | the boards' note under a set-up step, a list's footnote, a small switch's choice |
| `--text-cell` | `13.5px` | the boards' dense table cells (Agents) |
| `--text-md` | `14px` | the same as `--text-body` |
| `--text-lg` | `16px` | lead text |
| `--text-auth-title` | `20px` | the sign-in card's title, digit boxes |
| `--text-kpi` | `24px` | KPI values, device-code letters, a large sign-in title |
| `--h1` | `clamp(2.4rem, 1.6rem + 3.2vw, 3.75rem)` | a landing page's title (the website only) |
| `--h1-page` | `clamp(1.75rem, 1.4rem + 1.2vw, 2.1rem)` | the website's inner page title |
| `--h2` | `clamp(1.75rem, 1.3rem + 1.6vw, 2.4rem)` | the website's section title (`.section-title`) |

The scale, each size with its line height.
`test/type-scale.test.ts` in `@openmoat/console` pins these values, so they cannot
change unnoticed.

| Token | Value | Use |
|---|---|---|
| `--h1-app` / `--lh-h1-app` | `24px` / `32px` | `.h1`, the page title |
| `--weight-h1-app` / `--track-h1-app` | `600` / `-0.01em` | `.h1` |
| `--h-record` / `--lh-h-record` | `20px` / `26px` | `.h-record`, a record's name on its own page (600, -0.01em) |
| `--h2-app` / `--lh-h2-app` | `14px` / `20px` | `.h2` and `.st`, a section or card title (600) |
| `--weight-title` | `600` | every title: card, dialog, record, empty state |
| `--weight-strong` | `600` | the sign-in pages' and the website's buttons, an active tab, a table head, a form label, a badge |
| `--weight-button` | `500` | a button's label (`.btn`, `.btn2`, `.btnd`, `.btnd2`) |
| `--weight-pill` | `500` | a pill's word (`.pill`) |
| `--track-badge` | `0.01em` | a badge's letters (`.pill`) |
| `--text-lead` / `--lh-lead` | `14px` / `20px` | `.lead`, the line under an auth title; the 44px button and field |
| `--lh-body` | `20px` | body text, table cells, `.sub` (with `--text-body` 14px) |
| `--lh-meta` | `16px` | `.meta`, `.lbl`, pills, field hints (with `--text-meta` 12px) |
| `--text-kpi-app` / `--lh-kpi-app` | `20px` / `26px` | a number in the KPI strip |
| `--text-dialog-title` / `--lh-dialog-title` | `18px` / `28px` | a dialog's title (`.dialog-title`, 600) |
| `--text-dialog-title-sm` / `--lh-dialog-title-sm` | `16px` / `24px` | a narrow dialog's title (`.dialog.narrow`, a short confirm) |
| `--text-th` / `--weight-th` | `12px` / `500` | a table's header row (`.tbl th`), on `--th-bg` |
| `--lh-nav-label` | `16px` | a sidebar group's 12px label (`.nav-group-label`) |
| `--h1-setup` / `--lh-h1-setup` | `24px` / `32px` | a set-up page's title: the page title's size |
| `--weight-h1-setup` | `700` | a set-up page's title keeps the set-up boards' 700 |
| `--track-tight` | `-0.03em` | letter spacing of large titles |
| `--track-title` | `-0.02em` | `.h1`, KPI values |
| `--track-label` | `0.08em` | `.lbl`, table headers, nav sections |
| `--track-eyebrow` | `0.1em` | `.eyebrow` |

### Space, shape, sizes and layout

| Token | Value |
|---|---|
| `--space-1` … `--space-9` | `4px`, `8px`, `12px`, `16px`, `24px`, `32px`, `48px`, `64px`, `96px` |
| `--radius-xs` | `6px`: key hints, the copy button, the workspace mark |
| `--radius-sm` | `8px`: buttons, inputs, nav items |
| `--radius-md` | `10px`: banners, the command box, radio cards, toasts |
| `--radius` | `12px`: cards, panels, terminals, every menu, picker and dialog |
| `--radius-lg` | `14px`: the sign-in card |
| `--radius-pill` | `999px`: pills and chips |
| `--radius-card` | `12px`: a card (`.card`) |
| `--radius-dialog` | `12px`: a dialog (`.dialog`) |
| `--radius-table` | `8px`: a table's frame (`.tbl-frame`) |
| `--radius-menu` | `8px`: every menu, sub-menu, picker list and toast |
| `--radius-control` | `6px`: a field, a select, the search field, the sign-in pages' 44px button |
| `--radius-button` | `8px`: a button |
| `--radius-item` | `4px`: a row inside a menu |
| `--card-pad` | `24px`: inside a card |
| `--dialog-pad` | `24px`: inside a dialog |
| `--menu-pad` | `4px`: inside a menu, its rows inset |
| `--dialog-w` / `--dialog-w-wide` | `540px` / `720px`: a dialog, a wide one |
| `--dialog-w-narrow` / `--dialog-w-roomy` | `440px` / `600px`: a narrow dialog (a short confirm), a roomy one (a list of choices) |
| `--drawer-w` | `460px`: the drawer |
| `--detail-label` | `200px`: the label column of a record's read-only rows (`.kv`) |
| `--icon-sm` | `16px`: an icon in a menu row or a button |
| `--control-h` | `40px`: the website's 40px buttons (`.btn-primary`, `.btn-ghost`) |
| `--control-h-md` | `38px`: the older 38px buttons (no part uses it now) |
| `--btn-h` | `32px`: `.btn`, `.btn2`, `.btnd`, `.btnd2` |
| `--btn-h-action` | `36px`: `.action`, a page's main action, and a dialog's buttons |
| `--field-h` | `32px`: `.in`, `.select`, `.search` |
| `--control-h-lg` | `44px`: `.btn.lg`, `.in.lg` (sign-in and set-up) |
| `--head-row-h` | `44px`: a table header row |
| `--row-h` | `52px`: a table row with one line |
| `--row-h-two` | `64px`: a row with two lines (a name over its detail), at least |
| `--row-h-dense` | `36px`: a row of `.tbl.dense` |
| `--avatar-sm` | `24px`: a person's avatar beside their name (`.avatar.sm`) |
| `--tag-h` | `20px`: the dashed "Planned" tag (`.tb`) |
| `--mark-sm` … `--mark-xl` | `20px`, `24px`, `28px`, `32px`, `40px`: a workspace's mark (`.ws-mark`, `.md`, `.ml`, `.lg`, `.xl`) |

The mark sizes one by one: `--mark-sm` 20px (the sidebar), `--mark-md` 24px (the menu's
rows, the rail), `--mark-ml` 28px, `--mark-lg` 32px (the menu's head), `--mark-xl` 40px
(a page). A mark's corners are a quarter of its side and its letter 0.55 of it.
| `--nav-w` | `240px`: the sidebar |
| `--rail-w` | `64px`: the sidebar collapsed to its rail |
| `--nav-item-h` | `36px`: a nav row (radius `--radius-sm`) |
| `--nav-sub-h` | `32px`: a page's row inside a nav folder |
| `--top-bar-h` | `56px`: the top bar, and the sidebar's top row |
| `--menu-item-h` | `32px`: a row of every menu (`.menu-item`, `.shell-menu-item`, `.picker-option`) |
| `--auth-w` | `400px`: the sign-in card |
| `--page-max` | `1200px`: the width of `.wrap` |

The space tokens one by one: `--space-1` 4px, `--space-2` 8px, `--space-3` 12px,
`--space-4` 16px, `--space-5` 24px, `--space-6` 32px, `--space-7` 48px, `--space-8` 64px,
`--space-9` 96px.

### Motion

The product's motion: everything eases out on `--ease-out`, and only opacity and
transform move.

| Token | Value | Use |
|---|---|---|
| `--ease-out` | `cubic-bezier(0.16, 1, 0.3, 1)` | every open, close and hover |
| `--dur-exit` | `100ms` | a menu, picker list or sub-menu closing (a fade) |
| `--dur-hover` | `120ms` | hover and press colours |
| `--dur-pop` | `160ms` | a menu, popover, picker list or tooltip opening: fade in, `translateY(-4px) scale(.97)` to none (from `+4px` when it opens upward) |
| `--dur-fade` | `200ms` | a backdrop fading in; a toast dropping in |
| `--dur-slide` | `240ms` | the drawer sliding in from the right |
| `--dur-dialog` | `300ms` | a dialog opening: fade in, `translateY(5px) scale(.97)` to none |
| `--dur-1` | `150ms` | the website's hover and press |
| `--dur-2` | `300ms` | the website's card lifting, a pill popping in |
| `--dur-3` | `600ms` | a block rising into view |
| `--dur-loop` | `1.4s` | one pass of a shimmer or the top progress bar |
| `--ease` | `cubic-bezier(0.22, 1, 0.36, 1)` | the website's transitions and entrances |

`components.css` applies the open animations itself: `.shell-menu`, `.menu-list` and
`.picker-list` run `om-pop-in` (`om-pop-in-up` for a picker list with
`data-side="top"`), `.dialog` runs `om-dialog-in`, `.drawer` `om-drawer-in`, `.toast`
`om-toast-in`, and `.modal-backdrop`, `.drawer-backdrop` and `.palette-backdrop` fade in
(`om-fade`). A menu that is closing carries `data-state="closed"` until its 100ms
`om-pop-out` fade ends, and takes no clicks meanwhile; `@openmoat/console`'s
`usePresence` keeps it on the page for that fade, and removes it at once where nothing
animates. The website's entrances are `om-rise`, `om-pop`, `om-fade` and
`om-slide-right` (`animation: om-rise var(--dur-3) var(--ease) backwards`), and three
loops, `om-spin`, `om-shimmer` and `om-progress`. The loops run only under
`prefers-reduced-motion: no-preference`, and every animation and transition is turned
off under `prefers-reduced-motion: reduce`.

## Base

`base.css` sets box sizing, the body's font, 14/20 size and colours (antialiased),
makes every `button`, `input`, `select` and `textarea` take the text around it
(`font: inherit`, so no control falls back to the browser's Arial), links, the focus ring
(and no ring for focus a script moved, `:focus:not(:focus-visible)`), code fonts, and
adds two helpers:

```html
<main class="wrap">…</main>              <!-- a centred column, --page-max wide -->
<span class="sr-only">Opens in a new tab</span>   <!-- read by screen readers only -->
```

## The app's shared classes

The account pages and the console share one set of classes. "Used on" names where each
is used.

### Type and text: `.x` `.h1` `.h2` `.st` `.sub` `.meta` `.lead` `.sm` `.lbl` `.mono` `.step` `.tb`

Used on: every account and console page.

```html
<div class="x">                       <!-- the app's fonts (Inter, JetBrains Mono) and ink -->
  <span class="step">Upgrade · 1 of 5</span>      <!-- a dark step pill -->
  <span class="tb">Planned</span>                  <!-- a dashed tag for what is not built: 20px, 11px 500, quiet ink -->
  <h1 class="h1">Overview</h1>                     <!-- 24/32, 600 -->
  <h2 class="h2">Who counts as a developer</h2>    <!-- 15/22, 600: a card's title -->
  <h3 class="st">Waiting · 3</h3>                  <!-- the same, a second name -->
  <p class="sub">Every decision your machines made, in one place.</p>  <!-- 14/22 faint -->
  <span class="meta">Mon 30 Nov – today</span>     <!-- 12/18 faint -->
  <p class="sub lead">Enter the code we sent.</p>  <!-- 15/24: under an auth title -->
  <span class="sm">this month</span>               <!-- 12.5px muted -->
  <span class="sm faint">Sample data</span>        <!-- .faint: the least important text -->
  <span class="lbl">Invite link</span>             <!-- 12/18, 500, sentence case -->
  <span class="mono">maya-mbp</span>
</div>
```

`.x`, `.app-shell` and `.auth-page` set the app's base, 14/22 text in ink, and point
`--font` and `--mono` at the app's families, so every part inside them follows. Inside
them a link is its colour alone; a link in running text (one with no
class) underlines on hover. `.label` is the older 11px uppercase label; `.eyebrow` is
that label spaced a little wider, over a title (device authorisation, the console's page states).

### Layout: `.col` `.row` `.grid2` `.grid3` `.grid4`

Used on: every account and console page.

```html
<div class="col">…</div>     <!-- a column, 12px apart -->
<div class="row">…<span class="push">on the right</span></div>  <!-- a centred row, 12px apart -->
<div class="grid2">…</div>   <!-- two columns, 16px apart -->
<div class="grid3">…</div>   <!-- three columns, 16px apart -->
<div class="grid4">…</div>   <!-- four columns, 12px apart -->
```

`.grow` takes the free space in a row; `.push` pushes an item to the row's end. The
grids fall to one column under 720px.

### Buttons: `.btn` `.btn2` `.btnd` `.btnd2` `.dis`

Used on: every account and console page; the website's sign-in pages for the 38px secondary buttons.

```html
<button class="btn" type="button">Upgrade</button>              <!-- primary: dark grey, 32px -->
<button class="btn action" type="button">Invite team members</button>  <!-- a page's main action, 36px -->
<button class="btn2" type="button">Export</button>              <!-- secondary: a 1px inset ring -->
<button class="btnd" type="button">Delete organisation</button> <!-- danger: pale red fill, red letters -->
<button class="btnd2" type="button">Revoke token</button>       <!-- danger, a red ring -->
<button class="btn dis" type="button" aria-disabled="true">Not yet</button>
<button class="btn" type="button" aria-busy="true">Saving…</button>   <!-- pending -->
<button class="btn btn-block" type="button">Continue</button>  <!-- full width -->
<button class="btn2 quiet" type="button">Decline and open case</button>  <!-- ghost: no ring -->
<button class="btn lg" type="button">Continue</button>          <!-- the sign-in pages' green one, 44px -->
```

`.dis`, `disabled` or `aria-disabled="true"` dims a button (the console's primary turns grey instead). `aria-busy="true"` puts a
spinner before its label (it turns only when motion is allowed); keep the label, and
change it to say what is happening.

A button is 32px, 500 13px, with `--radius-button` (8px) corners and no border. The
primary one is the console's dark grey (`--action`); disabled, it turns to a grey fill
(`--action-off`) instead of dimming, and pending keeps that fill with dark letters. The
secondary one draws a 1px inset `--button-line` around `--button-ink` letters. `.action`
makes any of them 36px, a page's main action; a dialog's buttons are 36px too. Colours change in `--dur-hover` on
`--ease-out`. `.lg` is the
44px one of the sign-in and set-up pages. The website's 40px buttons are
`.btn.btn-primary` and `.btn.btn-ghost`; `.btn-sm` brings any of them to 32px:

```html
<button class="btn btn-primary" type="button">Continue ›</button>
<a class="btn btn-ghost" href="/docs">Read the docs</a>
<button class="btn btn-ghost btn-sm" type="button">Small</button>
```

### Card: `.card`

Used on: every account and console page.

```html
<div class="card col">
  <div class="row"><h2 class="h2">Who counts as a developer</h2><span class="sm push">this month</span></div>
  …
</div>
```

`--card-pad` (24px) of padding, `--radius-card` (12px) corners and a 1px `--line`
border, no shadow. `.card.flush` (or `.card-flush`) has no padding, for a table or rows
that run to its edges. `.card-title` is a card's 14/20 600 title; `.card-sub` the line
under it.

### Fields: `.field` `.in`

Used on: sign-up, log-in, forgot password, the account settings, the console's "Name your team".

```html
<div class="field">
  <div class="field-head"><label for="pw">Password</label><a href="/forgot">Forgot?</a></div>
  <input class="in" id="pw" type="password" aria-describedby="pw-hint">
  <span class="field-hint" id="pw-hint">15 characters or more.</span>
</div>
<div class="field">
  <span class="l" id="org-l">Organisation</span>
  <input class="in" aria-labelledby="org-l" aria-invalid="true" aria-describedby="org-e">
  <span class="field-error" id="org-e">Give your organisation a name.</span>
</div>
<div class="divider">or</div>
<label class="check"><input type="checkbox"> I agree to the terms.</label>
```

`.in` is 32px with 6px corners, no border but a 1px inset `--control-ring`, and a 2px
inset accent ring on focus; `.in.lg` is the 44px one of the sign-in pages. A label is
14/20 600 in ink. `aria-invalid="true"` turns its ring red. A label is `.field > label`
or `.field > .l`; `.field-head` puts a link or pill at its right. `.divider` is the "or"
line between two ways in; `.check` a check box with its text.

### Choice cards and switches: `.radio` `.on` `.dot` `.tg` `.off`

Used on: plan and billing choices, the account settings, the console's Policies and Organisation pages.

```html
<label class="radio"><input class="dot" type="radio" name="plan" checked> Teams</label>
<label class="radio"><input class="dot" type="radio" name="plan"> Business</label>
<div class="radio on"><span class="dot"></span> A static chosen card</div>

<button class="tg" type="button" role="switch" aria-checked="true" aria-label="Remote approvals"></button>
<button class="tg" type="button" role="switch" aria-checked="false" aria-label="Full command text"></button>
```

A radio card is chosen when it holds a checked input, or carries `.on`. A switch is on
unless it is `.off` or `aria-checked="false"`; its hit area reaches 44px tall.

### Pills: `.pill` with `.ok` `.warn` `.bad` `.info` `.grey`

Used on: every account and console page.

```html
<span class="pill ok">Teams free</span>
<span class="pill warn">4th · new</span>
<span class="pill bad">Failed</span>
<span class="pill info">Silent 26 h</span>
<span class="pill grey">Read-only</span>
<span class="pill ok xs">Teams</span>              <!-- 11px -->
<span class="pill deny"><span class="dot"></span>deny</span>
<span class="pill line">on the machine</span>     <!-- outlined, on white -->
```

A pill (a badge) is 20px, 500 12/16 (`--weight-pill`) with `--track-badge`. `.warn` writes in
`--review-ink` on its tint.

A status dot is the quieter form, an 8px dot before plain text:

```html
<span class="status-dot ok">Reporting</span>
<span class="status-dot warn">Waiting</span>
<span class="status-dot bad">Failed</span>
<span class="status-dot info">Silent</span>
```

The website's verdict names work too: `.allow` (as `.ok`), `.review` (as `.warn`),
`.deny` (as `.bad`), `.defer` and `.neutral` (as `.grey`). Inside a pill `.dot` is a
small dot in the pill's colour. The tint classes take effect on `.pill` and `.bn` only.

### Banners: `.bn` with `.warn` `.bad` `.info` `.ok`

Used on: the account pages' plan and billing notices, the console's page states, verify code.

```html
<div class="bn warn"><b>4 of 3 free developers.</b><span>Teams stays free up to 3.</span>
  <a class="btn btn-sm push" href="/upgrade">Upgrade</a></div>
<div class="bn info prose">Silent does not mean unprotected. …</div>
<div class="bn plain prose">Your machine is not affected. …</div>
```

A banner is a row in a status's tint with its border. `.prose` makes it running text
without a border (the console's page states); `.plain` is the grey strip; `.grey` the neutral tint.

### Command box: `.code` `.p` `.d` `.cp`

Used on: device authorised, the console's empty Machines page and page states, set-up, the account settings.

```html
<div class="code">
  <span class="code-text"><span class="p">$</span> openmoat doctor --accept</span>
  <button class="cp" type="button" data-copy="openmoat doctor --accept">Copy</button>
</div>
```

Dark in both themes. A command line is never wrapped inside a word or a flag: `.code-text`
(and the light `.cmd`) keep each line whole and scroll sideways when it is longer than
the box. In running text, `base.css` keeps every `<code>` (outside a `<pre>`) and `<kbd>`
on one line. `.p` is the prompt (not selected with the text), `.d` a comment;
`.code.lg` is the larger one of the empty Machines page. `copy()` wires `.cp`: it shows
"Copied" for a moment, or "Select and copy" where the clipboard is refused.

### Table: `.tbl` and `tr.sel`

Used on: the account pages' tables, every console list.

```html
<div class="tbl-wrap">
  <table class="tbl">
    <thead><tr><th>Person</th><th>Machine</th><th class="n">Events</th></tr></thead>
    <tbody>
      <tr><td>Maya R.</td><td class="mono">maya-mbp</td><td class="n">8,920</td></tr>
      <tr class="sel"><td>Sam O.</td><td class="mono">sam-thinkpad</td><td class="num">12</td></tr>
    </tbody>
  </table>
</div>
<p class="empty-row">No decisions yet.</p>
```

The table: a `--head-row-h` (44px) header on `--th-bg`, its sentence-case labels
`--text-th` (12px) at `--weight-th` (500); 14/20 cells in `--row-h` (52px) rows
(`.tbl.dense`: 36px; `tr.two`, a row with two lines, at least `--row-h-two`, 64px); a soft line between rows and none
under the last. `.tbl-frame` puts a table in a 1px `--line` frame with
`--radius-table` (8px) corners, outside a card. A row that opens a record is
`tr.row-link`: it highlights on hover and ends in a `.row-chev` cell with a 16px
chevron:

```html
<div class="tbl-frame"><table class="tbl"><tbody>
  <tr class="row-link"><td><a href="/machines/maya-mbp">maya-mbp</a></td><td class="row-chev">›</td></tr>
</tbody></table></div>
```

The rest of the table: `tr.sel` (or `aria-selected="true"`) marks the selected row; `.n`
right-aligns a number in tabular figures, `.num` in the monospace font; `.tbl-wrap` lets a
wide table scroll sideways on a narrow screen. `.empty-row` is the line a table shows
before it has rows.

### Definition list: `.kv`

Used on: the account pages, device authorisation, the console's page states.

```html
<dl class="kv"><dt>Plan</dt><dd>Teams</dd><dt>Billing email</dt><dd class="kv-unset">Not set</dd></dl>
<dl class="kv ruled" style="--kv-key: 120px"><dt>Client</dt><dd class="mono">openmoat 0.32.0</dd></dl>
```

A record's read-only rows (`DetailRows` in `@openmoat/console`): the label column is
`--detail-label` (200px), the label 14/20 in `--muted`, the value 14/20 in ink. A value
that is empty reads "Not set" in `.kv-unset` (muted), never a dash. Set `--kv-key` on the
list to narrow the column. `.ruled` adds the rules
above and below (device authorisation). Under 480px keys sit above their values.

### Tick and cross lists: `.tick` `.xl`

Used on: plan changes and the confirm dialogs of the account pages.

```html
<ul class="tick"><li>Teams stays free up to 3</li></ul>
<ul class="tick xl"><li>You lose access to this organisation</li></ul>
```

The mark is not read out by screen readers; the list's words carry the meaning. The
website's tick list in a soft circle is `.ticks`.

## Sign-in parts

### Sign-in page and card: `.auth-page` `.auth-card` `.auth-body` `.auth-foot` `.auth-note`

Used on: sign-up, log-in, forgot password, verify code, device authorisation, consent,
device authorised.

```html
<div class="auth-page">                   <!-- grey page, green glow, centred -->
  <div class="auth-card">                 <!-- 400px; .wide 460px, .xwide 860px -->
    <div class="auth-body">
      <div class="auth-head">
        <svg class="logo" …></svg>
        <h1 class="auth-title">Sign in to OpenMoat</h1>
        <p class="sub">Welcome back! Please sign in to continue.</p>
      </div>
      …
    </div>
    <div class="auth-foot">Don't have an account? <a href="/signup">Sign up</a></div>
  </div>
  <p class="auth-note">openmoat.dev/login</p>
</div>
```

`.auth-page.plain` drops the glow (device authorised). `.auth-title.lg` is the 26px title of
device authorisation. `.brand` is the logo with "OpenMoat" beside it.

The logo takes its colours from the tokens through its parts' classes:

```html
<svg class="logo" width="40" height="40" viewBox="0 0 64 64" aria-hidden="true">
  <circle class="logo-body" cx="32" cy="32" r="30"/>
  <circle class="logo-eye" cx="22" cy="24" r="8"/><circle class="logo-eye" cx="42" cy="24" r="8"/>
  <circle class="logo-pupil" cx="23" cy="25" r="4"/><circle class="logo-pupil" cx="43" cy="25" r="4"/>
  <path class="logo-water" d="M2 40 Q12 34 22 40 T42 40 T62 40 V62 H2Z"/>
</svg>
```

### Digit boxes: `.digits`

Used on: verify code, the account settings' code check.

```html
<fieldset class="digits">
  <legend class="sr-only">6-digit code</legend>
  <input aria-label="Digit 1" inputmode="numeric" maxlength="1">
  <input class="cur" aria-label="Digit 2" inputmode="numeric" maxlength="1">
  …
</fieldset>
```

Each box is 42 × 48. The box being typed in has a 2px green border, through
`.cur` or focus; that border is its focus mark.

### Device code: `.devcode`

Used on: device authorisation.

```html
<div class="devcode" role="img" aria-label="Code W D J B, M J H T">
  <span>W</span><span>D</span><span>J</span><span>B</span><span class="sep">-</span>
  <span>M</span><span>J</span><span>H</span><span>T</span>
</div>
```

## Console parts

### The shell: `.app-shell` `.skip-link` `.side-nav` `.side-top` `.side-brand` `.side-logo` `.side-product` `.side-btn` `.nav-scroll` `.nav-group` `.nav-group-label` `.nav-item` `.nav-label` `.nav-badge` `.nav-folder` `.nav-chev` `.nav-folder-list` `.nav-sub` `.nav-skel` `.ws-control` `.ws-button` `.ws-title` `.elev-line` `.top-bar` `.top-workspace` `.top-crumbs` `.top-actions` `.quiet-action` `.top-tools` `.top-search` `.top-icon` `.top-dot` `.top-avatar` `.ws-mark` `.avatar` `.main`

Used on: the console shell, open, collapsed and with an elevation.

```html
<a class="skip-link" href="#main">Skip to content</a>
<div class="app-shell">
  <nav class="side-nav" aria-label="Workspace">
    <div class="side-top">
      <a class="side-brand" href="/" aria-label="OpenMoat home"><span class="side-logo">…</span><span class="side-product">OpenMoat</span></a>
      <button class="side-btn" type="button" aria-label="Collapse sidebar">…</button>
    </div>
    <div class="nav-scroll">
      <div class="nav-group" role="group" aria-label="Home">
        <a class="nav-item" href="/" aria-current="page"><svg …></svg><span class="nav-label">Inbox</span><span class="nav-badge">6</span></a>
      </div>
      <div class="nav-group" role="group" aria-labelledby="g-team">
        <p class="nav-group-label" id="g-team">Team</p>
        <button class="nav-item nav-folder" type="button" aria-expanded="true" aria-controls="f-audit"><svg …></svg><span class="nav-label">Audit</span><span class="nav-chev">…</span></button>
        <div class="nav-folder-list" id="f-audit"><a class="nav-item nav-sub" href="/activity" aria-current="page"><span class="nav-label">Activity log</span></a></div>
      </div>
    </div>
    <div class="ws-control">
      <div class="elev-line" role="status">…<span><b>Admin</b> · 1 h 12 min left</span><button type="button">End now</button></div>
      <button class="ws-button" type="button" aria-haspopup="menu" aria-expanded="false"><span class="ws-mark plain md" aria-hidden="true">A</span>
        <span class="ws-name"><span class="ws-title">Acme Labs</span></span><span class="ws-chev">…</span></button>
    </div>
  </nav>
  <div class="app-body">
    <header class="top-bar">
      <button class="top-workspace" type="button" aria-label="Switch workspace" aria-haspopup="menu" aria-expanded="false">Acme Labs…</button>
      <div class="top-actions"><a class="quiet-action" href="/connect">…Protect a machine</a></div>
      <div class="top-tools">
        <button class="top-search" type="button" aria-label="Search, shortcut Command K">…<span>Search</span></button>
        <button class="top-icon" type="button" aria-label="Notifications, 5 unread">…<span class="top-dot" aria-hidden="true"></span></button>
        <button class="avatar md top-avatar a5" type="button" aria-label="Your profile: Maya R." aria-haspopup="menu" aria-expanded="false">MR</button>
      </div>
    </header>
    <main class="main" id="main" tabindex="-1">…</main>
  </div>
</div>
```

The sidebar is `--nav-w` (240px) on `--sidebar` (grey in the light theme), with a
`--sidebar-line` border on its right; its rows hover and select on `--sidebar-hover` and
`--sidebar-selected`. `.skip-link` is the first link on the page; it shows
only on keyboard focus and moves focus to the `.main` region. `.side-top` is the fixed
`--top-bar-h` (56px) row: `.side-brand` links home with the 24px `.side-logo` and the
`.side-product` name, and the 28px `.side-btn` collapses the sidebar; a hairline runs
under it. `.nav-scroll` scrolls the rows between the fixed top row and the fixed footer.
Rows sit in flat `.nav-group` groups, each named by a `.nav-group-label` (12px grey; the
first group has none). `.nav-item` rows are `--nav-item-h` (36px), 14px at weight 500,
radius 8, with a 16px icon; the current one carries `aria-current="page"` and the
`--nav-selected` fill. `.nav-folder` is a row that is a button (Governance, Audit): its
`.nav-chev` turns as it opens its `.nav-folder-list`, whose `.nav-sub` rows are
`--nav-sub-h` (32px), weight 400, without an icon. `.nav-badge` is the grey count on the
right. `.nav-skel` (with `.sec`) are the loading rows, made of `.skel` lines.

`.ws-control` is the footer. `.ws-button` is the workspace button: a `.ws-mark`, the
`.ws-name` holding the `.ws-title` (and in local mode the `.ws-sub` line "This machine ·
read-only"), and `.ws-chev`. `.elev-line` is the amber
just-in-time elevation line above it.

The top bar is `--top-bar-h` (56px) on `--bg` with a `--line` border under it.
`.top-workspace` is the workspace's name that opens the switcher, and `.top-crumbs` a
page's own 14px trail (`.sep` between, the title `aria-current="page"` at
weight 500), `.top-actions` the page's actions, and `.quiet-action` a quiet
text-and-icon action. `.top-tools` on the right holds `.top-search` (the 200px framed
"Search" button), the `.top-icon` bell with its `.top-dot`, and the
`.top-avatar` that opens the profile menu. `.main` is the page, 40px from the sides.

`.ws-mark` is a 20px workspace mark (`.md` 24px, `.ml` 28px, `.lg` 32px, `.xl` 40px, `.machine` this machine's
grey square, `.plain` the shell's quiet one: the letter on a framed white square). `.avatar` is a person's initials in a circle (`.sm` 24px beside a name,
`.md` 28px in the top bar), and `.a1`, `.a2`, `.a3`, `.a4`, `.a5`, `.a6` or `.a7` give it one of the
seven `--avatar-*` fills; the app
picks the fill from the person's name, so the same person always has the same colour
and people tell apart. The same seven classes on a `.ws-mark` give an organisation's
mark a fill picked from its name (`<span class="ws-mark a6">A</span>` for Acme Labs).
`.person` is the avatar with `.person-text`: the `.person-name`
in ink (also inside a link) and a `.meta` line under it.

```html
<span class="person"><span class="avatar sm a5" aria-hidden="true">MR</span>
  <span class="person-text"><span class="person-name">Maya R.</span><span class="meta">maya@acme.example</span></span></span>
```

`.top-note` is a host's quiet note after the breadcrumb ("Sample data"). `.kbd` is a key hint;
`.icon-btn` a 34px icon button (`.outline` the 30px framed one); `.help-link` the round
"?" beside a title, with a 44px hit area. Under 900px the sidebar sits above the page.

### The collapsed rail: `.app-shell[data-collapsed]` `.rail-btn` `.rail-dot` `.rail-div` `.rail-group`

The sidebar becomes a `--rail-w` (64px) rail with the same fixed top row and footer:
40px-wide `.rail-btn` icons (`.ws` the workspace mark in the footer), a row with a count
keeps a small `.rail-dot` (`.wait` amber), a folder's pages stand in its group, and groups are split by `.rail-div` inside a
`.rail-group`. A rail button's `data-tip` is drawn beside it on hover and keyboard focus;
its `aria-label` says the same, with the count.

```html
<div class="app-shell" data-collapsed>
  <nav class="side-nav" aria-label="Workspace">
    <div class="side-top"><button class="rail-btn" type="button" aria-label="Expand sidebar" data-tip="Expand sidebar">…</button></div>
    <div class="nav-scroll">
      <div class="rail-group" role="group" aria-label="Policy"><span class="rail-div"></span>
        <a class="rail-btn" href="/approvals" aria-label="Approvals · 3 waiting" data-tip="Approvals · 3 waiting">…<span class="rail-dot wait" aria-hidden="true"></span></a></div>
    </div>
    <div class="ws-control"><button class="rail-btn ws" type="button" aria-haspopup="menu" aria-label="Workspace: Acme Labs">…</button></div>
  </nav>
</div>
```

### The shell's menus: `.shell-menu` `.profile` `.shell-menu-head` `.shell-menu-title` `.shell-menu-meta` `.shell-menu-label` `.shell-menu-line` `.shell-menu-item` `.shell-menu-div` `.switcher` `.ws-row` `.ws-row-text` `.ws-row-name` `.ws-row-meta` `.ws-tick` `.ws-filter`

Used on: the workspace menu, the switcher, the profile menu, the local menu. White,
`--radius-menu` (8px) corners, `--menu-pad` (4px) inside, `--shadow-popover`,
`--menu-item-h` (32px) `.shell-menu-item` rows with `--radius-item` corners and 16px
icons (`.accent` for a row in the accent colour, `.static` for a row that is not a
control), `.shell-menu-div` separators in `--menu-line`, and `.shell-menu-label` a small
grey label over a group ("Workspaces"). Theme is one row, "Theme Light ›", that
opens a sub-menu (`.menu-sub-wrap`, below). `.bottom` anchors it above the
sidebar's footer, `.beside` beside the rail, `.profile` under the top bar's avatar and
`.switcher` under the workspace's name. A `.ws-row` (44px) holds its `.ws-row-text`: the
`.ws-row-name` and the `.ws-row-meta` line ("Teams · 6 members"), and `.ws-tick` marks
the current one; `.ws-filter` is the filter field at 7 workspaces or
more.

```html
<div class="shell-menu bottom" role="menu" aria-label="Workspace menu">
  <div class="shell-menu-head"><span class="ws-mark plain xl" aria-hidden="true">A</span>
    <span class="ws-row-text"><span class="shell-menu-title">Acme Labs</span><span class="shell-menu-meta">6 members</span></span></div>
  <div class="shell-menu-div" role="separator"></div>
  <ul role="none"><li role="none"><a class="shell-menu-item" role="menuitem" href="/acme-labs/settings">…Team settings</a></li></ul>
</div>
<div class="shell-menu switcher" role="menu" aria-label="Switch workspace">
  <div class="shell-menu-label" id="ws-switch">Workspaces</div>
  <input class="in ws-filter" type="search" aria-label="Filter workspaces">
  <ul role="group" aria-labelledby="ws-switch"><li role="none">
    <a class="shell-menu-item ws-row" role="menuitemradio" aria-checked="true" href="/acme-labs"><span class="ws-mark plain ml" aria-hidden="true">A</span>
      <span class="ws-row-text"><span class="ws-row-name">Acme Labs</span><span class="ws-row-meta">Teams · 6 members</span></span><span class="ws-tick">…</span></a></li></ul>
</div>
<div class="shell-menu profile" role="menu" aria-label="Your profile">
  <div class="shell-menu-head"><span class="avatar" aria-hidden="true">MR</span><span class="ws-row-text"><span class="shell-menu-title">Maya R.</span><span class="shell-menu-meta">maya@acme.example</span></span></div>
  <ul role="none"><li role="none"><a class="shell-menu-item" role="menuitem" href="/account/profile">…Profile</a></li>
    <li role="none"><a class="shell-menu-item" role="menuitem" href="/acme-labs/settings">…Settings</a></li></ul>
  <div class="shell-menu-item static">…Stop<span class="shell-menu-meta">Ctrl-C in the terminal</span></div>
</div>
```

### KPI tile: `.kpi` `.kpi-label` `.kpi-value` `.kpi-foot`

Used on: the overview, the empty Machines page, the account pages.

```html
<div class="grid4">
  <div class="kpi"><span class="kpi-label">Denied</span><span class="kpi-value bad">61</span>
    <span class="kpi-foot">never ran</span></div>
  <div class="kpi"><span class="kpi-label">Machines</span>
    <span class="kpi-value none" aria-label="no data yet">—</span><span class="kpi-foot">waiting for a machine</span></div>
</div>
```

`.kpi-value.bad` and `.warn` colour the number; `.none` is the dash of a tile with no
data yet. The website's larger stat card is `.card.stat` with `.l`, `.v` and `.s`.

### Charts: `.spark` `.bar-chart` `.bar` `.legend` `.progress`

Used on: the overview.

```html
<div class="spark" role="img" aria-label="Decisions, rising">
  <svg viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true">
    <path class="spark-area" d="M0 28 L50 20 L100 4 V32 H0Z"/>
    <path class="spark-line" d="M0 28 L50 20 L100 4"/>
  </svg>
</div>

<div class="legend"><span><span class="key"></span>allow + defer</span>
  <span><span class="key warn"></span>review</span><span><span class="key bad"></span>deny</span></div>
<div class="bar-chart" role="img" aria-label="Decisions per day">
  <span class="axis" style="top: -6px">9.4k</span>
  <div class="bar"><span class="bar-bad" style="height: 18px"></span>
    <span class="bar-warn" style="height: 8px"></span><span class="bar-ok" style="height: 90px"></span></div>
</div>
<div class="bar-labels"><span>Wed</span></div>

<span class="progress" role="progressbar" aria-valuenow="80" aria-valuemin="0" aria-valuemax="100">
  <span style="width: 80%"></span></span>
```

A sparkline is 32px tall in `--chart`; `.spark.bad` and `.spark.warn` recolour it. The
bar chart is 150px with grid lines every 50px; heights are the data, set inline.

### Status tiles, compact: `.tiles.compact`

Used on: the overview ("What needs attention").

```html
<div class="tiles compact">
  <a class="tile deny" href="/findings">Denied today <b>9</b></a>
</div>
```

### Empty state and state icon: `.empty` `.empty-title` `.state-icon`

Used on: the console's page states, the empty Machines page, forgot password.

```html
<div class="empty dashed">
  <span class="state-icon ok" aria-hidden="true"><svg …></svg></span>
  <h2 class="empty-title">Nothing is waiting for you</h2>
  <p>Held calls show here within a second.</p>
</div>
```

`.state-icon` is a 48px rounded square in a status tint (`.ok`, `.warn`, `.bad`,
`.info`, or grey); `.round` is the 44px circle of forgot password, `.lg` the 56px one of
the empty Machines page. An empty state is centred, 48px 24px of padding: the icon, a
14/20 600 `.empty-title`, one muted line at most 420px wide, and one action
(`.empty > .act`). `.empty.dashed` adds the dashed frame; `.empty.compact` is the tighter
one of "You don't have access". `@openmoat/console`'s `EmptyState` draws it.

### Loading: `.skel` `.skel-row` `.skel-tile` `.spin` `.topbar-progress`

Loading states are built from the same tokens and sizes.

```html
<div class="topbar-progress" role="progressbar" aria-label="Loading"></div>
<span class="spin" aria-hidden="true"></span> Waiting for maya-mbp…
<div class="skel-tile" aria-busy="true"><span class="skel short"></span><span class="skel num"></span><span class="skel"></span></div>
<div class="skel-row"><span class="skel"></span><span class="skel short"></span></div>
```

`.skel` is a 12px line (`.title` 20px, `.num` 26px, `.short` 30% wide); `.skel-row` is a
46px table row of them; `.skel-tile` a KPI tile's box. The shimmer, the spinner and the
2px top bar move only when the person has not asked for reduced motion. Put
`aria-busy="true"` on the region that is loading. `.topbar-progress` is fixed to the top
of the window; `.contained` keeps it inside a positioned box.

### Range picker: `.seg.outline`

Used on: the overview.

```html
<div class="seg outline" role="group" aria-label="Range">
  <button type="button" aria-pressed="false">24 hours</button>
  <button type="button" aria-pressed="true">7 days</button>
</div>
```

## Console controls

The parts the console's screens share, so the local console (`@openmoat/console`) and
OpenMoat Cloud's own pages look and work the same. `@openmoat/console` renders them from
React; a page written by hand uses the same markup.

### Page frame: `.page` `.page-snug` `.page-tight` `.page-top` `.grid6` `.grid-wide` `.grid-detail` `.grid4.wide` `.card-actions`

Used on: every console page.

```html
<div class="page">
  <div class="page-top">
    <div class="col"><h1 class="h1" tabindex="-1">Findings <a class="help-link" href="/docs" aria-label="Learn more">?</a></h1>
      <p class="sub">Calls your machines denied or held, grouped for review.</p></div>
    <div class="row push"><button class="btn2" type="button">Export CSV</button></div>
  </div>
  <div class="grid6">…six .kpi tiles…</div>
  <div class="grid-wide"><section class="card">chart</section><section class="card">attention</section></div>
</div>
```

`.page` is the column of a screen's sections, 16px apart (`.page-snug` 14px, `.page-tight`
12px). `.page-top` is the title row: the title and its line at the left, actions pushed
right. `.grid6` holds six KPI tiles (the overview); `.grid-wide` is the 2.1 : 1 pair of
the overview and Analytics; `.grid-detail` the 1.5 : 1 pair of
a session's detail; `.grid4.wide` four cards 16px apart. Under 1100px the pairs stack.
`.row.card-actions` is a card's text with its buttons beside it. Under 600px both it and
`.page-top` put the buttons under the text.
`.app-shell[data-collapsed]` is the sidebar collapsed to its icons, and `.ws-mark.personal`
the switcher's mark of a personal workspace: round and
neutral, so it never reads as a team's. A team's mark is `--info` blue, or another
status tint with `.ws-mark.ok`, `.ws-mark.warn`, `.ws-mark.bad` or `.ws-mark.grey`, so a
person in several teams tells them apart:

```html
<span class="ws-mark" aria-hidden="true">A</span>             <!-- a team, the default blue -->
<span class="ws-mark ok" aria-hidden="true">N</span>          <!-- a team in green -->
<span class="ws-mark personal" aria-hidden="true">M</span>    <!-- a Personal workspace -->
```

### Text helpers: `.small` `.strong` `.nowrap` `.clip` `.allow-text` `.deny-text` `.review-text` `.accent-text` `.plain-list` `.link-button`

`.small` is 12px; `.strong` weight 600; `.nowrap` keeps a line whole; `.clip` cuts one
line with an ellipsis (a cell with it is at most 300px wide). The four `-text` classes
colour a word in a status colour (Approvals' ✓ and ✕, Policies' "✓
stricter only"). `.plain-list` is a list with no bullets or indent; `.link-button` a
button that reads as a quiet link ("Hide when done", "See answered approvals →",
`.link-button.strong` the green one). For muted text use `.sm` or `.faint`; a `p.sm` has
no margin.

### Card variants: `.card-head` `.card-flush` `.card-bar` `.card-foot` `.state-card` `.skel-block`

Used on: Findings, Machines, Secrets, a session's detail, the console's page states.

```html
<section class="card card-flush">
  <div class="card-head"><div><h2 class="h2">Brokered on your machines</h2>
    <p class="sm">The agent sees a placeholder.</p></div></div>
  <table class="tbl">…</table>
  <p class="sm card-foot">Full record on the machine: <span class="mono">openmoat why &lt;id&gt;</span></p>
</section>
<section class="card card-flush"><div class="card-bar"><h2 class="h2">Decisions</h2>
  <span class="mono small push">178 allow</span></div>…</section>
<div class="card state-card" role="alert">…what happened, what still works, the next step…</div>
```

`.card-head` is a card's title row (a `.push` element sits at its right). `.card-flush`
drops the padding so a table runs to the edges; its first column gets 16px.
`.card-bar` is a ruled title strip, `.card-foot` a padded line under a table.
`.state-card` is the 28px card for an empty or error state; `.skel-block` a
card of skeleton lines while a section loads. In a `.kv`, each `dt` and `dd` pair may sit
in its own `div`.

### Table rows: `.tbl.tall` `.tbl.compact` `.cell-stack` `.cell-link` `.cell-check` `.row-fresh`

Used on: Findings, Machines, Sessions (50px rows), Live activity (44px rows).

```html
<table class="tbl tall"><tbody>
  <tr class="row-fresh"><td class="cell-check"><input type="checkbox" aria-label="Select"></td>
    <td><a class="cell-stack cell-link" href="/machines/maya-mbp"><span class="mono strong">maya-mbp</span>
      <span class="small faint">Maya R. · macOS 15</span></a></td>
    <td class="mono small clip">cargo test -p shop-api</td></tr>
</tbody></table>
```

`.row-fresh` tints a row that just arrived (Live activity, the set-up's first decisions).

### Toolbar and filters: `.toolbar` `.toolbar-wrap` `.toolbar-stack` `.toolbar-sep` `.filter` `.filter-strong` `.filter-sm` `.filter-count` `.select` `.search`

Used on: Findings, Machines, Agents, Sessions, Live activity.

```html
<div class="toolbar toolbar-wrap">
  <div class="chips" role="group" aria-label="Status">
    <button class="filter filter-strong" type="button" aria-pressed="true">Needs review <span class="filter-count">5</span></button>
    <button class="filter filter-strong" type="button" aria-pressed="false">All <span class="filter-count">23</span></button>
  </div>
  <span class="toolbar-sep" aria-hidden="true"></span>
  <button class="filter filter-sm" type="button" aria-pressed="true">All types</button>
  <label class="search"><svg …></svg><span class="sr-only">Search machines</span><input type="search" placeholder="Search machines or people"></label>
  <button class="select" type="button" aria-haspopup="menu">All protection ⌄</button>
</div>
```

`.filter` is the 8px chip: grey, the pressed one light blue, or solid blue with
`.filter-strong` (the first group on Findings and Sessions); `.filter-sm` the 30px one.
The website's round `.chip` stays for the site. `.select` is the select: a 32px
field with a 1px inset `--control-ring` and a 14px chevron. On a native `<select>` it keeps the browser's list, keyboard
and screen-reader support; wrap it in `.select-wrap` with the chevron icon after it:

```html
<span class="select-wrap"><select class="select" aria-label="Protection">…</select>
  <svg width="14" height="14" viewBox="0 0 24 24" aria-hidden="true">…</svg></span>
```

On a button, `.select` is a menu button that looks like a select, its chevron inside
(`.select.wide` the 170px one of Agents). `.search` is a 32px search field with
its icon (`.search.wide` fills the row). `.toolbar-wrap` wraps, `.toolbar-stack` stacks
its rows.

A filter that is not set yet is the dashed "+ Filter" chip, `.filter-chip`; once set
(`.set`) it shows its name and value, with a second button that clears it
(`FilterChip` in `@openmoat/console`):

```html
<button class="filter-chip" type="button">+ Status</button>
<span class="filter-chip set"><button type="button">Status: Failed</button><button type="button" aria-label="Clear Status">×</button></span>
```

### Tabs: `.tabs` `.tab`

Used on: Approvals, a session's detail, a machine's page, Policies.

```html
<div class="tabs" role="tablist" aria-label="Approvals">
  <button class="tab" type="button" role="tab" aria-selected="true">Waiting <span class="pill warn xs">2</span></button>
  <button class="tab" type="button" role="tab" aria-selected="false" tabindex="-1">Answered today 6</button>
</div>
<nav class="tabs" aria-label="Machine"><a class="tab" href="…" aria-current="page">Overview</a><a class="tab" href="…">Activity</a></nav>
```

The tabs are underlined: 36px, 14/20 500 in muted grey, 20px apart over a 1px `--line`;
the active one (`aria-selected="true"` or `aria-current="page"`) is 600 in ink with a 2px
ink underline.

### Tags and badges: `.rule-tag` `.pill.fixed` `.pill.sev-critical` `.live-badge` `.info-badge`

Used on: Live activity, Findings, a session's detail, Secrets.

```html
<span class="rule-tag">secrets-paths</span>
<span class="pill bad fixed">✕ deny</span>
<span class="pill sev-critical">Critical</span>
<span class="live-badge" role="status"><span class="dot" aria-hidden="true"></span>Streaming · 41 calls/min</span>
<span class="live-badge paused" role="status"><span class="dot" aria-hidden="true"></span>Paused · 3 new</span>
<span class="info-badge">No secret value ever reaches this console</span>
```

`.pill.fixed` gives every verdict the same 68px width in a timeline.

### Variants: `.kpi-value.info` `.kpi-value.ok` `.code.compact` `.code-line` `.cp.primary` `.bar-chart.tall` `.bar-labels.tall` `.bar-ok.soft` `.bar-value`

- `.kpi-value.info` and `.ok` colour a number blue or green (Machines' "Silent",
  MCP servers' "Through the gateway").
- `.code.compact` is the 40px command bar in a title row (Machines);
  `pre.code-text` holds several commands, one `.code-line` each; `.cp.primary` is the
  green Copy of Machines and the set-up's connect step.
- `.bar-chart.tall` with `.bar-labels.tall` is Analytics' 250px chart, each bar
  46px wide under its `.bar-value`; `.bar-ok.soft` is a lighter bar beside the largest.
- A `button.radio` is a choice card that is a button with `role="radio"`.

### Menu: `.menu` `.menu-list` `.menu-end` `.menu-item` `.menu-item-active` `.menu-check` `.menu-sep` `.menu-sub-wrap` `.menu-value` `.menu-chev` `.menu-sub` `.start`

Used on: "Mark 1 as reviewed ⌄" (Findings), the filter selects
(Machines, Agents, Sessions). The shell's own menus are `.shell-menu` (above).

```html
<span class="menu">
  <button class="select" type="button" aria-haspopup="menu" aria-expanded="true">All protection ⌄</button>
  <div class="menu-list" role="menu" aria-label="Protection" tabindex="-1">
    <button class="menu-item menu-item-active" type="button" role="menuitemradio" aria-checked="true">
      <span class="menu-check" aria-hidden="true">✓</span><span class="col"><span>All protection</span></span></button>
  </div>
</span>
```

`.menu-end` aligns the list to the button's right edge. The keyboard (arrows, Home, End,
Escape back to the button) is the page's to drive; `@openmoat/console`'s `Menu` does it.

A menu is `--menu-pad` (4px) inside, `--radius-menu` (8px), `--shadow-popover`; its
32px rows have `--radius-item` corners. `.menu-sep` is a 1px `--menu-line` separator
with 4px above and below. A row that opens a sub-menu sits in `.menu-sub-wrap`: its
current value in `.menu-value` and a `.menu-chev` chevron at the right, its list
`.menu-list.menu-sub` beside it (after it, or before it with `.start` when the menu is
at the window's right edge). ArrowRight, Enter or Space opens it; ArrowLeft or Escape
closes it and gives the row focus back; `SubMenu` in `@openmoat/console` does that.

```html
<div class="menu-sep" role="separator"></div>
<div class="menu-sub-wrap" role="none">
  <button class="shell-menu-item" type="button" role="menuitem" aria-haspopup="menu" aria-expanded="true">
    Theme<span class="menu-value">Light</span><span class="menu-chev" aria-hidden="true">›</span></button>
  <div class="menu-list menu-sub start" role="menu" aria-label="Theme">
    <button class="menu-item" type="button" role="menuitemradio" aria-checked="true"><span class="menu-check">✓</span>Light</button>
  </div>
</div>
```

### Select list: `.picker` `.picker-list` `.picker-head` `.picker-option` `.picker-text`

Used on: a fixed choice in a form (a role, a region, a retention period). `Picker` in
`@openmoat/console` draws it.

```html
<div class="picker">
  <button class="select" type="button" aria-haspopup="listbox" aria-expanded="true">Member ⌄</button>
  <div class="picker-list" role="listbox" data-side="bottom">
    <div class="picker-head">Role</div>
    <div class="picker-option active" role="option" aria-selected="true"><span class="picker-text"><span>Member</span><span class="meta">Sees every page</span></span></div>
  </div>
</div>
```

The list is fixed to the window, under its button, at least as wide as it; when there is
no room below it opens upward (`data-side="top"`). Rows are 32px; the active one is on
`--nav-hover`.

### Dialog: `.modal-backdrop` `.dialog` `.dialog-title` `.dialog-sub` `.dialog-body` `.dialog-actions`

Used on: every confirmation, New rule, the conflict review. `Dialog` and
`DialogActions` in `@openmoat/console` draw it.

```html
<div class="modal-backdrop">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="d-t" aria-describedby="d-s">
    <h2 class="dialog-title" id="d-t">Revoke token</h2>
    <p class="dialog-sub" id="d-s">The machine stops sending to Acme Labs.</p>
    <div class="dialog-body">…</div>
    <div class="dialog-actions"><button class="btn2" type="button">Cancel</button><button class="btnd" type="button">Revoke token</button></div>
  </div>
</div>
```

`--dialog-w` (540px) wide; `.dialog.narrow` `--dialog-w-narrow` (440px), a short confirm;
`.dialog.roomy` `--dialog-w-roomy` (600px), a list of choices; `.dialog.wide` `--dialog-w-wide` (720px); `--dialog-pad`
(24px) inside, `--radius-dialog` (12px), `--shadow-dialog`. Its title is 18/28 600 (a narrow one's 16/24), the
sub line 14/20 muted, the actions at the right: Cancel, then the one primary or danger
button. It opens in `--dur-dialog` (300ms) and its backdrop fades in `--dur-fade`.

### Drawer: `.drawer-backdrop` `.drawer` `.drawer-foot`

Used on: a finding, a log entry. `Drawer` in `@openmoat/console` draws it.

```html
<div class="drawer-backdrop"></div>
<aside class="drawer" role="dialog" aria-modal="true" aria-label="Finding">… <div class="drawer-foot">…</div></aside>
```

`--drawer-w` (460px) at the window's right, sliding in over `--dur-slide` (240ms);
`.drawer-foot` holds its buttons at the bottom.

### Toast: `.toast-stack` `.toast` `.toast-icon` `.toast-text` `.toast-title` `.toast-sub`

Used on: a change that saved, an undo. `Toast` and `ToastStack` in `@openmoat/console`
draw it.

```html
<div class="toast-stack" aria-live="polite">
  <div class="toast" role="status">
    <span class="toast-text"><span class="toast-title">Changes saved</span><span class="toast-sub">Machines pick it up within a minute.</span></span></div>
</div>
```

Dark (`--ink`, its words in `--surface`) at the window's top right, 20px under the top
bar, as wide as its words up to 400px, `--radius-md`, `--shadow-popover`; it drops in
over `--dur-fade` (200ms). A success shows its words alone; `.warn`, `.bad` and `.info`
show their icon before them.

### Command palette: `.palette-backdrop` `.palette` `.palette-input` `.palette-list` `.palette-group` `.palette-item` `.palette-item-active` `.palette-empty` `.palette-foot`

A 640px dialog over the dimmed page: a 52px search field, results in
groups (`.palette-group` labels), 40px `.palette-item` rows with an outline icon, the
title and a `.meta` line, the selected one in `--nav-hover` with an ↵ key hint, and a
`.palette-foot` of key hints. `.palette-empty` is the no-results state.

```html
<div class="palette-backdrop" role="presentation">
  <div class="palette" role="dialog" aria-modal="true" aria-label="Search">
    <div class="palette-input"><svg …></svg><input type="search" role="combobox" aria-label="Search pages, machines, sessions, rules or people" value="maya"><kbd class="kbd">esc</kbd></div>
    <div class="palette-list" role="listbox" aria-label="Results">
      <div role="group" aria-label="Machines"><div class="palette-group" aria-hidden="true">Machines</div>
        <div class="palette-item palette-item-active" role="option" aria-selected="true"><svg …></svg>
          <span>maya-mbp</span><span class="meta">Maya R.</span><kbd class="kbd">↵</kbd></div></div>
    </div>
    <div class="palette-empty" role="status"><svg …></svg><strong>No results for “northwind-db”</strong>
      <span>Search looks at pages, machines, sessions, rules and people you can see in Acme Labs.</span></div>
    <div class="palette-foot"><span><kbd class="kbd">↑</kbd><kbd class="kbd">↓</kbd> move</span><span><kbd class="kbd">↵</kbd> open</span></div>
  </div>
</div>
```

## Website parts

These are the website's own parts.

### Page header

```html
<a class="back" href="/machines">← Machines</a>
<header class="page-head">
  <div class="titles">
    <p class="eyebrow">This machine</p>
    <h1>Decisions</h1>
    <p class="sub">Every tool call OpenMoat decided today.</p>
  </div>
  <div class="actions"><a class="btn btn-ghost" href="/report">Report</a></div>
</header>
<h2 class="section-title">A section title</h2>
<h3 class="h3">A group title</h3>
```

`.page-head .sub` keeps the website's 15px lead line. `.section-title` is the website's
large section title (it was `.h2` before the app's `.h2` took the name).

### Link cards, stat card, panel

```html
<div class="link-cards">
  <a class="card" href="/docs/install"><b>Install</b><span>One command per system.</span></a>
</div>
<div class="card stat"><span class="l">Calls decided</span><span class="v">1,284</span><span class="s">in 24 hours</span></div>
<section class="panel">
  <div class="panel-bar"><h2 class="card-title">Held calls</h2><span class="meta">3 waiting</span></div>
  <div class="panel-body">…</div>
</section>
<p class="caption">Held calls expire after 10 minutes.</p>
<p class="card-title">Codex</p><p class="card-sub">Hook installed · protected</p>
```

### Status tiles

```html
<div class="tiles">
  <div class="tile deny">Denied <b>12</b></div>
  <div class="tile review">Held <b>3</b></div>
  <div class="tile allow">Allowed <b>1,269</b></div>
  <div class="tile info">Sandboxed <b>40</b></div>
  <div class="tile defer">Left to the agent <b>8</b></div>
</div>
```

### Chips

```html
<div class="chips">
  <button class="chip" type="button" aria-pressed="true">All <span class="count">1,284</span></button>
</div>
```

### Segmented tabs

A `role="tablist"` of `role="tab"` buttons, each naming its `role="tabpanel"` with
`aria-controls`. `tabs()` handles clicks, the arrow keys, Home and End, hides the other
panels and opens the tab a link's `#id` names; a framework page sets `aria-selected` and
`hidden` itself. Each change fires `om:tab` on the list with the index in
`event.detail.index`; a vertical list (`aria-orientation="vertical"`) takes the up and
down arrows.

`.seg` is the segmented control: a 2px grey group of 28px choices (the group
is 32px), the chosen one white with a hairline. It also takes a `role="group"` of
`aria-pressed` buttons; `.seg-n` is a count after a choice's label.

```html
<div class="seg" role="tablist" aria-label="Period">
  <button role="tab" id="t-day" aria-controls="p-day" aria-selected="true">Day</button>
  <button role="tab" id="t-week" aria-controls="p-week" aria-selected="false" tabindex="-1">Week</button>
</div>
<div role="tabpanel" id="p-day" aria-labelledby="t-day">…</div>
<div role="tabpanel" id="p-week" aria-labelledby="t-week" hidden>…</div>
```

### Command line, tick list, terminal block, copy button

```html
<code class="cmd">openmoat allow --last</code>
<ul class="ticks"><li>No account needed</li></ul>
<div class="term">
  <div><span class="p">$ </span>openmoat why --last</div>
  <div class="deny">deny · read ~/.ssh/id_ed25519</div>
  <div class="dim">rule secrets-paths</div>
</div>
<button class="copy" type="button" data-copy="brew install crocodile-labs/tap/openmoat"
        aria-label="Copy the install command"><span class="copy-text">Copy</span></button>
```

In a terminal, `.p` is the prompt, `.dim` dimmed text, `.hi` highlighted text, `.ok`
success, `.deny`, `.review` and `.defer` a verdict, and `.pre` keeps a line's spaces.
`.copy` is the copy button on a terminal; `copy()` shows "Copied" with a tick in its
`.copy-text`.

## Accessibility

- **Focus.** Every interactive class shows a 2px `--focus` ring for the keyboard
  (`:focus-visible`), on the command box and the terminal in `--term-focus`. Focus a
  script moves (to a heading after navigation) shows none (`:focus:not(:focus-visible)`).
  The digit boxes' 2px green border is their focus mark.
- **Contrast.** Every text colour is at least 4.5:1 on what it sits on, in both themes
  (`scripts/check.mjs`).
- **Hit areas.** The switch (`.tg`) and the help link reach 44px through an invisible
  margin, and the shell's menu rows are 44px (`--menu-item-h`). The others are
  below 44px, and the package keeps those sizes (all are above WCAG 2.2's 24px
  minimum): buttons 32px (`.btn`, `.btn2`, `.btnd`, `.btnd2`), fields and selects 36px,
  the search field 32px, the segmented control 32px (28px choices inside a 2px group),
  the 40px buttons and workspace control, nav rows and the sidebar's search 30px, the sidebar's icon
  buttons 28px, the avatar and icon button 34px, the framed icon button 30px, the copy button
  (`.cp`) 30px, the range picker's buttons 30px, `.btn.btn-sm` 32px. Give these room
  between them on touch screens.
- **Motion.** The spinner, the shimmer and the top bar run only under
  `prefers-reduced-motion: no-preference`; under `reduce` every animation and
  transition stops.

## Deviations from the reference design

Where a reference value could not be reproduced as a reusable, accessible part, the package
uses the nearest token:

- **Muted text** is the boards' `#667085`, except on a selected list row
  (`--nav-selected`), where it is 4.33:1: that row's meta takes `--quiet` (`#475467`).
- **Faint text** is `#646a76`, not the reference `#9ca3af` (2.54:1 on white): the
  palette's placeholder, the note under the sign-in card, KPI foot lines, chart axis
  labels, a machine's kind, the "or" divider. It is 4.76:1 on a hovered list item
  (`--nav-hover`) and 4.94:1 on `--surface-2`, where `#6b7280` was 4.24:1 and 4.39:1.
  The dash of an empty KPI tile is also `--faint`, not `#d1d5db`.
- **The amber** (`--review`) is `#a94e08`, not the reference `#b45309`: a held call's
  countdown sits on a hovered or chosen list item, where `#b45309` is 4.40:1 and
  `#a94e08` 4.87:1.
- **A comment in the command box** (`.code .d`) is `#9ca3af`, not `#6b7280`, which is
  3.67:1 on `#111827`.
- **A switch that is off** (`.tg.off`) is `--faint`, not `#d1d5db`, which is 1.47:1 on
  white, below the 3:1 a control needs to be seen.
- **The sign-in card's padding** sits on `.auth-body`, with the foot strip after it; the
  cards that have no foot (verify code, device authorisation) also use `.auth-body`.
- **One value per part where the reference differs slightly:** the verify-code notice uses `.bn.warn.prose` (radius 10px, the reference 8px); device authorisation's
  Deny button is `.btnd2` (pink border; the reference's is grey); the OAuth buttons on
  log-in are `.btn2` (13.5px; the reference's 14px); the overview's range picker's
  frame radius is 9px.
- **Short class names scoped to where they are used:** `.ok`, `.warn`, `.bad`, `.info`
  and `.grey` tint `.pill` and `.bn` (and colour `.kpi-value`, `.spark`, `.legend .key`,
  `.state-icon` and `.ws-mark`), not any element; nothing else uses them.
- **A Personal workspace's mark** is a round accent circle with the person's initials,
  so in the workspace menu the shape tells it apart from every team's square.
- **A field's focus** keeps the 2px `--focus` ring as well as the green border
  and halo, so the keyboard's place is never shown by a faint tint alone.
- **Links in the app** carry no underline; a link in running text
  underlines on hover, and every link has the focus ring.

What changed for the parts that share a name with the app's classes, so a host's
pages match them without their own overrides: `.h1` is 24/32 600 (was 28px 700); `.sub`
is 14/22 in `--faint`; `.lbl` is 12/18 500 in sentence case (the uppercase label is
`.label`); `.btn` and its kin are 32px, 500 14px, 6px corners (the website's 40px buttons
are `.btn.btn-primary` and `.btn.btn-ghost`, unchanged); `.card` has 8px corners and no
shadow; `.in` is 36px; `.pill` is 20px 500; `.tbl` has a 36px header of 12px sentence-case
labels on white and 44px rows of 14/22; `.seg` is a 2px grey group; the app's
body is 14/22.

## Checks

```sh
pnpm --filter @openmoat/ui check     # this package
pnpm -w check                        # every package, through Turborepo
```

`scripts/check.mjs` fails when:

- the light and the dark theme do not name the same tokens, a theme repeats a
  theme-independent token, or a token is defined twice;
- a text colour is below 4.5:1 on a surface it sits on, in either theme (the pairs are
  listed in the script: text on every surface and strip, each status on its tint and on
  a card, button text on each button, the command box and the terminal);
- `base.css` or `components.css` writes a colour directly, names a token that
  `tokens.css` lacks, sets a token again (other than the app's font tokens), uses an ID
  selector, or uses `!important` outside the reduced-motion switch and the hidden tab
  panel;
- this README leaves out a token or a component class;
- `gallery/index.html` leaves out a token or a component class, fetches anything from
  the network, or writes a colour directly;
- `controls.js` does not load or lacks `tabs`, `copy` or `theme`.

## Adding a part

1. Use the existing short class name when there is one. Add its classes to
   `components.css`, using tokens for every colour, size and duration; add a token to
   `tokens.css`, in both themes, if none fits.
2. Document it here with its full markup and where it is used, and every new token in its
   table.
3. Show it in `gallery/index.html`, labelled with where it is used.
4. Run `pnpm -w check`.
