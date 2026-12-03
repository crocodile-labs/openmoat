// A small seeded random source (mulberry32), so the same seed always gives the same
// sample data: in the playground, in tests and in screenshots.

export interface Random {
  /** A float in [0, 1). */
  next(): number;
  /** An integer in [min, max]. */
  int(min: number, max: number): number;
  /** One element of a non-empty list. */
  pick<T>(list: readonly [T, ...T[]]): T;
  /** `n` lowercase hex digits. */
  hex(n: number): string;
}

export function createRandom(seed: number): Random {
  let state = seed >>> 0;
  const next = (): number => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const int = (min: number, max: number): number => min + Math.floor(next() * (max - min + 1));
  return {
    next,
    int,
    pick: <T,>(list: readonly [T, ...T[]]): T => list[int(0, list.length - 1)] ?? list[0],
    hex: (n: number): string => {
      let out = '';
      while (out.length < n) out += int(0, 15).toString(16);
      return out;
    },
  };
}
