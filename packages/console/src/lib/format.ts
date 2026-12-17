// How the console writes numbers, durations and times:
// "48,210", "9.4k", "3.1 ms", "22 min", "12 s ago", "Today 14:06", "3:41".
// Every function is pure and total: any finite input gives a string, and a value that
// is not finite gives the em dash the console uses for "no value".

const NONE = '—';
const DAY = 86_400_000;
const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'] as const;
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'] as const;

const grouped = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });

/** A count with thousands separators: 48210 → "48,210". Rounds to a whole number. */
export function formatCount(n: number): string {
  if (!Number.isFinite(n)) return NONE;
  return grouped.format(Math.round(n));
}

/** An axis label: 9412 → "9.4k", 30000 → "30k", 1_250_000 → "1.3M", 820 → "820". */
export function formatCompact(n: number): string {
  if (!Number.isFinite(n)) return NONE;
  const sign = n < 0 ? '-' : '';
  const a = Math.abs(n);
  const unit = (value: number, suffix: string): string => {
    const one = Math.round(value * 10) / 10;
    return `${sign}${Number.isInteger(one) ? one.toFixed(0) : one.toFixed(1)}${suffix}`;
  };
  if (a >= 999_950) return unit(a / 1_000_000, 'M');
  if (a >= 1000) return unit(a / 1000, 'k');
  return `${sign}${Math.round(a)}`;
}

/** A check time: 3.14 → "3.1 ms", 0.86 → "0.9 ms", 12.4 → "12 ms"; none stored → "—". */
export function formatMillis(ms: number | undefined): string {
  if (ms === undefined || !Number.isFinite(ms) || ms < 0) return NONE;
  return ms < 10 ? `${ms.toFixed(1)} ms` : `${Math.round(ms)} ms`;
}

/** A length of time, in its largest whole unit: "40 s", "22 min", "3 h", "2 d". */
export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return NONE;
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  if (h < 48) return `${h} h`;
  return `${Math.floor(h / 24)} d`;
}

/** A length in words, for a sentence ("opened 3 days ago"): seconds, minutes, hours, then days. */
export function formatDurationWords(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return NONE;
  const plural = (n: number, unit: string): string => `${n} ${unit}${n === 1 ? '' : 's'}`;
  const s = Math.floor(ms / 1000);
  if (s < 60) return plural(s, 'second');
  const m = Math.floor(s / 60);
  if (m < 60) return plural(m, 'minute');
  const h = Math.floor(m / 60);
  if (h < 48) return plural(h, 'hour');
  return plural(Math.floor(h / 24), 'day');
}

/** A short wait in minutes and seconds, as an approval time is written: "38 s", "1 m 52 s", "12 m 05 s". */
export function formatMinSec(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return NONE;
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m >= 60) return formatDuration(ms);
  return `${m} m ${String(s % 60).padStart(2, '0')} s`;
}

/** A length as hours and minutes: "2 h 19 m", "52 m". */
export function formatHoursMinutes(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return NONE;
  const total = Math.round(ms / 60_000);
  const h = Math.floor(total / 60);
  const m = total % 60;
  return h > 0 ? `${h} h ${String(m).padStart(2, '0')} m` : `${m} m`;
}

/** Tokens as Usage writes them: 412_600_000 → "412.6M", 84_000 → "84k". */
export function formatTokens(n: number): string {
  if (!Number.isFinite(n)) return NONE;
  if (Math.abs(n) >= 999_950) return `${(n / 1_000_000).toFixed(n >= 100_000_000 ? 1 : 2).replace(/\.?0+$/, '')}M`;
  return formatCompact(n);
}

/** A fraction as a signed percentage: 0.08 → "+8%", -0.031 → "−3%". */
export function formatChange(fraction: number): string {
  if (!Number.isFinite(fraction)) return NONE;
  const p = Math.round(fraction * 100);
  return `${p > 0 ? '+' : p < 0 ? '−' : ''}${Math.abs(p)}%`;
}

/** How long ago `then` was, at `now`: "12 s ago", "5 min ago", "26 h ago". A time in the future reads "just now". */
export function formatAgo(then: number, now: number): string {
  if (!Number.isFinite(then) || !Number.isFinite(now)) return NONE;
  const d = now - then;
  if (d < 1000) return 'just now';
  return `${formatDuration(d)} ago`;
}

/** The time remaining as minutes and seconds: 221000 → "3:41"; nothing left → "0:00". */
export function formatCountdown(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '0:00';
  const s = Math.ceil(ms / 1000);
  const m = Math.floor(s / 60);
  return `${m}:${String(s % 60).padStart(2, '0')}`;
}

const two = (n: number): string => String(n).padStart(2, '0');

/** "14:09" */
export function formatHm(t: number): string {
  if (!Number.isFinite(t)) return NONE;
  const d = new Date(t);
  return `${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** "14:09:12" */
export function formatClock(t: number): string {
  if (!Number.isFinite(t)) return NONE;
  const d = new Date(t);
  return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
}

/** "2 Dec" */
export function formatDay(t: number): string {
  if (!Number.isFinite(t)) return NONE;
  const d = new Date(t);
  return `${d.getDate()} ${MONTHS[d.getMonth()] ?? ''}`;
}

/** "2 Dec 16:19" */
export function formatDayTime(t: number): string {
  if (!Number.isFinite(t)) return NONE;
  return `${formatDay(t)} ${formatHm(t)}`;
}

/** "Wed" */
export function formatWeekday(t: number): string {
  if (!Number.isFinite(t)) return NONE;
  return WEEKDAYS[new Date(t).getDay()] ?? NONE;
}

function startOfDay(t: number): number {
  const d = new Date(t);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/**
 * When something happened, relative to `now`, as the tables write it: "Today 14:06",
 * "Yesterday 17:31", "Mon 15:02" within the week, "24 Nov 09:12" before that.
 */
export function formatWhen(t: number, now: number): string {
  if (!Number.isFinite(t) || !Number.isFinite(now)) return NONE;
  const days = Math.round((startOfDay(now) - startOfDay(t)) / DAY);
  if (days <= 0) return `Today ${formatHm(t)}`;
  if (days === 1) return `Yesterday ${formatHm(t)}`;
  if (days < 7) return `${formatWeekday(t)} ${formatHm(t)}`;
  return formatDayTime(t);
}

/** A long id shortened as the tables show it: a UUID as "4f2a91c0-…-7c1e", a hash as "5be1c0…". */
export function shortId(id: string): string {
  const uuid = /^([0-9a-f]{8})-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{8}([0-9a-f]{4})$/i.exec(id);
  if (uuid) return `${uuid[1] ?? ''}-…-${uuid[2] ?? ''}`;
  return id.length > 12 ? `${id.slice(0, 6)}…` : id;
}

/** A percentage of a whole, clamped to 0–100, for a progress bar's width. */
export function percent(part: number, whole: number): number {
  if (!Number.isFinite(part) || !Number.isFinite(whole) || whole <= 0) return 0;
  return Math.min(100, Math.max(0, (part / whole) * 100));
}
