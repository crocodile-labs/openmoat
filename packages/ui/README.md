# @openmoat/ui

OpenMoat's design system: the colours, type, spacing and motion of OpenMoat's screens,
and the parts they are built from, as plain CSS with three small DOM controls. The
website, the local console of `openmoat serve` and OpenMoat Cloud are to be built on it,
so all of them look and behave the same (ADR-151). None of them uses it yet: the site
moves into this repository next and switches to it then, and the console and Cloud are
built on it from the start.

The source of truth for every part is the design canvas. Its console, sign-in and Cloud
boards (`Acct-*`, `Console-*`, `Web-*`, `Setup-*`) share one CSS vocabulary, and this
package uses **the boards' own class names** for it (`.btn`, `.btn2`, `.card`, `.pill.ok`,
`.bn.warn`, `.code`, `.tbl`, `tr.sel`, `.kv`, `.radio.on`, `.tg.off` and the rest), so a
board's markup and an app's markup read the same. Parts the boards draw with inline
styles (the sign-in card, the console shell, KPI tiles) have plain names of their own.
The website's parts that are not on those boards (page header, link cards, panels, chips,
terminal blocks) keep the names they had.

[`gallery/index.html`](gallery/index.html) shows every token and every part, each
labelled with its board, and rebuilds four boards from the package's classes alone
(Web-LogIn, Web-Verify, Acct-1-1-SeatBanner, Console-States). Open it from disk next to
the canvas to compare.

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

Light is the default and is the boards' theme. Set the theme on `<html>` before the page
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
values are the boards'; the dark values are the site's dark theme (Site-DesignSystem),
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
| `--line` | `#e5e7eb` | `#2a2f37` | borders and dividers |
| `--line-2` | `#d1d5db` | `#3a404a` | inputs, radio dots, dashed empty states |
| `--line-soft` | `#f0f1f3` | `#23272e` | table row dividers, chart grid lines |
| `--sidebar` | `#f7f7f5` | `#13161b` | the shell's quiet sidebar and rail |
| `--sidebar-line` | `#ececea` | `#23272e` | the sidebar's hairline, the rail's dividers |
| `--sidebar-field` | `#efefed` | `#1e222a` | the "Search ⌘K" field |
| `--nav-selected` | `#ebebea` | `#262b33` | the selected nav row, an open menu's button |
| `--nav-hover` | `#f0f0ee` | `#1e222a` | a nav row or menu item on hover, menu dividers |

### Text

| Token | Light | Dark | Use |
|---|---|---|---|
| `--ink` | `#111827` | `#f3f4f6` | headings and main text |
| `--ink-2` | `#374151` | `#d1d5db` | body text, table cells, labels |
| `--muted` | `#5f6673` | `#9ca3af` | secondary lines (the boards' `#6b7280`, see Deviations) |
| `--quiet` | `#4b5563` | `#c4c9d1` | the boards' quiet grey: `.btn2.quiet`, `.quiet-action`, a `.seg` choice not chosen |
| `--faint` | `#646a76` | `#9ca3af` | the least important text (the boards' `#9ca3af`, see Deviations); on the page, cards, strips, `--surface-2`, a hovered list item, a selected row and the amber tint |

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
| `--button` | `#1f7a4f` | `#5fd39a` | the primary button, the avatar |
| `--button-hover` | `#165c3b` | `#a7f0c9` | the primary button on hover |
| `--on-button` | `#ffffff` | `#052e16` | text on the primary button |
| `--focus` | `#0f6e8c` | `#7dd3fc` | the keyboard focus ring |
| `--logo-green` / `--logo-blue` | `#2f9a62` / `#2b7fb8` | same | the logo's body and water |
| `--logo-eye` / `--logo-pupil` | `#ffffff` / `#111827` | same | the logo's eyes |
| `--knob` | `#ffffff` | `#f3f4f6` | a switch's knob |

### Status and verdicts

Each status is a text colour, the tint it sits on and that tint's border; pills, banners,
tiles and state icons use the set. The boards call them `ok`, `warn`, `bad`, `info` and
`grey`; the tokens keep the verdict names.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--allow` / `--allow-bg` / `--allow-line` | `#1f7a4f` / `#e7f5ee` / `#b7dfc9` | `#86efac` / `#0f2e1f` / `#22553b` | ok, allowed, healthy |
| `--review` / `--review-bg` / `--review-line` | `#a94e08` / `#fdf3e1` / `#f6d8a8` | `#fcd34d` / `#33270d` / `#5c4415` | warn, held for review, a hold's countdown (the boards' `#b45309`, see Deviations) |
| `--review-ink` | `#92400e` | `#fcd34d` | text on `--review-bg` in the shell: the "waiting" badge, the elevation line |
| `--deny` / `--deny-bg` / `--deny-line` | `#be123c` / `#fde8ec` / `#f3c6cf` | `#fda4af` / `#3b1220` / `#6b2236` | bad, denied, an error |
| `--deny-strong` / `--on-deny` | `#9f1239` / `#ffffff` | `#fecdd3` / `#1a0a0f` | the danger button on hover / its text |
| `--defer` / `--defer-bg` | `#4b5563` / `#f1f2f4` | `#d1d5db` / `#23272e` | grey, left to the agent, neutral |
| `--draft-line` | `#cbd5e1` | `#4b5563` | a dashed draft border for a host's own parts (`.tb` draws `--line-2` on `--bg-2`, as the Final boards do) |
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
| `--seg-review` | `#f59e0b` | `#fbbf24` | held for review |
| `--seg-sandbox` | `#0f6e8c` | `#4cb8d8` | ran in a sandbox |
| `--seg-defer` | `#9ca3af` | `#6b7280` | left to the agent |
| `--skeleton` / `--skeleton-hi` | `#eef0f3` / `#f7f8fa` | `#23272e` / `#2c313a` | a loading placeholder and its shimmer |

A chart segment's colour is never the only signal: always put its label and number
beside it.

### Command box and terminal

Both are dark in both themes. The command box (`.code`) is the boards'; the terminal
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
| `--shadow-modal` | `0 20px 50px rgba(17, 24, 39, 0.1)` | a payment form over the page (Acct-1-3, Acct-3-3) |
| `--shadow-dialog` | `0 30px 70px rgba(17, 24, 39, 0.3)` | a confirm dialog (Acct-4-3, Acct-8-2) |
| `--shadow-menu` | `0 6px 24px rgba(17, 24, 39, 0.1)` with a 1px ring | the shell's menus (F-0-2, F-0-6) |
| `--shadow-palette` | `0 16px 48px rgba(17, 24, 39, 0.18)` with a 1px ring | the command palette (F-0-5) |

The dark theme uses black shadows of the same shapes.

### Type

| Token | Value | Use |
|---|---|---|
| `--font` | `Inter, system-ui, -apple-system, 'Segoe UI', …` | all text; inside the app's surfaces it points to `--font-app` |
| `--mono` | `'Geist Mono', ui-monospace, …` | code; inside the app's surfaces it points to `--mono-app` |
| `--font-app` | `Inter, system-ui, -apple-system, 'Segoe UI', …` | the boards' text |
| `--mono-app` | `'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace` | the boards' code |
| `--text-xs` | `11px` | labels, table headers, nav sections |
| `--text-tiny` | `11.5px` | key hints, badges, the note under the sign-in card |
| `--text-meta` | `12px` | KPI foot lines, pills |
| `--text-small` | `12.5px` | `.sm`, KPI labels, the copy button |
| `--text-sm` | `13px` | field labels, chips |
| `--text-body` | `14px` | the app's body: buttons, tables, banners (the boards' 14/22 with `--lh-body`) |
| `--text-md` | `14px` | inputs, `.sub`, nav items |
| `--text-lg` | `16px` | lead text |
| `--text-auth-title` | `20px` | the sign-in card's title, digit boxes |
| `--text-kpi` | `26px` | KPI values, device-code letters, a large sign-in title |
| `--h1` | `clamp(2.4rem, 1.6rem + 3.2vw, 3.75rem)` | a landing page's title |
| `--h1-page` | `clamp(1.75rem, 1.4rem + 1.2vw, 2.1rem)` | the website's inner page title |
| `--h2` | `clamp(1.75rem, 1.3rem + 1.6vw, 2.4rem)` | the website's section title (`.section-title`) |

The app's type scale is the Final boards' (SPEC §4), each size with its line height.
`test/type-scale.test.ts` in `@openmoat/console` pins these values, so they cannot drift
from the boards unnoticed.

| Token | Value | Use |
|---|---|---|
| `--h1-app` / `--lh-h1-app` | `22px` / `30px` | `.h1`, the page title |
| `--weight-h1-app` / `--track-h1-app` | `600` / `-0.01em` | `.h1` |
| `--h2-app` / `--lh-h2-app` | `15px` / `22px` | `.h2` and `.st`, a section or card title (600) |
| `--text-lead` / `--lh-lead` | `15px` / `24px` | `.lead`, the line under an auth title; the 44px button and field |
| `--lh-body` | `22px` | body text, table cells, `.sub` (with `--text-body` 14px) |
| `--lh-meta` | `18px` | `.meta`, `.lbl`, pills, field hints (with `--text-meta` 12px) |
| `--text-kpi-app` / `--lh-kpi-app` | `20px` / `28px` | a number in the KPI strip |
| `--text-dialog-title` / `--lh-dialog-title` | `17px` / `24px` | a dialog's title |
| `--h1-setup` / `--lh-h1-setup` | `28px` / `36px` | a set-up page's title (F-3-1, F-4-15), 600 like `.h1` |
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
| `--radius-md` | `10px`: banners, the command box, radio cards |
| `--radius` | `12px`: cards, panels, terminals |
| `--radius-lg` | `14px`: the sign-in card |
| `--radius-pill` | `999px`: pills and chips |
| `--control-h` | `40px`: the website's 40px buttons (`.btn-primary`, `.btn-ghost`) |
| `--control-h-md` | `38px`: the older boards' buttons (no part uses it now) |
| `--btn-h` | `32px`: `.btn`, `.btn2`, `.btnd`, `.btnd2`, `.search` |
| `--field-h` | `36px`: `.in`, `.select` |
| `--control-h-lg` | `44px`: `.btn.lg`, `.in.lg` (sign-in and set-up) |
| `--head-row-h` | `36px`: a table header row |
| `--row-h` | `44px`: a table row |
| `--row-h-dense` | `36px`: a row of `.tbl.dense` |
| `--avatar-sm` | `24px`: a person's avatar beside their name (`.avatar.sm`) |
| `--tag-h` | `20px`: the dashed "Planned" tag (`.tb`) |
| `--mark-sm` … `--mark-xl` | `20px`, `24px`, `28px`, `32px`, `40px`: a workspace's mark (`.ws-mark`, `.md`, `.ml`, `.lg`, `.xl`) |

The mark sizes one by one: `--mark-sm` 20px (the sidebar), `--mark-md` 24px (the menu's
rows, the rail), `--mark-ml` 28px, `--mark-lg` 32px (the menu's head), `--mark-xl` 40px
(a page). A mark's corners are a quarter of its side and its letter 0.55 of it.
| `--nav-w` | `248px`: the sidebar |
| `--rail-w` | `56px`: the sidebar collapsed to its rail |
| `--nav-item-h` | `30px`: a nav row |
| `--top-bar-h` | `44px`: the top bar |
| `--menu-item-h` | `44px`: a row of the shell's menus (a 44px target) |
| `--auth-w` | `400px`: the sign-in card |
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
| `--dur-loop` | `1.4s` | one pass of a shimmer or the top progress bar |
| `--ease` | `cubic-bezier(0.22, 1, 0.36, 1)` | every transition and animation |

`components.css` defines keyframes for entrances, `om-rise`, `om-pop`, `om-fade` and
`om-slide-right` (`animation: om-rise var(--dur-3) var(--ease) backwards`), and three
loops, `om-spin`, `om-shimmer` and `om-progress`. The loops run only under
`prefers-reduced-motion: no-preference`, and every animation and transition is turned
off under `prefers-reduced-motion: reduce`.

## Base

`base.css` sets box sizing, the body's font, size and colours, links, the focus ring
(and no ring for focus a script moved, `:focus:not(:focus-visible)`), code fonts, and
adds two helpers:

```html
<main class="wrap">…</main>              <!-- a centred column, --page-max wide -->
<span class="sr-only">Opens in a new tab</span>   <!-- read by screen readers only -->
```

## The boards' shared style block

The `Acct-*` and `Console-*` boards carry one `<style>` block; each class below renders
as it does there. "Boards" names where each is used.

### Type and text: `.x` `.h1` `.h2` `.st` `.sub` `.meta` `.lead` `.sm` `.lbl` `.mono` `.step` `.tb`

Boards: every Acct-* and Console-* board.

```html
<div class="x">                       <!-- the app's fonts (Inter, JetBrains Mono) and ink -->
  <span class="step">Upgrade · 1 of 5</span>      <!-- a dark step pill -->
  <span class="tb">Planned</span>                  <!-- a dashed tag for what is not built: 20px, 11px 500, quiet ink -->
  <h1 class="h1">Overview</h1>                     <!-- 22/30, 600 -->
  <h2 class="h2">Who counts as a developer</h2>    <!-- 15/22, 600: a card's title -->
  <h3 class="st">Waiting · 3</h3>                  <!-- the same, the boards' name -->
  <p class="sub">Every decision your machines made, in one place.</p>  <!-- 14/22 faint -->
  <span class="meta">Mon 30 Nov – today</span>     <!-- 12/18 faint -->
  <p class="sub lead">Enter the code we sent.</p>  <!-- 15/24: under an auth title -->
  <span class="sm">this month</span>               <!-- 12.5px muted -->
  <span class="sm faint">Sample data</span>        <!-- .faint: the least important text -->
  <span class="lbl">Invite link</span>             <!-- 12/18, 500, sentence case -->
  <span class="mono">maya-mbp</span>
</div>
```

`.x`, `.app-shell` and `.auth-page` set the boards' base, 14/22 text in ink, and point
`--font` and `--mono` at the app's families, so every part inside them follows. Inside
them a link is its colour alone, as on the boards; a link in running text (one with no
class) underlines on hover. `.label` is the older 11px uppercase label; `.eyebrow` is
that label spaced a little wider, over a title (Web-Authorize, Console-States).

### Layout: `.col` `.row` `.grid2` `.grid3` `.grid4`

Boards: every Acct-* and Console-* board.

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

Boards: every Acct-* and Console-* board; Web-* for the 38px secondary buttons.

```html
<button class="btn" type="button">Upgrade</button>              <!-- primary, 32px -->
<button class="btn2" type="button">Export</button>              <!-- secondary -->
<button class="btnd" type="button">Delete organisation</button> <!-- danger -->
<button class="btnd2" type="button">Revoke token</button>       <!-- danger, outlined -->
<button class="btn dis" type="button" aria-disabled="true">Not yet</button>
<button class="btn" type="button" aria-busy="true">Saving…</button>   <!-- pending -->
<button class="btn btn-block" type="button">Continue</button>  <!-- full width -->
<button class="btn2 quiet" type="button">Decline and open case</button>  <!-- no border -->
<button class="btn lg" type="button">Continue</button>          <!-- 44px, 15px -->
```

`.dis`, `disabled` or `aria-disabled="true"` dims a button. `aria-busy="true"` puts a
spinner before its label (it turns only when motion is allowed); keep the label, and
change it to say what is happening.

A button is 32px, 500 14px, with 6px corners (the Final boards' `.btn`); `.lg` is the
44px one of the sign-in and set-up boards. The website's 40px buttons are
`.btn.btn-primary` and `.btn.btn-ghost`; `.btn-sm` brings any of them to 32px:

```html
<button class="btn btn-primary" type="button">Continue ›</button>
<a class="btn btn-ghost" href="/docs">Read the docs</a>
<button class="btn btn-ghost btn-sm" type="button">Small</button>
```

### Card: `.card`

Boards: every Acct-* and Console-* board.

```html
<div class="card col">
  <div class="row"><h2 class="h2">Who counts as a developer</h2><span class="sm push">this month</span></div>
  …
</div>
```

16px 20px of padding, 8px corners and a hairline border, no shadow (the Final boards).
`.card.flush` (or `.card-flush`) has no padding, for a table or rows that run to its
edges. `.card-title` and `.card-sub` are the website's card title and line.

### Fields: `.field` `.in`

Boards: Web-SignUp, Web-LogIn, Web-Forgot, Acct-7-*, Acct-9-2, Console-NameYourTeam.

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

`.in` is 36px with 6px corners and a soft green ring on focus; `.in.lg` is the 44px one
of the sign-in boards. A label is 14px, 500. `aria-invalid="true"` turns its border red. A label is `.field > label`
or `.field > .l`; `.field-head` puts a link or pill at its right. `.divider` is the "or"
line between two ways in; `.check` a check box with its text.

### Choice cards and switches: `.radio` `.on` `.dot` `.tg` `.off`

Boards: Acct-1-2, Acct-4-1, Acct-9-*, Console-Policies, Console-Organisation.

```html
<label class="radio"><input class="dot" type="radio" name="plan" checked> Teams</label>
<label class="radio"><input class="dot" type="radio" name="plan"> Business</label>
<div class="radio on"><span class="dot"></span> As drawn on a board</div>

<button class="tg" type="button" role="switch" aria-checked="true" aria-label="Remote approvals"></button>
<button class="tg" type="button" role="switch" aria-checked="false" aria-label="Full command text"></button>
```

A radio card is chosen when it holds a checked input, or carries `.on`. A switch is on
unless it is `.off` or `aria-checked="false"`; its hit area reaches 44px tall.

### Pills: `.pill` with `.ok` `.warn` `.bad` `.info` `.grey`

Boards: every Acct-* and Console-* board.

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

A pill is 20px, 500 12/18. `.warn` writes in `--review-ink` on its tint, as the boards do.

The website's verdict names work too: `.allow` (as `.ok`), `.review` (as `.warn`),
`.deny` (as `.bad`), `.defer` and `.neutral` (as `.grey`). Inside a pill `.dot` is a
small dot in the pill's colour. The tint classes take effect on `.pill` and `.bn` only.

### Banners: `.bn` with `.warn` `.bad` `.info` `.ok`

Boards: Acct-1-1, Acct-3-2, Acct-4-4, Acct-5-2, Console-States, Web-Verify.

```html
<div class="bn warn"><b>4 of 3 free developers.</b><span>Teams stays free up to 3.</span>
  <a class="btn btn-sm push" href="/upgrade">Upgrade</a></div>
<div class="bn info prose">Silent does not mean unprotected. …</div>
<div class="bn plain prose">Your machine is not affected. …</div>
```

A banner is a row in a status's tint with its border. `.prose` makes it running text
without a border (Console-States); `.plain` is the grey strip; `.grey` the neutral tint.

### Command box: `.code` `.p` `.d` `.cp`

Boards: Web-Authorized, Console-EmptyMachines, Console-States, Setup-Easy-2, Acct-9-*.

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
`.code.lg` is the larger one of Console-EmptyMachines. `copy()` wires `.cp`: it shows
"Copied" for a moment, or "Select and copy" where the clipboard is refused.

### Table: `.tbl` and `tr.sel`

Boards: Acct-1-1, Acct-2-1, Acct-6-1, Acct-7-4, Acct-9-1, every Console-* list.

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

The Final boards' table: a 36px header of 12px, 500, sentence-case labels in the faint
grey; 14/22 cells in 44px rows (`.tbl.dense`: 36px); a soft line between rows and none
under the last. `tr.sel` (or `aria-selected="true"`) marks the selected row; `.n`
right-aligns a number in tabular figures, `.num` in the monospace font; `.tbl-wrap` lets a
wide table scroll sideways on a narrow screen. `.empty-row` is the line a table shows
before it has rows.

### Definition list: `.kv`

Boards: Acct-2-1, Acct-6-2, Acct-9-*, Web-Authorize, Console-States.

```html
<dl class="kv"><dt>Plan</dt><dd>Teams</dd><dt>Next invoice</dt><dd>1 Jan</dd></dl>
<dl class="kv ruled" style="--kv-key: 120px"><dt>Client</dt><dd class="mono">openmoat 0.32.0</dd></dl>
```

The key column is 170px; set `--kv-key` on the list to change it. `.ruled` adds the rules
above and below (Web-Authorize). Under 480px keys sit above their values.

### Tick and cross lists: `.tick` `.xl`

Boards: Acct-1-2, Acct-4-2, Acct-4-3, Acct-8-*.

```html
<ul class="tick"><li>Teams stays free up to 3</li></ul>
<ul class="tick xl"><li>You lose access to this organisation</li></ul>
```

The mark is not read out by screen readers; the list's words carry the meaning. The
website's tick list in a soft circle is `.ticks`.

## Sign-in parts

### Sign-in page and card: `.auth-page` `.auth-card` `.auth-body` `.auth-foot` `.auth-note`

Boards: Web-SignUp, Web-LogIn, Web-Forgot, Web-Verify, Web-Authorize, Web-Consent,
Web-Authorized.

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

`.auth-page.plain` drops the glow (Web-Authorized). `.auth-title.lg` is the 26px title of
Web-Authorize. `.brand` is the logo with "OpenMoat" beside it.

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

Boards: Web-Verify, Acct-7-2.

```html
<fieldset class="digits">
  <legend class="sr-only">6-digit code</legend>
  <input aria-label="Digit 1" inputmode="numeric" maxlength="1">
  <input class="cur" aria-label="Digit 2" inputmode="numeric" maxlength="1">
  …
</fieldset>
```

Each box is 42 × 48. The box being typed in has the boards' 2px green border, through
`.cur` or focus; that border is its focus mark.

### Device code: `.devcode`

Board: Web-Authorize.

```html
<div class="devcode" role="img" aria-label="Code W D J B, M J H T">
  <span>W</span><span>D</span><span>J</span><span>B</span><span class="sep">-</span>
  <span>M</span><span>J</span><span>H</span><span>T</span>
</div>
```

## Console parts

### The shell: `.app-shell` `.side-nav` `.side-top` `.side-btn` `.side-count` `.nav-search` `.nav-scroll` `.nav-sec` `.nav-item` `.nav-label` `.nav-badge` `.nav-tag` `.nav-skel` `.ws-control` `.ws-button` `.elev-line` `.top-bar` `.top-crumbs` `.top-actions` `.quiet-action` `.ws-mark` `.avatar` `.main`

Boards: the Final design's chapter 0 (F-0-1 Shell, F-0-3 Collapsed, F-0-4 Elevation).

```html
<div class="app-shell">
  <nav class="side-nav" aria-label="Workspace">
    <div class="side-top">
      <button class="side-btn" type="button" aria-label="Collapse sidebar">…</button><span class="grow"></span>
      <a class="side-btn" href="/acme-labs/notifications" aria-label="Notifications, 5 unread">…<span class="side-count" aria-hidden="true">5</span></a>
      <button class="side-btn" type="button" aria-label="New" aria-haspopup="menu" aria-expanded="false">…</button>
    </div>
    <button class="nav-search" type="button" aria-label="Search, shortcut Command K">…<span>Search</span><kbd>⌘K</kbd></button>
    <div class="nav-scroll">
      <button class="nav-sec first" type="button" aria-expanded="true"><span>Home</span>…</button>
      <a class="nav-item" href="/" aria-current="page"><svg …></svg><span class="nav-label">Inbox</span><span class="nav-badge">6</span></a>
      <a class="nav-item nav-sub" href="/analytics/usage"><span class="nav-label">Usage</span></a>
      <button class="nav-sec" type="button" aria-expanded="false"><span>Control</span>…<span class="nav-badge wait">3</span></button>
      <a class="nav-item" href="/groups"><svg …></svg><span class="nav-label">Groups</span><span class="nav-tag">Business</span></a>
    </div>
    <div class="ws-control">
      <div class="elev-line" role="status">…<span><b>Admin</b> · 1 h 12 min left</span><button type="button">End now</button></div>
      <div class="ws-control-row">
        <button class="ws-button" type="button" aria-haspopup="menu" aria-expanded="false"><span class="ws-mark" aria-hidden="true">A</span>
          <span class="ws-name">Acme Labs</span><span class="ws-chev">…</span></button>
        <a class="side-btn" href="https://openmoat.dev/docs/" aria-label="Help">…</a>
      </div>
    </div>
  </nav>
  <div class="app-body">
    <header class="top-bar">
      <nav class="top-crumbs" aria-label="Breadcrumb"><a href="/">Acme Labs</a><span class="sep">/</span><span aria-current="page">Inbox</span></nav>
      <div class="top-actions"><a class="quiet-action" href="/connect">…Protect a machine</a></div>
    </header>
    <main class="main">…</main>
  </div>
</div>
```

The sidebar is 248px on `--sidebar`, with a `--sidebar-line` hairline; the top bar 44px
on `--bg`, with no border. The top row holds 28px `.side-btn` icon buttons (collapse, the
bell with its `.side-count`, New); `.nav-search` is the 30px "Search ⌘K" field. A
`.nav-sec` section label is a 12px sentence-case button that folds its rows (`.first`
has the smaller top margin); a folded one shows its waiting sum. `.nav-item` rows are
30px, 14px at weight 400; the current one carries `aria-current="page"` and only the soft
`--nav-selected` fill, with no bar and no bold. `.nav-sub` indents a child row,
`.nav-badge` is a 12px grey count, `.nav-badge.wait` the amber "waiting" one, and
`.nav-tag` the plan a row needs; when a row is short of room the tag shrinks (cut with
an ellipsis, its `title` naming the plan) and the label stays whole up to three quarters
of the row, so "Emergency access" beside "Enterprise" reads in full at 248px. `.nav-skel` (with `.sec`) are the loading rows, made of
`.skel` lines. `.nav-scroll` scrolls the sections while the top row, search and the
bottom `.ws-control` stay. In the control, `.ws-button` is the 40px workspace button
(`.ws-name`, `.ws-sub` for local mode's "This machine · read-only", `.ws-chev`), and
`.elev-line` the amber just-in-time elevation line above it. `.top-crumbs` is the 14px
breadcrumb (`.sep` between, the title `aria-current="page"` at weight 500),
`.top-actions` the right side, and `.quiet-action` a quiet text-and-icon action.

`.ws-mark` is a 20px workspace mark (`.md` 24px, `.ml` 28px, `.lg` 32px, `.xl` 40px, `.machine` this machine's
grey square). `.avatar` is a person's initials in a circle. `.avatar.sm` is the 24px one
beside a name, and `.a1`, `.a2`, `.a3`, `.a4`, `.a5`, `.a6` or `.a7` give it one of the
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

`.top-note` is a host's quiet note after the breadcrumb ("Sample data"); the top bar's
right side stays for the page's actions. `.kbd` is a key hint;
`.icon-btn` a 34px icon button (`.outline` the 30px framed one); `.help-link` the round
"?" beside a title, with a 44px hit area. Under 900px the sidebar sits above the page.

### The collapsed rail: `.app-shell[data-collapsed]` `.rail-btn` `.rail-count` `.rail-div` `.rail-group`

Board: F-0-3. The sidebar becomes a 56px rail: 36×30 `.rail-btn` icons (`.ws` the
workspace mark at the bottom), each count kept as a `.rail-count` (`.wait` amber), sections
split by `.rail-div` inside a `.rail-group`. A rail button's `data-tip` is drawn beside it
on hover and keyboard focus; its `aria-label` says the same.

```html
<div class="app-shell" data-collapsed>
  <nav class="side-nav" aria-label="Workspace">
    <button class="rail-btn" type="button" aria-label="Expand sidebar" data-tip="Expand sidebar">…</button>
    <div class="rail-group"><span class="rail-div"></span>
      <a class="rail-btn" href="/approvals" aria-label="Approvals · 3 waiting" data-tip="Approvals · 3 waiting">…<span class="rail-count wait" aria-hidden="true">3</span></a></div>
    <button class="rail-btn ws" type="button" aria-haspopup="menu" aria-label="Workspace: Acme Labs">…</button>
  </nav>
</div>
```

### The shell's menus: `.shell-menu` `.shell-menu-head` `.shell-menu-title` `.shell-menu-meta` `.shell-menu-line` `.shell-menu-item` `.shell-menu-div` `.ws-row-text` `.ws-live` `.ws-tick` `.ws-filter`

Boards: F-0-2 (the workspace menu), F-0-6 (New), the local menu (ch. 10). White, 8px
corners, 6px inside, `--shadow-menu`, 44px `.shell-menu-item` rows (`.accent` for
Upgrade and New workspace, `.static` for a row that is not a control), `.shell-menu-div`
dividers in `--nav-hover`. `.bottom` anchors it above the workspace control, `.beside`
beside the rail, `.below` under the New icon and `.beside-top` beside the rail's New. A
workspace row's `.ws-row-text` holds its name and `.ws-live` line (`.waiting` amber), and
`.ws-tick` marks the current one; `.ws-filter` is the filter field at 7 workspaces or
more.

```html
<div class="shell-menu bottom" role="menu" aria-label="Workspace menu">
  <div class="shell-menu-head"><span class="ws-mark lg" aria-hidden="true">A</span>
    <span class="ws-row-text"><span class="shell-menu-title">Acme Labs</span><span class="shell-menu-meta">Teams · 6 members</span></span></div>
  <ul role="none"><li role="none"><a class="shell-menu-item accent" role="menuitem" href="/acme-labs/plans">…Upgrade</a></li></ul>
  <div class="shell-menu-div" role="separator"></div>
  <div class="shell-menu-line shell-menu-meta">maya@acme.example</div>
  <input class="in ws-filter" type="search" aria-label="Filter workspaces">
  <ul role="group" aria-label="Workspaces"><li role="none">
    <a class="shell-menu-item" role="menuitemradio" aria-checked="true" href="/acme-labs"><span class="ws-mark md" aria-hidden="true">A</span>
      <span class="ws-row-text"><span>Acme Labs</span><span class="ws-live waiting">2 waiting for you</span></span><span class="ws-tick">…</span></a></li></ul>
  <div class="shell-menu-item static">…Stop<span class="shell-menu-meta">Ctrl-C in the terminal</span></div>
</div>
```

### KPI tile: `.kpi` `.kpi-label` `.kpi-value` `.kpi-foot`

Boards: Console-Overview, Console-EmptyMachines, Acct-1-1.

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

Board: Console-Overview.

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

Board: Console-Overview ("What needs attention").

```html
<div class="tiles compact">
  <a class="tile deny" href="/findings">Denied today <b>9</b></a>
</div>
```

### Set-up steps: `.setup-steps` `.setup-step`

Boards: Console-Overview, Console-EmptyMachines.

```html
<ol class="setup-steps">
  <li class="setup-step done"><span class="mark" aria-hidden="true">✓</span>
    <span class="text"><span class="name">Install</span><span class="act">done on maya-mbp</span></span></li>
  <li class="setup-step" aria-current="step"><span class="mark" aria-hidden="true">2</span>
    <span class="text"><span class="name">Connect a machine</span><span class="act">Copy command ↓</span></span></li>
</ol>
```

### Empty state and state icon: `.empty` `.empty-title` `.state-icon`

Boards: Console-States, Console-EmptyMachines, Web-Forgot.

```html
<div class="empty dashed">
  <span class="state-icon ok" aria-hidden="true"><svg …></svg></span>
  <h2 class="empty-title">Nothing is waiting for you</h2>
  <p>Held calls show here within a second.</p>
</div>
```

`.state-icon` is a 48px rounded square in a status tint (`.ok`, `.warn`, `.bad`,
`.info`, or grey); `.round` is the 44px circle of Web-Forgot, `.lg` the 56px one of
Console-EmptyMachines. `.empty.dashed` adds the dashed frame.

### Loading: `.skel` `.skel-row` `.skel-tile` `.spin` `.topbar-progress`

No board draws a loading state; these are built from the boards' tokens and sizes.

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

Board: Console-Overview.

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

### Page frame: `.page` `.page-snug` `.page-tight` `.page-top` `.grid6` `.grid-wide` `.grid-detail` `.grid4.wide`

Boards: every Console-* board.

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
right. `.grid6` holds six KPI tiles (Console-Overview); `.grid-wide` is the 2.1 : 1 pair of
Console-Overview and Console-Analytics; `.grid-detail` the 1.5 : 1 pair of
Console-SessionDetail; `.grid4.wide` four cards 16px apart. Under 1100px the pairs stack.
`.app-shell[data-collapsed]` is the sidebar collapsed to its icons, and `.ws-mark.personal`
the switcher's mark of a personal workspace (Console-Overview-Personal): round and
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
colour a word in a status colour (Console-Approvals' ✓ and ✕, Console-Policies' "✓
stricter only"). `.plain-list` is a list with no bullets or indent; `.link-button` a
button that reads as a quiet link ("Hide when done", "See answered approvals →",
`.link-button.strong` the green one). For muted text use `.sm` or `.faint`; a `p.sm` has
no margin.

### Card variants: `.card-head` `.card-flush` `.card-bar` `.card-foot` `.state-card` `.skel-block`

Boards: Console-Findings, Console-Machines, Console-Secrets, Console-SessionDetail,
Console-States.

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
drops the padding so a table runs to the edges; its first column gets the boards' 16px.
`.card-bar` is a ruled title strip, `.card-foot` a padded line under a table.
`.state-card` is Console-States' 28px card for an empty or error state; `.skel-block` a
card of skeleton lines while a section loads. In a `.kv`, each `dt` and `dd` pair may sit
in its own `div`.

### Table rows: `.tbl.tall` `.tbl.compact` `.cell-stack` `.cell-link` `.cell-check` `.row-fresh`

Boards: Console-Findings, Machines, Sessions (50px rows), Console-Live (44px rows).

```html
<table class="tbl tall"><tbody>
  <tr class="row-fresh"><td class="cell-check"><input type="checkbox" aria-label="Select"></td>
    <td><a class="cell-stack cell-link" href="/machines/maya-mbp"><span class="mono strong">maya-mbp</span>
      <span class="small faint">Maya R. · macOS 15</span></a></td>
    <td class="mono small clip">cargo test -p shop-api</td></tr>
</tbody></table>
```

`.row-fresh` tints a row that just arrived (Console-Live, Setup-Easy-3-Connected).

### Toolbar and filters: `.toolbar` `.toolbar-wrap` `.toolbar-stack` `.toolbar-sep` `.filter` `.filter-strong` `.filter-sm` `.filter-count` `.select` `.search`

Boards: Console-Findings, Console-Machines, Console-Agents, Console-Sessions, Console-Live.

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

`.filter` is the boards' 8px chip: grey, the pressed one light blue, or solid blue with
`.filter-strong` (the first group on Findings and Sessions); `.filter-sm` the 30px one.
The website's round `.chip` stays for the site. `.select` is the boards' select: a 36px
field with a 14px chevron. On a native `<select>` it keeps the browser's list, keyboard
and screen-reader support; wrap it in `.select-wrap` with the chevron icon after it:

```html
<span class="select-wrap"><select class="select" aria-label="Protection">…</select>
  <svg width="14" height="14" viewBox="0 0 24 24" aria-hidden="true">…</svg></span>
```

On a button, `.select` is a menu button that looks like a select, its chevron inside
(`.select.wide` the 170px one of Console-Agents). `.search` is a 32px search field with
its icon (`.search.wide` fills the row). `.toolbar-wrap` wraps, `.toolbar-stack` stacks
its rows.

### Tabs: `.tabs` `.tab`

Boards: Console-Approvals, Console-SessionDetail.

```html
<div class="tabs" role="tablist" aria-label="Approvals">
  <button class="tab" type="button" role="tab" aria-selected="true">Waiting <span class="pill warn xs">2</span></button>
  <button class="tab" type="button" role="tab" aria-selected="false" tabindex="-1">Answered today 6</button>
</div>
```

### Tags and badges: `.rule-tag` `.pill.fixed` `.pill.sev-critical` `.live-badge` `.info-badge`

Boards: Console-Live, Console-Findings, Console-SessionDetail, Console-Secrets.

```html
<span class="rule-tag">secrets-paths</span>
<span class="pill bad fixed">✕ deny</span>
<span class="pill sev-critical">Critical</span>
<span class="live-badge" role="status"><span class="dot" aria-hidden="true"></span>Streaming · 41 calls/min</span>
<span class="live-badge paused" role="status"><span class="dot" aria-hidden="true"></span>Paused · 3 new</span>
<span class="info-badge">No secret value ever reaches this console</span>
```

`.pill.fixed` gives every verdict the same 68px width in a timeline.

### Variants: `.kpi-value.info` `.kpi-value.ok` `.code.compact` `.code-line` `.cp.primary` `.bar-chart.tall` `.bar-labels.tall` `.bar-ok.soft` `.bar-value` `.setup-step.optional`

- `.kpi-value.info` and `.ok` colour a number blue or green (Console-Machines' "Silent",
  Console-MCP's "Through the gateway").
- `.code.compact` is the 40px command bar in a title row (Console-Machines);
  `pre.code-text` holds several commands, one `.code-line` each; `.cp.primary` is the
  green Copy of Console-Machines and Setup-Easy-2-Connect.
- `.bar-chart.tall` with `.bar-labels.tall` is Console-Analytics' 250px chart, each bar
  46px wide under its `.bar-value`; `.bar-ok.soft` is a lighter bar beside the largest.
- `.setup-step.optional` is a dashed step that is not needed to finish
  (Console-Overview-Personal).
- A `button.radio` is a choice card that is a button with `role="radio"`.

### Menu: `.menu` `.menu-list` `.menu-end` `.menu-item` `.menu-item-active` `.menu-check`

Boards: "Mark 1 as reviewed ⌄" (Console-Findings), the filter selects
(Console-Machines, Agents, Sessions). The shell's own menus are `.shell-menu` (above).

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

### Command palette: `.palette-backdrop` `.palette` `.palette-input` `.palette-list` `.palette-group` `.palette-item` `.palette-item-active` `.palette-empty` `.palette-foot`

Board: F-0-5. A 640px dialog over the dimmed page: a 52px search field, results in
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

These are the website's (Site-DesignSystem), not on the console boards.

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
large section title (it was `.h2` before the boards' `.h2` took the name).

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

`.seg` is the Final boards' segmented control: a 2px grey group of 28px choices (the group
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
  The digit boxes' 2px green border is their focus mark, as on the boards.
- **Contrast.** Every text colour is at least 4.5:1 on what it sits on, in both themes
  (`scripts/check.mjs`).
- **Hit areas.** The switch (`.tg`) and the help link reach 44px through an invisible
  margin, and the shell's menu rows are 44px (`--menu-item-h`). The boards set the others
  below 44px, and the package keeps the boards' sizes (all are above WCAG 2.2's 24px
  minimum): buttons 32px (`.btn`, `.btn2`, `.btnd`, `.btnd2`), fields and selects 36px,
  the search field 32px, the segmented control 32px (28px choices inside a 2px group),
  the 40px buttons and workspace control, nav rows and the sidebar's search 30px, the sidebar's icon
  buttons 28px, the avatar and icon button 34px, the framed icon button 30px, the copy button
  (`.cp`) 30px, the range picker's buttons 30px, `.btn.btn-sm` 32px. Give these room
  between them on touch screens.
- **Motion.** The spinner, the shimmer and the top bar run only under
  `prefers-reduced-motion: no-preference`; under `reduce` every animation and
  transition stops.

## Deviations from the boards

Where a board value could not be reproduced as a reusable, accessible part, the package
uses the nearest token:

- **Muted text** is `#5f6673`, not the boards' `#6b7280`: `#6b7280` is 4.39:1 on
  `--surface-2` (`#f3f4f6`), below 4.5:1, and the website's tab tracks sit on that grey.
- **Faint text** is `#646a76`, not the boards' `#9ca3af` (2.54:1 on white): the
  palette's placeholder, the note under the sign-in card, KPI foot lines, chart axis
  labels, a machine's kind, the "or" divider. It is 4.76:1 on a hovered list item
  (`--nav-hover`) and 4.94:1 on `--surface-2`, where `#6b7280` was 4.24:1 and 4.39:1.
  The dash of an empty KPI tile is also `--faint`, not `#d1d5db`.
- **The amber** (`--review`) is `#a94e08`, not the boards' `#b45309`: a held call's
  countdown sits on a hovered or chosen list item, where `#b45309` is 4.40:1 and
  `#a94e08` 4.87:1.
- **A comment in the command box** (`.code .d`) is `#9ca3af`, not `#6b7280`, which is
  3.67:1 on `#111827`.
- **A switch that is off** (`.tg.off`) is `--faint`, not `#d1d5db`, which is 1.47:1 on
  white, below the 3:1 a control needs to be seen.
- **The sign-in card's padding** sits on `.auth-body`, with the foot strip after it; the
  boards that have no foot (Web-Verify, Web-Authorize) also use `.auth-body`.
- **One value per part where boards differ slightly:** the Web-Verify notice uses `.bn.warn.prose` (radius 10px, the board 8px); Web-Authorize's
  Deny button is `.btnd2` (pink border; the board's is grey); the OAuth buttons on
  Web-LogIn are `.btn2` (13.5px; the board's 14px); the Console-Overview range picker's
  frame radius is 9px as drawn.
- **Board names scoped to where the boards use them:** `.ok`, `.warn`, `.bad`, `.info`
  and `.grey` tint `.pill` and `.bn` (and colour `.kpi-value`, `.spark`, `.legend .key`,
  `.state-icon` and `.ws-mark`), not any element; the boards use them nowhere else.
- **A Personal workspace's mark** is a round accent circle with the person's initials
  (F-0-2), so in the workspace menu the shape tells it apart from every team's square.
- **A field's focus** keeps the 2px `--focus` ring as well as the boards' green border
  and halo, so the keyboard's place is never shown by a faint tint alone.
- **Links in the app** carry no underline, as on the boards; a link in running text
  underlines on hover, and every link has the focus ring.

What changed for the parts that share a name with the Final boards (SPEC §4), so a host's
pages match them without their own overrides: `.h1` is 22/30 600 (was 28px 700); `.sub`
is 14/22 in `--faint`; `.lbl` is 12/18 500 in sentence case (the uppercase label is
`.label`); `.btn` and its kin are 32px, 500 14px, 6px corners (the website's 40px buttons
are `.btn.btn-primary` and `.btn.btn-ghost`, unchanged); `.card` has 8px corners and no
shadow; `.in` is 36px; `.pill` is 20px 500; `.tbl` has a 36px header of 12px sentence-case
labels on white and 44px rows of 14/22; `.seg` is the boards' 2px grey group; the app's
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

1. Use the board's own class name when the boards have one. Add its classes to
   `components.css`, using tokens for every colour, size and duration; add a token to
   `tokens.css`, in both themes, if none fits.
2. Document it here with its full markup and its boards, and every new token in its
   table.
3. Show it in `gallery/index.html`, labelled with its board.
4. Run `pnpm -w check`.
