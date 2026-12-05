// A list page's filters in the address (`?owner=Ravi%20S.&severity=high`), so a filtered
// view can be shared, bookmarked and reopened with Back. A value at its default is left
// out of the address; a value the page does not offer reads as the default.

import { useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router';

/** One filter: its name in the address and the value it has when absent. */
export interface UrlFilter<V extends string = string> {
  readonly key: string;
  readonly fallback: V;
  /** The values the page offers; any other value in the address reads as `fallback`. */
  readonly allowed?: readonly V[];
}

/** Reads and writes a set of filters in the address; a change replaces the entry, so Back leaves the page. */
export function useUrlFilters<const F extends Readonly<Record<string, UrlFilter>>>(filters: F) {
  const [params, setParams] = useSearchParams();
  const values = useMemo(() => {
    const out: Record<string, string> = {};
    for (const [name, f] of Object.entries(filters)) {
      const raw = params.get(f.key);
      out[name] = raw === null || (f.allowed !== undefined && !f.allowed.includes(raw)) ? f.fallback : raw;
    }
    return out as { [K in keyof F]: F[K] extends UrlFilter<infer V> ? V : string };
    // `filters` is a constant per page; the address is what changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [params]);
  const set = useCallback(
    (next: Partial<{ [K in keyof F]: string }>) => {
      setParams(
        (prev) => {
          const p = new URLSearchParams(prev);
          for (const [name, value] of Object.entries(next)) {
            const f = filters[name];
            if (f === undefined || value === undefined) continue;
            if (value === f.fallback) p.delete(f.key);
            else p.set(f.key, value);
          }
          return p;
        },
        { replace: true },
      );
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [setParams],
  );
  return [values, set] as const;
}
