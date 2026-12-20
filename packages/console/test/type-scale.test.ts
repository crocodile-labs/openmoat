// The product standard's type scale, sizes, elevation and motion, pinned: @openmoat/ui's
// tokens must keep these values, so a change to one of them is a deliberate one. The
// scale, as the console boards draw it: a page title 24/32 600, a record's name 20/26 600,
// a dialog title 18/28 600 (a short confirm's 16/24), a card title 14/20 600, body 14/20,
// secondary text 13/18, a button's label 13px 500, small 12/16, a table head 12px 500; a
// 32px button (36px for a page's main action and a dialog's) and field, 44px table heads
// over 52px rows (64px with two lines); 12px cards and dialogs, 8px menus, table frames
// and buttons, 6px fields; the shell's 232px sidebar with 32px rows and its 56px top bar;
// menus open in 160ms and close in 100ms, dialogs open in 300ms. The console's primary
// button is dark grey; the green one is the sign-in and set-up pages'.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';
import { AVATAR_FILLS, avatarFill } from '../src/components/Parts';

const require = createRequire(import.meta.url);
const tokens = readFileSync(require.resolve('@openmoat/ui/tokens.css'), 'utf8');
const components = readFileSync(require.resolve('@openmoat/ui/components.css'), 'utf8');

/** The value of a theme-independent token (the `:root` block). */
function token(name: string): string {
  const shared = /:root\s*\{([^}]*)\}/.exec(tokens.replace(/\/\*[\s\S]*?\*\//g, ''))?.[1] ?? '';
  const m = new RegExp(`${name}\\s*:\\s*([^;]+);`).exec(shared);
  if (!m?.[1]) throw new Error(`no ${name} in tokens.css`);
  return m[1].trim();
}

/** One rule's declarations in components.css, by its exact selector. */
function rule(selector: string): string {
  const css = components.replace(/\/\*[\s\S]*?\*\//g, '');
  const at = css.split('}').find((block) => block.split('{')[0]?.trim() === selector);
  if (at === undefined) throw new Error(`no rule ${selector}`);
  return at.split('{')[1] ?? '';
}

describe('the type scale', () => {
  it.each([
    ['--h1-app', '24px'],
    ['--lh-h1-app', '32px'],
    ['--weight-h1-app', '600'],
    ['--track-h1-app', '-0.01em'],
    ['--h-record', '20px'],
    ['--lh-h-record', '26px'],
    ['--text-dialog-title', '18px'],
    ['--lh-dialog-title', '28px'],
    ['--text-dialog-title-sm', '16px'],
    ['--lh-dialog-title-sm', '24px'],
    ['--h2-app', '14px'],
    ['--lh-h2-app', '20px'],
    ['--weight-title', '600'],
    ['--weight-strong', '600'],
    ['--weight-button', '500'],
    ['--text-button', '13px'],
    ['--text-secondary', '13px'],
    ['--lh-secondary', '18px'],
    ['--text-th', '12px'],
    ['--weight-th', '500'],
    ['--text-body', '14px'],
    ['--lh-body', '20px'],
    ['--text-meta', '12px'],
    ['--lh-meta', '16px'],
    ['--track-badge', '0.01em'],
    ['--text-lead', '14px'],
    ['--lh-lead', '20px'],
    ['--text-kpi-app', '20px'],
    ['--lh-kpi-app', '26px'],
    ['--h1-setup', '24px'],
    ['--lh-h1-setup', '32px'],
  ])('%s is %s', (name, value) => {
    expect(token(name)).toBe(value);
  });

  it('has no size outside the scale: every text-size token is 12, 13, 14, 16, 18, 20 or 24px, or one of the boards’ three in-between sizes', () => {
    const shared = /:root\s*\{([^}]*)\}/.exec(tokens.replace(/\/\*[\s\S]*?\*\//g, ''))?.[1] ?? '';
    const sizes = [...shared.matchAll(/--(?:text-[\w-]+|h1-app|h-record|h2-app|h1-setup)\s*:\s*([^;]+);/g)].map((m) => m[1]?.trim());
    expect(sizes.length).toBeGreaterThan(10);
    for (const s of sizes) expect(['11.5px', '12.5px', '13.5px', '12px', '13px', '14px', '16px', '18px', '20px', '24px']).toContain(s);
  });

  it.each([
    ['--text-2xs', '11.5px'],
    ['--text-note', '12.5px'],
    ['--text-cell', '13.5px'],
  ])('the boards’ in-between size %s is %s', (name, value) => {
    expect(token(name)).toBe(value);
  });

  it.each([
    ['--btn-h', '32px'],
    ['--btn-h-action', '36px'],
    ['--radius-button', '8px'],
    ['--dialog-w-narrow', '440px'],
    ['--dialog-w-roomy', '600px'],
    ['--field-h', '32px'],
    ['--control-h-lg', '44px'],
    ['--head-row-h', '44px'],
    ['--row-h', '52px'],
    ['--row-h-two', '64px'],
    ['--menu-item-h', '32px'],
    ['--menu-pad', '4px'],
    ['--radius-card', '12px'],
    ['--radius-dialog', '12px'],
    ['--radius-table', '8px'],
    ['--radius-menu', '8px'],
    ['--radius-control', '6px'],
    ['--radius-item', '4px'],
    ['--card-pad', '24px'],
    ['--dialog-pad', '24px'],
    ['--dialog-w', '540px'],
    ['--dialog-w-wide', '720px'],
    ['--detail-label', '200px'],
    ['--nav-w', '240px'],
    ['--rail-w', '64px'],
    ['--nav-item-h', '36px'],
    ['--top-bar-h', '56px'],
    ['--radius', '12px'],
    ['--row-h-dense', '36px'],
    ['--avatar-sm', '24px'],
    ['--tag-h', '20px'],
    ['--mark-sm', '20px'],
    ['--mark-md', '24px'],
    ['--mark-ml', '28px'],
    ['--mark-lg', '32px'],
    ['--mark-xl', '40px'],
  ])('the size %s is %s', (name, value) => {
    expect(token(name)).toBe(value);
  });

  it('the page title, the table head and cells use the scale', () => {
    expect(rule('.h1')).toMatch(/font-size:\s*var\(--h1-app\)/);
    expect(rule('.h1')).toMatch(/line-height:\s*var\(--lh-h1-app\)/);
    expect(rule('.h1')).toMatch(/font-weight:\s*var\(--weight-h1-app\)/);
    const th = rule('.tbl th');
    expect(th).toMatch(/font-size:\s*var\(--text-th\)/);
    expect(th).toMatch(/font-weight:\s*var\(--weight-th\)/);
    expect(th).toMatch(/background:\s*var\(--th-bg\)/);
    expect(th).not.toMatch(/text-transform/);
    expect(th).not.toMatch(/letter-spacing/);
    expect(rule('.tbl')).toMatch(/font-size:\s*var\(--text-body\)/);
    expect(rule('.tbl')).toMatch(/line-height:\s*var\(--lh-body\)/);
  });
});

/** A token's value in the light theme block. */
function light(name: string): string {
  const block = /:root,\s*:root\[data-theme='light'\]\s*\{([^}]*)\}/.exec(tokens.replace(/\/\*[\s\S]*?\*\//g, ''))?.[1] ?? '';
  const m = new RegExp(`${name}\\s*:\\s*([^;]+);`).exec(block);
  if (!m?.[1]) throw new Error(`no ${name} in the light theme`);
  return m[1].trim();
}

describe('the elevation ladder', () => {

  it('menus and dialogs share the one soft shadow; the scrim is the ink at 20%', () => {
    const soft = '0 0 0 1px rgba(0, 9, 50, 0.12), 0 12px 60px rgba(0, 0, 0, 0.15), 0 12px 32px -16px rgba(0, 9, 50, 0.12)';
    expect(light('--shadow-dialog')).toBe(soft);
    expect(light('--shadow-popover')).toBe(soft);
    expect(light('--shadow-menu')).toBe('var(--shadow-popover)');
    expect(light('--shadow-palette')).toBe('var(--shadow-dialog)');
    expect(light('--scrim')).toBe('rgba(29, 41, 57, 0.2)');
    expect(light('--line')).toBe('#e4e7ec');
    expect(light('--control-ring')).toBe('#d0d5dd');
    expect(light('--menu-line')).toBe('rgba(0, 0, 47, 0.15)');
    expect(light('--th-bg')).toBe('rgba(0, 0, 85, 0.024)');
    for (const menu of ['.shell-menu', '.menu-list', '.picker-list']) {
      expect(rule(menu)).toMatch(/box-shadow:\s*var\(--shadow-popover\)/);
      expect(rule(menu)).toMatch(/border-radius:\s*var\(--radius-menu\)/);
      expect(rule(menu)).toMatch(/padding:\s*var\(--menu-pad\)/);
    }
    expect(rule('.dialog')).toMatch(/box-shadow:\s*var\(--shadow-dialog\)/);
    expect(rule('.dialog')).toMatch(/border-radius:\s*var\(--radius-dialog\)/);
    expect(rule('.card')).toMatch(/border-radius:\s*var\(--radius-card\)/);
    expect(rule('.card')).toMatch(/padding:\s*var\(--card-pad\)/);
    expect(rule('.card')).not.toMatch(/box-shadow/);
    expect(rule('.btn2')).toMatch(/box-shadow:\s*inset 0 0 0 1px var\(--button-line\)/);
    expect(rule('.btn2')).toMatch(/color:\s*var\(--button-ink\)/);
    expect(rule('.btn')).toMatch(/background:\s*var\(--action\)/);
    expect(rule('.btn.lg')).toMatch(/background:\s*var\(--button\)/);
    expect(light('--action')).toBe('#344054');
    expect(light('--button-ink')).toBe('#344054');
    expect(light('--button-line')).toBe('#d0d5dd');
    expect(rule('.btnd')).toMatch(/background:\s*var\(--danger-soft\)/);
    expect(rule('.palette')).toMatch(/box-shadow:\s*var\(--shadow-dialog\)/);
    expect(rule('.palette-backdrop')).toMatch(/background:\s*var\(--scrim\)/);
  });
});

describe('the boards’ palette', () => {
  it('text, lines and the ok pill are the boards’ greys and green', () => {
    expect(light('--ink')).toBe('#1d2939');
    expect(light('--ink-2')).toBe('#344054');
    expect(light('--quiet')).toBe('#475467');
    expect(light('--muted')).toBe('#667085');
    expect(light('--line')).toBe('#e4e7ec');
    expect(light('--line-soft')).toBe('#eaecf0');
    expect(light('--line-2')).toBe('#d0d5dd');
    expect([light('--allow'), light('--allow-bg'), light('--allow-line'), light('--allow-dot')]).toEqual(['#067647', '#ecfdf3', '#abefc6', '#17b26a']);
  });

  it('a pill’s word is 500, and an ok pill’s dot is its own green', () => {
    expect(token('--weight-pill')).toBe('500');
    expect(rule('.pill')).toMatch(/font:\s*var\(--weight-pill\)/);
    expect(rule('.pill.ok .dot,\n.pill.allow .dot')).toMatch(/background:\s*var\(--allow-dot\)/);
  });
});

describe('motion', () => {
  it.each([
    ['--ease-out', 'cubic-bezier(0.16, 1, 0.3, 1)'],
    ['--dur-exit', '100ms'],
    ['--dur-hover', '120ms'],
    ['--dur-pop', '160ms'],
    ['--dur-fade', '200ms'],
    ['--dur-slide', '240ms'],
    ['--dur-dialog', '300ms'],
  ])('%s is %s', (name, value) => {
    expect(token(name)).toBe(value);
  });

  it('menus pop in, fade out when closed; dialogs, drawers and toasts have their own', () => {
    const css = components.replace(/\/\*[\s\S]*?\*\//g, '');
    expect(rule('.shell-menu,\n.menu-list,\n.picker-list')).toMatch(/animation:\s*om-pop-in var\(--dur-pop\) var\(--ease-out\)/);
    expect(css).toMatch(/@keyframes om-pop-in \{\s*from \{\s*opacity: 0;\s*transform: translateY\(-4px\) scale\(0\.97\);/);
    expect(css).toMatch(/@keyframes om-dialog-in \{\s*from \{\s*opacity: 0;\s*transform: translateY\(5px\) scale\(0\.97\);/);
    expect(css).toMatch(/\[data-state='closed'\][^{]*\{[^}]*om-pop-out var\(--dur-exit\)/);
    expect(css).toMatch(/\.dialog \{\s*animation: om-dialog-in var\(--dur-dialog\) var\(--ease-out\)/);
    expect(css).toMatch(/\.drawer \{\s*animation: om-drawer-in var\(--dur-slide\)/);
    expect(css).toMatch(/\.toast \{\s*animation: om-toast-in var\(--dur-fade\)/);
    // under reduced motion every animation and transition is off
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\) \{[^@]*animation: none !important;[^@]*transition: none !important;/);
  });
});

describe('avatar fills', () => {
  it('give the sample people their fixed colours', () => {
    // --avatar-1 red … --avatar-7 ink, in tokens.css's order
    expect(avatarFill('Priya N.')).toBe(1);
    expect(avatarFill('Lena W.')).toBe(2);
    expect(avatarFill('Ravi S.')).toBe(3);
    expect(avatarFill('Sam O.')).toBe(4);
    expect(avatarFill('Maya R.')).toBe(5);
    expect(avatarFill('Arjun K.')).toBe(6);
    expect(avatarFill('CI')).toBe(7);
  });

  it('always pick one of the fills the tokens define, the same for the same name', () => {
    for (const name of ['', 'a', 'Zoë Ö.', '名前', 'x'.repeat(500)]) {
      const n = avatarFill(name);
      expect(n).toBeGreaterThanOrEqual(1);
      expect(n).toBeLessThanOrEqual(AVATAR_FILLS);
      expect(avatarFill(name)).toBe(n);
      expect(tokens).toContain(`--avatar-${n}:`);
    }
  });
});
