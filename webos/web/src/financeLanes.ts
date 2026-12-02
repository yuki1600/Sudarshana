/** The Finance chart's lanes over and under the price: which row of its lane each flag or band takes, how many rows each
 *  lane keeps when the height runs short, and the date ticks under the price. Pure, so the tests run it without a page. */

/** Something to place in a lane: from x0 to x1 (px; x1 = x0 for a moment) and its label's widths, longest first (a sign
 *  flag drops its time before it gives up). A moment's label hangs right of x0, or left of it near the right edge; a
 *  period's sits inside its band when it fits, else after it (before it near the right edge). */
export interface LaneItem { x0: number; x1: number; widths: number[] }

/** Where an item went: its row, which of its widths fitted (``fit``; -1 none: a dot on the lane's dot strip), the extent
 *  it takes and where its label is (``side``). */
export interface Placed<T> { item: T; row: number; fit: number; from: number; to: number; side: "in" | "right" | "left" }

export const ROW = 18;      // one row of a lane
export const DOTS = 8;      // the strip of dots for what had no room
export const GAP = 6;       // between lanes
const LABEL_GAP = 3;        // between a band and a label beside it

/** Greedy packing, left to right: each item in the first row where its widest label fits, then its narrower ones; what
 *  fits nowhere becomes a dot (fit -1). ``right``: the plot's right edge, where labels turn round. */
export function packRows<T extends LaneItem>(items: T[], maxRows: number, right: number, gap = 6): Placed<T>[] {
  const ends: number[] = [];
  const out: Placed<T>[] = [];
  for (const it of [...items].sort((a, b) => a.x0 - b.x0)) {
    let placed: Placed<T> | null = null;
    for (let f = 0; f < it.widths.length && !placed; f++) {
      const w = it.widths[f];
      let from: number, to: number, side: Placed<T>["side"];
      if (it.x1 > it.x0) {
        if (w <= it.x1 - it.x0) [from, to, side] = [it.x0, it.x1, "in"];
        else if (it.x1 + LABEL_GAP + w <= right) [from, to, side] = [it.x0, it.x1 + LABEL_GAP + w, "right"];
        else [from, to, side] = [it.x0 - LABEL_GAP - w, it.x1, "left"];
      } else if (it.x0 + w <= right) [from, to, side] = [it.x0, it.x0 + w, "right"];
      else [from, to, side] = [it.x0 - w, it.x0, "left"];
      for (let r = 0; r < maxRows; r++) {
        if (r >= ends.length || ends[r] + gap <= from) {
          ends[r] = to;
          placed = { item: it, row: r, fit: f, from, to, side };
          break;
        }
      }
    }
    out.push(placed ?? { item: it, row: -1, fit: -1, from: it.x0, to: it.x1, side: "in" });
  }
  return out;
}

/** The rows a packed lane uses and whether it needs its dot strip. */
export function laneRows<T>(placed: Placed<T>[]): { rows: number; dots: boolean } {
  return { rows: placed.reduce((n, p) => Math.max(n, p.row + 1), 0), dots: placed.some((p) => p.fit < 0) };
}

export function laneHeight(rows: number, dots: boolean): number {
  return rows || dots ? rows * ROW + (dots ? DOTS : 0) + GAP : 0;
}

/** Packs every lane, giving up rows while they need more than ``budget`` px: the lane with the most rows gives one up,
 *  the later lane (the lower one) on a tie, until each is down to one. */
export function fitLanes<T extends LaneItem>(lanes: { items: T[]; maxRows: number }[], right: number, budget: number) {
  const rows = lanes.map((l) => l.maxRows);
  for (;;) {
    const packed = lanes.map((l, i) => packRows(l.items, rows[i], right));
    const heights = packed.map((p) => { const u = laneRows(p); return laneHeight(u.rows, u.dots); });
    if (heights.reduce((a, b) => a + b, 0) <= budget) return { packed, heights };
    let k = -1;
    rows.forEach((n, i) => { if (n > 1 && lanes[i].items.length && (k < 0 || n >= rows[k])) k = i; });
    if (k < 0) return { packed, heights };
    rows[k]--;
  }
}

/** Where a box ``h`` px either side of ``y`` goes to be 2 px clear of the boxes ``near`` it (a set or an array): moved
 *  away from the price, up when ``above`` (else down), to just past each box it touches, until it touches none or is
 *  past ``limit`` (the price's top when above, else its bottom). A move only ever takes it further out, so it ends: put
 *  back where it already was ((a + 2 + 6) - 6 - 2 is a hair short of a), a box still touched the one it had cleared and
 *  was put there again for ever, which froze the page while a scroll or drag came on such a sum. */
export function pushClear(y: number, h: number, near: Iterable<{ y0: number; y1: number }>, above: boolean, limit: number): number {
  const out = () => (above ? y + h < limit : y - h > limit);
  for (let moved = true; moved && !out();) {
    moved = false;
    for (const o of near) {
      if (o.y0 >= y + h + 2 || o.y1 <= y - h - 2) continue;
      const to = above ? o.y0 - 2 - h : o.y1 + 2 + h;
      if (!(above ? to < y : to > y)) continue;
      y = to;
      moved = true;
    }
  }
  return y;
}

export const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const pad2 = (n: number) => String(n).padStart(2, "0");

/** A zone's offset from UTC at a moment, in ms (what UTC needs added for the zone's clock). ``zone``: an IANA name
 *  (America/New_York); none, this browser's. Kept by the quarter hour, within which no zone's offset changes. */
const zoneFormats = new Map<string, Intl.DateTimeFormat | null>();
const zoneOffsets = new Map<string, number>();
export function zoneOffset(t: number, zone?: string): number {
  if (!zone) return -new Date(t).getTimezoneOffset() * 60_000;
  const key = `${zone}|${Math.floor(t / 900_000)}`, kept = zoneOffsets.get(key);
  if (kept != null) return kept;
  if (!zoneFormats.has(zone)) {
    try {
      zoneFormats.set(zone, new Intl.DateTimeFormat("en-US", { timeZone: zone, hourCycle: "h23", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric" }));
    } catch { zoneFormats.set(zone, null); }     // a zone this browser doesn't know: its own
  }
  const f = zoneFormats.get(zone);
  if (!f) return -new Date(t).getTimezoneOffset() * 60_000;
  const p = Object.fromEntries(f.formatToParts(new Date(t)).map((x) => [x.type, Number(x.value)]));
  const off = Date.UTC(p.year, p.month - 1, p.day, p.hour % 24, p.minute) - Math.floor(t / 60_000) * 60_000;
  if (zoneOffsets.size > 20_000) zoneOffsets.clear();
  zoneOffsets.set(key, off);
  return off;
}

/** A moment as the zone's clock shows it, read with the getUTC… methods */
export const zoneClock = (t: number, zone?: string) => new Date(t + zoneOffset(t, zone));
/** The moment a zone's clock (as from zoneClock) shows */
export const fromClock = (w: number, zone?: string) => w - zoneOffset(w - zoneOffset(w, zone), zone);

/** A moment in a flag: `17 Sep 07:42`, in the chart's zone (the axis's). */
export function shortWhen(ms: number, zone?: string): string {
  const d = zoneClock(ms, zone);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`;
}

type Unit = "h" | "d" | "w" | "m" | "y";
const HOUR = 3_600_000, DAY = 86_400_000;
const STEPS: [Unit, number, number][] = [
  ["h", 1, HOUR], ["h", 2, 2 * HOUR], ["h", 3, 3 * HOUR], ["h", 6, 6 * HOUR], ["h", 12, 12 * HOUR],
  ["d", 1, DAY], ["d", 2, 2 * DAY], ["w", 1, 7 * DAY], ["m", 1, 30.44 * DAY], ["m", 2, 60.88 * DAY], ["m", 3, 91.3 * DAY],
  ["m", 6, 182.6 * DAY], ["y", 1, 365.25 * DAY], ["y", 2, 730.5 * DAY], ["y", 5, 1826 * DAY],
];

/** Date ticks for [t0, t1] drawn ``width`` px wide, at least ``minPx`` apart: on the hour, at midnight, on Mondays, on
 *  the 1st of a month or on 1 January (by ``zone``'s clock; none, this browser's), whichever step first leaves the room.
 *  Labels: `14:00`, `17 Sep`, `Sep`, `2027`. */
export function timeTicks(t0: number, t1: number, width: number, minPx = 90, zone?: string): { t: number; label: string }[] {
  const span = t1 - t0;
  if (!(span > 0) || !(width > 0)) return [];
  const [unit, n] = STEPS.find(([, , ms]) => (ms / span) * width >= minPx) ?? STEPS[STEPS.length - 1];
  const d = zoneClock(t0, zone);     // the zone's clock, read and stepped with the UTC methods
  d.setUTCMinutes(0, 0, 0);
  if (unit !== "h") d.setUTCHours(0);
  if (unit === "w") d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7));     // back to Monday
  if (unit === "m" || unit === "y") d.setUTCDate(1);
  if (unit === "y") d.setUTCMonth(0);
  const on = () => unit === "h" ? d.getUTCHours() % n === 0 : unit === "m" ? d.getUTCMonth() % n === 0 : unit === "y" ? d.getUTCFullYear() % n === 0 : true;
  const next = () => {
    if (unit === "h") d.setUTCHours(d.getUTCHours() + 1);
    else if (unit === "d") d.setUTCDate(d.getUTCDate() + 1);
    else if (unit === "w") d.setUTCDate(d.getUTCDate() + 7);
    else if (unit === "m") d.setUTCMonth(d.getUTCMonth() + 1);
    else d.setUTCFullYear(d.getUTCFullYear() + 1);
  };
  const out: { t: number; label: string }[] = [];
  let skip = 0;      // days stepped by 2 count from the first tick
  for (let i = 0; i < 2000 && out.length < 200; i++, next()) {
    const t = fromClock(d.getTime(), zone);
    if (t > t1) break;
    if (t < t0 || !on()) continue;
    if (unit === "d" && n > 1 && skip++ % n) continue;
    const day = `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`;
    const label = unit === "h" ? (d.getUTCHours() === 0 ? day : `${pad2(d.getUTCHours())}:00`)
      : unit === "d" || unit === "w" ? day
      : unit === "m" ? (d.getUTCMonth() === 0 ? String(d.getUTCFullYear()) : MONTHS[d.getUTCMonth()])
      : String(d.getUTCFullYear());
    out.push({ t, label });
  }
  return out;
}

/** The chart's time axis, in bars: each bar takes the same width, so the nights and weekends a market is shut take none
 *  (the time between two bars, however long, is one bar's width). ``at(t)``: a time's place in bars (fractional; before
 *  the first bar and after the last, by the usual step between bars); ``time(i)``: the time at a place. */
export function barAxis(ts: number[]): { at: (t: number) => number; time: (i: number) => number; step: number } {
  const n = ts.length;
  const gaps = ts.slice(1).map((t, i) => t - ts[i]).sort((a, b) => a - b);
  const step = gaps.length ? gaps[gaps.length >> 1] || 1 : 1;
  const at = (t: number) => {
    if (!n) return 0;
    if (t <= ts[0]) return (t - ts[0]) / step;
    if (t >= ts[n - 1]) return n - 1 + (t - ts[n - 1]) / step;
    let lo = 0, hi = n - 1;
    while (hi - lo > 1) { const m = (lo + hi) >> 1; if (ts[m] <= t) lo = m; else hi = m; }
    return lo + (t - ts[lo]) / (ts[hi] - ts[lo] || 1);
  };
  const time = (i: number) => {
    if (!n) return 0;
    if (i <= 0) return ts[0] + i * step;
    if (i >= n - 1) return ts[n - 1] + (i - n + 1) * step;
    const k = Math.floor(i);
    return ts[k] + (i - k) * (ts[k + 1] - ts[k]);
  };
  return { at, time, step };
}

/** Date ticks for bars drawn ``width`` px wide on a bar axis: timeTicks at the density the bars give an hour of trading,
 *  placed by ``xOf``, then thinned to ``minPx`` apart, the ticks that name a day (or month, year) kept before the hours, so
 *  a session's first tick after a night shut still says which day it is. */
export function barTicks(ts: number[], width: number, xOf: (t: number) => number, minPx = 90, zone?: string): { t: number; label: string; x: number }[] {
  const n = ts.length;
  if (n < 2 || !(width > 0)) return [];
  const { step } = barAxis(ts);
  const pxPerMs = width / (n - 1) / step;
  const t0 = ts[0], t1 = ts[n - 1];
  const all = timeTicks(t0, t1, (t1 - t0) * pxPerMs, minPx, zone).map((k) => ({ ...k, x: xOf(k.t) }));
  const named = (l: string) => !l.includes(":");
  const kept: typeof all = [];
  for (const k of [...all.filter((k) => named(k.label)), ...all.filter((k) => !named(k.label))]) {
    if (kept.every((o) => Math.abs(o.x - k.x) >= minPx * 0.75)) kept.push(k);
  }
  kept.sort((a, b) => a.x - b.x);
  // an hour's tick on another day than the tick before it (a session opening after a night shut) names its day
  const dayOf = (t: number) => { const d = zoneClock(t, zone); return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`; };
  return kept.map((k, i) => (i && !named(k.label) && dayOf(k.t) !== dayOf(kept[i - 1].t) ? { ...k, label: dayOf(k.t) } : k));
}
