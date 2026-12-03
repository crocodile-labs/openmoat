// @ts-check
// @openmoat/ui controls: the two parts whose markup needs a script, written against the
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
 * the clipboard, sets `data-done` and shows "Copied" in its `.copy-text` for a moment;
 * where the clipboard is refused, the label asks the person to select and copy.
 *
 * @param {ParentNode} [root]
 */
export function copy(root = document) {
  for (const b of root.querySelectorAll('[data-copy]')) {
    if (!(b instanceof HTMLElement) || b.dataset.omCopy !== undefined) continue;
    b.dataset.omCopy = '';
    const label = b.querySelector('.copy-text');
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
