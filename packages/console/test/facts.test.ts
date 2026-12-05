// The console against the facts files it reads (ADR-160): its error kinds and the
// status mapping against `spec/facts/errors.json`, and its default brand against
// `spec/facts/brand.json`, so neither can drift from the API or from the other readers.
import brand from '@openmoat/facts/brand.json';
import errors from '@openmoat/facts/errors.json';
import { describe, expect, it } from 'vitest';
import { CONSOLE_ERROR_KINDS, defaultBrand, kindOfStatus } from '../src';
import { docsHref } from '../src/lib/href';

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
