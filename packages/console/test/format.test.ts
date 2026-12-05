import fc from 'fast-check';
import { describe, expect, it } from 'vitest';
import {
  formatAgo,
  formatChange,
  formatCompact,
  formatCount,
  formatCountdown,
  formatDuration,
  formatHoursMinutes,
  formatMillis,
  formatMinSec,
  formatTokens,
  formatWhen,
  percent,
  shortId,
} from '../src/lib/format';

const at = (d: string): number => new Date(d).getTime();

describe('formatting, as the boards write it', () => {
  it('writes the boards’ examples', () => {
    expect(formatCount(48210)).toBe('48,210');
    expect(formatCompact(9412)).toBe('9.4k');
    expect(formatCompact((9412 * 2) / 3)).toBe('6.3k');
    expect(formatCompact(30000)).toBe('30k');
    expect(formatCompact(820)).toBe('820');
    expect(formatMillis(3.1)).toBe('3.1 ms');
    expect(formatMillis(0.86)).toBe('0.9 ms');
    expect(formatDuration(22 * 60_000)).toBe('22 min');
    expect(formatDuration(3 * 3_600_000 + 5 * 60_000)).toBe('3 h');
    expect(formatAgo(0, 12_000)).toBe('12 s ago');
    expect(formatAgo(0, 26 * 3_600_000)).toBe('26 h ago');
    expect(formatCountdown(221_000)).toBe('3:41');
    expect(formatCountdown(-5)).toBe('0:00');
    const now = at('2026-12-02T14:09:20Z');
    expect(formatWhen(at('2026-12-02T14:06:00Z'), now)).toBe('Today 14:06');
    expect(formatWhen(at('2026-12-01T17:31:00Z'), now)).toBe('Yesterday 17:31');
    expect(formatWhen(at('2026-11-30T15:02:00Z'), now)).toBe('Mon 15:02');
    expect(formatWhen(at('2026-11-20T09:12:00Z'), now)).toBe('20 Nov 09:12');
    expect(shortId('4f2a91c0-5d1b-4c8e-a7f3-0b6e2d9c7c1e')).toBe('4f2a91c0-…-7c1e');
  });

  it('writes the v2 boards’ times, tokens and changes', () => {
    expect(formatMinSec(38_000)).toBe('38 s');
    expect(formatMinSec(112_000)).toBe('1 m 52 s');
    expect(formatHoursMinutes(139 * 60_000)).toBe('2 h 19 m');
    expect(formatHoursMinutes(52 * 60_000)).toBe('52 m');
    expect(formatTokens(412_600_000)).toBe('412.6M');
    expect(formatTokens(96_200_000)).toBe('96.2M');
    expect(formatTokens(1_210_000)).toBe('1.21M');
    expect(formatTokens(84_000)).toBe('84k');
    expect(formatChange(0.08)).toBe('+8%');
    expect(formatChange(-0.031)).toBe('−3%');
  });

  it('gives the em dash for values that are not numbers', () => {
    for (const f of [formatCount, formatCompact, formatMillis, formatDuration]) {
      expect(f(Number.NaN)).toBe('—');
      expect(f(Number.POSITIVE_INFINITY)).toBe('—');
    }
  });
});

describe('formatting properties', () => {
  it('a count reads back as the rounded number', () => {
    fc.assert(
      fc.property(fc.integer({ min: -1e12, max: 1e12 }), (n) => {
        expect(Number(formatCount(n).replaceAll(',', ''))).toBe(n);
      }),
    );
  });

  it('a compact number is short and within 5% of the value', () => {
    fc.assert(
      fc.property(fc.double({ min: 0, max: 1e9, noNaN: true }), (n) => {
        const s = formatCompact(n);
        expect(s.length).toBeLessThanOrEqual(6);
        const m = /^(\d+(?:\.\d)?)([kM]?)$/.exec(s);
        expect(m).not.toBeNull();
        const value = Number(m?.[1]) * (m?.[2] === 'k' ? 1e3 : m?.[2] === 'M' ? 1e6 : 1);
        expect(Math.abs(value - n)).toBeLessThanOrEqual(Math.max(0.5, n * 0.05));
      }),
    );
  });

  it('a duration never grows as the unit grows, and the unit is right', () => {
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 1e10 }), fc.integer({ min: 0, max: 1e9 }), (a, extra) => {
        const unit = (s: string): number => ['s', 'min', 'h', 'd'].indexOf(s.split(' ')[1] ?? '');
        expect(unit(formatDuration(a))).toBeGreaterThanOrEqual(0);
        expect(unit(formatDuration(a + extra))).toBeGreaterThanOrEqual(unit(formatDuration(a)));
      }),
    );
  });

  it('a countdown is m:ss and never negative', () => {
    fc.assert(
      fc.property(fc.integer({ min: -1e7, max: 1e8 }), (ms) => {
        const s = formatCountdown(ms);
        expect(s).toMatch(/^\d+:[0-5]\d$/);
        const [m = '0', sec = '0'] = s.split(':');
        expect(Number(m) * 60 + Number(sec)).toBe(ms <= 0 ? 0 : Math.ceil(ms / 1000));
      }),
    );
  });

  it('a relative time is "Today", "Yesterday", a weekday or a date, by days apart', () => {
    const now = at('2026-12-02T14:09:20Z');
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 60 * 86_400_000 }), (back) => {
        const s = formatWhen(now - back, now);
        expect(s).toMatch(/^(Today|Yesterday|Mon|Tue|Wed|Thu|Fri|Sat|Sun|\d{1,2} [A-Z][a-z]{2}) \d{2}:\d{2}$/);
        if (back < 14 * 3_600_000) expect(s.startsWith('Today')).toBe(true);
      }),
    );
  });

  it('a percentage stays between 0 and 100', () => {
    fc.assert(
      fc.property(fc.double({ noNaN: false }), fc.double({ noNaN: false }), (a, b) => {
        const p = percent(a, b);
        expect(p >= 0 && p <= 100).toBe(true);
      }),
    );
  });
});
