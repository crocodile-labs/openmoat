// The Final boards' type scale and control sizes (SPEC §4), pinned: @openmoat/ui's tokens
// must say what the boards draw, so a change to one of them is a deliberate one. The
// boards: a page title 22/30 600, a section title 15/22 600, body 14/22, meta 12/18, a
// KPI number 20/28; a 32px button, a 36px field, 36px table heads over 44px rows.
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
    ['--h1-app', '22px'],
    ['--lh-h1-app', '30px'],
    ['--weight-h1-app', '600'],
    ['--track-h1-app', '-0.01em'],
    ['--h2-app', '15px'],
    ['--lh-h2-app', '22px'],
    ['--text-body', '14px'],
    ['--lh-body', '22px'],
    ['--text-meta', '12px'],
    ['--lh-meta', '18px'],
    ['--text-lead', '15px'],
    ['--lh-lead', '24px'],
    ['--text-kpi-app', '20px'],
    ['--lh-kpi-app', '28px'],
    ['--h1-setup', '28px'],
    ['--lh-h1-setup', '36px'],
    ['--text-xs', '11px'],
  ])('%s is %s', (name, value) => {
    expect(token(name)).toBe(value);
  });

  it.each([
    ['--btn-h', '32px'],
    ['--field-h', '36px'],
    ['--control-h-lg', '44px'],
    ['--head-row-h', '36px'],
    ['--row-h', '44px'],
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
    expect(th).toMatch(/font-size:\s*var\(--text-meta\)/);
    expect(th).toMatch(/font-weight:\s*500/);
    expect(th).not.toMatch(/text-transform/);
    expect(th).not.toMatch(/letter-spacing/);
    expect(rule('.tbl')).toMatch(/font-size:\s*var\(--text-body\)/);
    expect(rule('.tbl')).toMatch(/line-height:\s*var\(--lh-body\)/);
  });
});

describe('avatar fills', () => {
  it('give the boards’ sample people the boards’ colours', () => {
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
