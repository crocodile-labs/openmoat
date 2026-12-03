// @ts-check
// @openmoat/ui controls: the three parts whose markup needs a script (tab groups, copy
// buttons, theme switches), written against the
// DOM alone, with no framework and no dependency. A page built from plain HTML (the site,
// `openmoat serve`) calls them once after load; a framework page (the React console)
// keeps the state itself and only uses the CSS classes, so it needs neither.
//
// Each function reads the elements under `root` and wires each one once: calling it
// again after new markup arrives wires only the new elements.

/**
 * Tab groups: every `[role="tablist"]` under `root`. Each `[role="tab"]` names its panel
 * with `aria-controls`; the chosen tab has `aria-selected="true"` and the other panels
 * are `hidden`. Click, or the arrow keys, Home and End, choose a tab. A link to `#<id>`
 * of a tab or of its panel opens that tab. Each change fires `om:tab` on the list.
 *
 * @param {ParentNode} [root]
 */
export function tabs(root = document) {
  for (const list of root.querySelectorAll('[role="tablist"]')) {
    if (!(list instanceof HTMLElement) || list.dataset.omTabs !== undefined) continue;
    list.dataset.omTabs = '';
    const all = Array.from(list.querySelectorAll('[role="tab"]')).filter(
      (t) => t instanceof HTMLElement,
    );
    /** @param {number} i @param {boolean} focus */
    const select = (i, focus) => {
      all.forEach((t, j) => {
        const on = i === j;
        t.setAttribute('aria-selected', String(on));
        t.tabIndex = on ? 0 : -1;
        const panel = document.getElementById(t.getAttribute('aria-controls') ?? '');
        if (panel) panel.hidden = !on;
      });
      if (focus) all[i].focus();
      list.dispatchEvent(new CustomEvent('om:tab', { detail: { index: i } }));
    };
    all.forEach((t, i) => {
      t.addEventListener('click', () => select(i, false));
      t.addEventListener('keydown', (e) => {
        const vertical = list.getAttribute('aria-orientation') === 'vertical';
        /** @type {Record<string, number>} */
        const keys = { Home: 0, End: all.length - 1 };
        keys[vertical ? 'ArrowDown' : 'ArrowRight'] = i + 1;
        keys[vertical ? 'ArrowUp' : 'ArrowLeft'] = i - 1;
        if (!(e.key in keys)) return;
        e.preventDefault();
        select((keys[e.key] + all.length) % all.length, true);
      });
    });
    const hash = location.hash.slice(1);
    const byHash = hash
      ? all.findIndex((t) => t.id === hash || t.getAttribute('aria-controls') === hash)
      : -1;
    if (byHash >= 0) select(byHash, false);
  }
}

/**
 * Copy buttons: every `[data-copy]` under `root`. A click puts the attribute's text on
 * the clipboard, sets `data-done` and shows "Copied" in its `.copy-text` (or, on a
 * text-only button such as `.cp`, as its own text) for a moment;
 * where the clipboard is refused, the label asks the person to select and copy.
 *
 * @param {ParentNode} [root]
 */
export function copy(root = document) {
  for (const b of root.querySelectorAll('[data-copy]')) {
    if (!(b instanceof HTMLElement) || b.dataset.omCopy !== undefined) continue;
    b.dataset.omCopy = '';
    // the label is its `.copy-text`, or the button itself when it holds text only (`.cp`)
    const label = b.querySelector('.copy-text') ?? (b.children.length === 0 ? b : null);
    const idle = label?.textContent ?? 'Copy';
    let timer = 0;
    b.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(b.dataset.copy ?? '');
        b.dataset.done = '';
        if (label) label.textContent = 'Copied';
        window.clearTimeout(timer);
        timer = window.setTimeout(() => {
          delete b.dataset.done;
          if (label) label.textContent = idle;
        }, 1800);
      } catch {
        if (label) label.textContent = 'Select and copy';
      }
    });
  }
}

/** The localStorage key under which `theme()` keeps the person's choice. */
export const THEME_KEY = 'openmoat-theme';

/**
 * Theme switches: every `[data-theme-toggle]` button under `root`. A click flips
 * `data-theme` on <html> between "light" and "dark", keeps the choice in localStorage
 * (where storage is refused, the choice lasts for the page only) and sets each switch's
 * `aria-pressed` to whether the dark theme is on. Each change fires `om:theme` on <html>.
 *
 * Applying the stored choice before the page paints is a one-line inline script in
 * <head>; the README has it.
 *
 * @param {ParentNode} [root]
 */
export function theme(root = document) {
  const html = document.documentElement;
  const sync = () => {
    const dark = html.dataset.theme === 'dark';
    for (const b of document.querySelectorAll('[data-theme-toggle]')) {
      b.setAttribute('aria-pressed', String(dark));
    }
  };
  for (const b of root.querySelectorAll('[data-theme-toggle]')) {
    if (!(b instanceof HTMLElement) || b.dataset.omTheme !== undefined) continue;
    b.dataset.omTheme = '';
    b.addEventListener('click', () => {
      const next = html.dataset.theme === 'dark' ? 'light' : 'dark';
      html.dataset.theme = next;
      try {
        localStorage.setItem(THEME_KEY, next);
      } catch {
        // storage refused (a private window, blocked site data): the page still switches
      }
      sync();
      html.dispatchEvent(new CustomEvent('om:theme', { detail: { theme: next } }));
    });
  }
  sync();
}
