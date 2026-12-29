// The console against the facts files it reads (ADR-160): its error kinds and the
// status mapping against `spec/facts/errors.json`, its default brand against
// `spec/facts/brand.json`, and its rule categories against `spec/facts/rules.json`, so none
// can drift from the API or from the other readers.
import brand from '@openmoat/facts/brand.json';
import errors from '@openmoat/facts/errors.json';
import rules from '@openmoat/facts/rules.json';
import { describe, expect, it } from 'vitest';
import { CONSOLE_ERROR_KINDS, createSampleData, defaultBrand, kindOfStatus } from '../src';
import type { RuleCategory } from '../src/data/types';
import { docsHref } from '../src/lib/href';
import { RULE_CATEGORIES } from '../src/lib/rules';

describe('errors.json', () => {
  it('lists exactly the kinds the console handles', () => {
    expect([...errors.console_kinds].sort()).toEqual([...CONSOLE_ERROR_KINDS].sort());
  });

  it('maps every API code to the kind kindOfStatus gives its status', () => {
    for (const code of errors.codes) {
      expect(kindOfStatus(code.status), code.code).toBe(code.console_kind);
    }
  });

  it('gives each code one status', () => {
    const statuses = errors.codes.map((c) => c.status);
    expect(new Set(statuses).size).toBe(statuses.length);
  });
});

describe('rules.json categories', () => {
  // Every member of `RuleCategory`, once, in its order: the type checker refuses a missing or an extra key.
  const UNION: Record<RuleCategory, true> = {
    credentials: true,
    exfiltration: true,
    destruction: true,
    tampering: true,
    persistence: true,
    'supply-chain': true,
    execution: true,
    network: true,
    privacy: true,
    workspace: true,
    policy: true,
    operations: true,
  };

  it('are RuleCategory exactly, in the same order', () => {
    expect(Object.keys(UNION)).toEqual(rules.categories);
    expect(RULE_CATEGORIES).toEqual(rules.categories);
  });

  it('give every sample library rule the category the facts give its rule id', async () => {
    const library = await createSampleData({ latency: 0, clock: 'fixed', streamEvery: 0 }).library();
    const byId = new Map(rules.rules.map((r) => [r.id, r.category]));
    const own = library.items.filter((e) => e.kind === 'rule');
    expect(own.length).toBeGreaterThan(0);
    for (const e of own) expect(e.category, e.id).toBe(byId.get(e.ref));
    for (const e of library.items) expect(rules.categories, e.id).toContain(e.category);
  });
});

describe('brand.json', () => {
  it('is the default brand', () => {
    expect(defaultBrand.productName).toBe(brand.product);
    expect(defaultBrand.docsUrl).toBe(brand.urls.docs);
    expect(defaultBrand.supportUrl).toBe(brand.urls.issues);
  });

  it('builds help links under the brand documentation, and none without one', () => {
    expect(docsHref(brand.urls.docs, 'solutions/mcp-servers/')).toBe(`${brand.urls.docs}solutions/mcp-servers/`);
    expect(docsHref('https://docs.example.com/guide', '/x/')).toBe('https://docs.example.com/guide/x/');
    expect(docsHref(null, 'x/')).toBeNull();
    expect(docsHref('javascript:alert(1)')).toBeNull();
  });
});
