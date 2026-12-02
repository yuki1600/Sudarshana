import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, type FinanceBar, type FinanceEvent, type FinanceEventKind, type FinanceSuggest } from "./api";
import { barAxis, barTicks, DOTS, fitLanes, fromClock, GAP, laneRows, MONTHS, pushClear, ROW, shortWhen, zoneClock, type LaneItem } from "./financeLanes";
import { SIGN_NAMES, SIGNS } from "./format";
import { useKept, useSaved } from "./hooks";
import { Icon } from "./Icons";
import { useChart } from "./store";

/** Preset window → Yahoo/CCXT range + interval; `ms` is the fixed span pan keeps while sliding: H a day of 5-minute
 *  bars, D a week of 15-minute bars, W a month of hourly bars (a month of daily bars was W again, so there is no M) */
const RANGES: { id: string; label: string; range: string; interval: string; ms: number }[] = [
  { id: "H", label: "H", range: "1d", interval: "5m", ms: 86_400_000 },
  { id: "D", label: "D", range: "5d", interval: "15m", ms: 7 * 86_400_000 },
  { id: "W", label: "W", range: "1mo", interval: "60m", ms: 30 * 86_400_000 },
  { id: "3M", label: "3M", range: "3mo", interval: "1d", ms: 90 * 86_400_000 },
  { id: "6M", label: "6M", range: "6mo", interval: "1d", ms: 180 * 86_400_000 },
  { id: "Y", label: "Y", range: "1y", interval: "1d", ms: 365 * 86_400_000 },
];
/** How far back Yahoo keeps intraday bars (a day short, as the server asks): H and D 60 days, W two years; a timeframe
 *  is greyed while the view is older than that */
const YAHOO_KEEPS: Record<string, { ms: number; tip: string }> = {
  "5m": { ms: 59 * 86_400_000, tip: "Yahoo keeps 5-minute bars for the last 60 days" },
  "15m": { ms: 59 * 86_400_000, tip: "Yahoo keeps 15-minute bars for the last 60 days" },
  "60m": { ms: 729 * 86_400_000, tip: "Yahoo keeps hourly bars for the last two years" },
};
/** How many timeframe-lengths to prefetch so pan slides locally without waiting on the network. */
const PAN_BUFFER = 3;
/** Distinct finance colours + stroke patterns (Rahu/Ketu share a tint elsewhere in the app). */
const GRAHAS: { id: string; abbr: string; color: string; dash: string }[] = [
  { id: "Sun", abbr: "Su", color: "#e8590c", dash: "" },
  { id: "Moon", abbr: "Mo", color: "#1c7ed6", dash: "2 3" },
  { id: "Mars", abbr: "Ma", color: "#e03131", dash: "6 3" },
  { id: "Mercury", abbr: "Me", color: "#2f9e44", dash: "1 2.5" },
  { id: "Jupiter", abbr: "Ju", color: "#f59f00", dash: "8 3 2 3" },
  { id: "Venus", abbr: "Ve", color: "#d6336c", dash: "4 2 1 2" },
  { id: "Saturn", abbr: "Sa", color: "#5f3dc4", dash: "10 4" },
  { id: "Rahu", abbr: "Ra", color: "#0c8599", dash: "3 2 3 5" },
  { id: "Ketu", abbr: "Ke", color: "#868e96", dash: "1 1.5" },
  { id: "Uranus", abbr: "Ur", color: "#15aabf", dash: "5 3 1 3" },
  { id: "Neptune", abbr: "Ne", color: "#4c6ef5", dash: "2 4" },
  { id: "Pluto", abbr: "Pl", color: "#ae3ec9", dash: "7 2 1 2" },
];
/** The events chosen in the Events drop-down, in the order they are drawn, top to bottom. The Moon's phases are not
 *  among them: they are drawn whenever Mo is chosen */
const EVENT_KINDS: { id: FinanceEventKind; label: string }[] = [
  { id: "ingress", label: "Sign entry" },
  { id: "eclipse", label: "Eclipse" },
  { id: "station", label: "Retrogression" },
  { id: "combustion", label: "Combustion" },
  { id: "conjunction", label: "Conjunction" },
  { id: "opposition", label: "Opposition" },
];
/** Drawn on the candles, not in a lane: the Moon's phases (while Mo is chosen too) and the eclipses (whatever grahas are) */
const ON_CANDLES = new Set<string>(["phase", "eclipse"]);
/** Drawn on the candles too, like the Moon's marks: a conjunction over its candle, an opposition under it */
const isAspect = (e: FinanceEvent) => e.kind === "conjunction" || e.kind === "opposition";
const ASPECT_H = 12;    // an aspect's icon and names, top to bottom
/** The lanes over the price (sign entries) and under it (retrogression, combustion); the names short enough for the price
 *  axis's column */
const LANES: { name: string; top: boolean; rows: number; kinds: FinanceEventKind[] }[] = [
  { name: "Signs", top: true, rows: 9, kinds: ["ingress"] },
  { name: "Retro", top: false, rows: 9, kinds: ["station"] },
  { name: "Combust", top: false, rows: 9, kinds: ["combustion"] },
];
/** The share of the chart's height the price keeps at least: the lanes take as many rows as they need until then */
const PRICE_MIN = 0.4;
const TOP = 4;          // above the top lanes
const AXIS = 22;        // the date ticks under everything
/** The Moon marks' sizes (a phase's radius; an eclipse's is 2px more) and distances from the candles around them, in the
 *  chart's settings */
const MARK_SIZES: [string, string][] = [["7", "Small"], ["9", "Medium"], ["12", "Large"]];
const MARK_GAPS = ["8", "16", "24", "32", "48"];
const PAD = { r: 56, l: 10 };
const FLAG_PAD = 5;     // inside a flag, either side of its text
const DAY = 86_400_000;

const TITHIS = ["Pratipada", "Dvitiya", "Tritiya", "Chaturthi", "Panchami", "Shasthi", "Saptami", "Ashtami", "Navami",
  "Dashami", "Ekadashi", "Dvadashi", "Trayodashi", "Chaturdashi"];
/** Tithi n (1 .. 30) by name: Purnima and Amavasya alone, the rest with their paksha (as the server names them) */
const tithiName = (n: number) => n === 15 ? "Purnima" : n === 30 ? "Amavasya" : `${n < 15 ? "Shukla" : "Krishna"} ${TITHIS[(n - 1) % 15]}`;

function grahaStyle(id: string) {
  return GRAHAS.find((g) => g.id === id) ?? GRAHAS[0];
}

const signName = (abbr?: string | null) => (abbr ? SIGN_NAMES[SIGNS.indexOf(abbr)] ?? abbr : "");

function fmtPrice(n: number | null | undefined, currency?: string | null) {
  if (n == null || Number.isNaN(n)) return "—";
  const abs = Math.abs(n);
  const digits = abs >= 1000 ? 2 : abs >= 1 ? 2 : 4;
  const s = n.toLocaleString(undefined, { maximumFractionDigits: digits, minimumFractionDigits: digits });
  return currency ? `${s} ${currency}` : s;
}

/** Today, yyyy-mm-dd, by this browser's clock */
function todayIso() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** The footer's moment in ``zone`` (none: this browser's) */
function fmtWhen(ms: number, intraday: boolean, zone?: string) {
  const d = new Date(ms), timeZone = safeZone(zone);
  return intraday
    ? d.toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", timeZone })
    : d.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric", timeZone });
}

/** A zone this browser knows, else none (its own) */
function safeZone(zone?: string | null) {
  if (!zone) return undefined;
  try { new Intl.DateTimeFormat(undefined, { timeZone: zone }); return zone; } catch { return undefined; }
}

/** A zone's place, for the time zone picker: `New York`, `UTC` */
const zonePlace = (zone: string) => zone.split("/").pop()!.replace(/_/g, " ");

const pad2 = (n: number) => String(n).padStart(2, "0");
/** An event's moment in full, `17 Sep 2026, 07:42`, in the chart's zone (the axis's) */
function fullWhen(ms: number, zone?: string) {
  const d = zoneClock(ms, zone);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}, ${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`;
}
/** That zone's short name at a moment (IST, GMT+5:30, EDT) */
function zoneAt(ms: number, zone?: string) {
  try { return new Intl.DateTimeFormat(undefined, { timeZoneName: "short", timeZone: zone }).formatToParts(new Date(ms)).find((p) => p.type === "timeZoneName")?.value ?? ""; } catch { return ""; }
}

function niceTicks(lo: number, hi: number, n = 5) {
  const span = hi - lo || 1;
  const step = 10 ** Math.floor(Math.log10(span / n));
  const err = n / (span / step);
  const mult = err <= 0.15 ? 10 : err <= 0.35 ? 5 : err <= 0.75 ? 2 : 1;
  const s = step * mult;
  const start = Math.ceil(lo / s) * s;
  const ticks: number[] = [];
  for (let v = start; v <= hi + s * 1e-9; v += s) ticks.push(v);
  return ticks;
}

function nearestBar(bars: FinanceBar[], t: number) {
  let best = bars[0], bestD = Infinity;
  for (const b of bars) {
    const d = Math.abs(b.t - t);
    if (d < bestD) { best = b; bestD = d; }
  }
  return best;
}

/** Local midnight before a moment: a daily bar stands for its whole day */
function dayStart(ms: number) {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** The bar a moment falls in, by its index: the last one starting at or before it (for daily bars, by the day); -1 before the
 *  first bar or past the last bar's span */
function barAt(bars: FinanceBar[], t: number, intraday: boolean) {
  const start = (b: FinanceBar) => (intraday ? b.t : dayStart(b.t));
  let lo = 0, hi = bars.length - 1, at = -1;
  while (lo <= hi) {
    const m = (lo + hi) >> 1;
    if (start(bars[m]) <= t) { at = m; lo = m + 1; } else hi = m - 1;
  }
  if (at < 0) return -1;
  const step = bars.length > 1 ? (bars[bars.length - 1].t - bars[0].t) / (bars.length - 1) : DAY;
  return at === bars.length - 1 && t - start(bars[at]) > Math.max(step, intraday ? 0 : DAY) ? -1 : at;
}

/** Body the event is “about” — combustion is the planet, not the Sun. */
function eventActor(e: FinanceEvent, grahas: Set<string>) {
  if (e.kind === "combustion") return e.bodies.find((b) => b !== "Sun") ?? e.bodies[0];
  if (e.kind === "phase") return "Moon";
  return e.bodies.find((b) => grahas.has(b)) ?? e.bodies[0];
}

function eventMatches(e: FinanceEvent, grahas: Set<string>) {
  if (e.kind === "eclipse") return true;      // a phase is the Moon's: shown while Mo is chosen, as its bodies say
  if (e.kind === "combustion") return grahas.has(e.bodies.find((b) => b !== "Sun") ?? "");
  return e.bodies.some((b) => grahas.has(b));
}

function eventColor(e: FinanceEvent, grahas: Set<string>) {
  return grahaStyle(eventActor(e, grahas)).color;
}

function eventAbbr(e: FinanceEvent, grahas: Set<string>) {
  return grahaStyle(eventActor(e, grahas)).abbr;
}

const isPeriod = (e: FinanceEvent) => e.t_end != null;

/** The stretch an event stands for, highlighted while it is hovered: a period's own span; a sign entry's stay in the sign,
 *  until the graha's next entry (or on past the data); nothing for a moment */
function stretchOf(e: FinanceEvent, events: FinanceEvent[]): { from: number; to: number } | null {
  if (isPeriod(e)) return { from: e.t, to: e.t_end! };
  if (e.kind !== "ingress") return null;
  const next = events.reduce((m, o) => (o.kind === "ingress" && o.bodies[0] === e.bodies[0] && o.t > e.t ? Math.min(m, o.t) : m), Infinity);
  return { from: e.t, to: next };
}

/** The index of the last bar opening at or before ``t``; -1 before the first */
function lastOpened(bars: FinanceBar[], t: number) {
  let lo = 0, hi = bars.length - 1, at = -1;
  while (lo <= hi) {
    const m = (lo + hi) >> 1;
    if (bars[m].t <= t) { at = m; lo = m + 1; } else hi = m - 1;
  }
  return at;
}

/** The price's change over [from, to] in %, and the two bars it is taken on. Start: the latest open or close at or before
 *  it, so the open of the bar it starts in (mid-session), or the close of the last bar before it (when it starts while
 *  the market is shut); the first bar's open when it starts before the bars. End: the close of the bar it ends in, or of
 *  the last bar before it when it ends while the market is shut; the latest close while it is still running. */
type Change = { pct: number; from: FinanceBar; fromOpen: boolean; to: FinanceBar };
function changeOver(bars: FinanceBar[], from: number, to: number): Change | null {
  if (!bars.length || from > bars[bars.length - 1].e) return null;
  const j = lastOpened(bars, to);
  if (j < 0) return null;
  const i = lastOpened(bars, from), a = bars[Math.max(i, 0)];
  const fromOpen = (i < 0 || from < a.e) && a.o != null;
  const start = fromOpen ? a.o! : a.c, end = bars[j].c;
  return start ? { pct: ((end - start) / start) * 100, from: a, fromOpen, to: bars[j] } : null;
}

/** How much of the Moon a tithi's mark shows lit: a fifteenth more each tithi of the bright half (Purnima all of it), a
 *  fifteenth less each of the dark half (Amavasya none) */
const litShare = (n: number) => (n <= 15 ? n : 30 - n) / 15;

/** The lit part of a Moon drawn at (x, y), radius r, ``share`` of its disc lit: the lit limb a half circle (on the right
 *  while waxing, the left while waning) closed by the terminator, a half ellipse whose width gives the share */
function litPath(x: number, y: number, r: number, share: number, waxing: boolean) {
  const c = 1 - 2 * share, rx = r * Math.abs(c);
  const limb = waxing ? 1 : 0, term = waxing === c > 0 ? 0 : 1;
  return `M${x},${y - r} A${r},${r} 0 0 ${limb} ${x},${y + r} A${rx},${r} 0 0 ${term} ${x},${y - r} Z`;
}

/** What a hover says of an event: its title and lines, every moment with its date, time and zone */
function describe(e: FinanceEvent, zone?: string): { title: string; lines: string[] } {
  const at = (ms: number) => `${fullWhen(ms, zone)} ${zoneAt(ms, zone)}`.trim();
  if (isPeriod(e)) {
    const end = e.t_end!;
    const days = (end - e.t) / DAY;
    const long = days >= 1 ? `${Math.round(days)} day${Math.round(days) === 1 ? "" : "s"}` : `${Math.round(days * 24)} hours`;
    const signs = e.sign && e.sign_to ? (e.sign === e.sign_to ? `in ${signName(e.sign)}` : `${signName(e.sign)} → ${signName(e.sign_to)}`) : "";
    return {
      title: e.detail || e.label,
      lines: [`${e.open_start ? "before " : ""}${fullWhen(e.t, zone)} – ${e.open_end ? "after " : ""}${at(end)}`,
        [e.open_start || e.open_end ? "" : long, signs].filter(Boolean).join(" · ")].filter(Boolean),
    };
  }
  if (e.kind === "phase") {
    const name = tithiName(e.tithi ?? 15);
    return { title: e.label, lines: [`${name} ends ${at(e.t)}`, ...(e.t_start != null ? [`began ${fullWhen(e.t_start, zone)}`] : []),
      `the Moon ${Math.round(litShare(e.tithi ?? 15) * 100)}% lit`] };
  }
  if (e.kind === "conjunction" || e.kind === "opposition") {
    return { title: e.detail || e.label, lines: [at(e.t), ...(e.sign ? [`in ${signName(e.sign)} ${Math.floor(e.deg ?? 0)}°`] : [])] };
  }
  return { title: e.detail || e.label, lines: [at(e.t)] };
}

// a label's width as drawn (11px in the page's font): the lanes' packing needs it before anything is drawn
let measurer: CanvasRenderingContext2D | null | undefined;
let family = "";
/** each label's width once: a drag lays the lanes out on every frame */
const measured = new Map<string, number>();
function textW(text: string, bold = false) {
  if (measurer === undefined) {
    measurer = document.createElement("canvas").getContext("2d");
    family = getComputedStyle(document.body).fontFamily || "sans-serif";
  }
  if (!measurer) return text.length * 6.4;
  const key = `${bold ? 1 : 0}${text}`;
  let w = measured.get(key);
  if (w == null) {
    if (measured.size > 5000) measured.clear();
    measurer.font = `${bold ? 700 : 500} 11px ${family}`;
    measured.set(key, (w = measurer.measureText(text).width));
  }
  return w;
}

/** A label's pieces: the graha's abbreviation in its colour, the rest in ink, a time muted; ``full``: with the time */
type Part = { text: string; color?: string; muted?: boolean };
function flagParts(e: FinanceEvent, full: boolean, zone?: string): Part[] {
  const g = grahaStyle(e.bodies[0]);
  return [{ text: g.abbr, color: g.color }, { text: ` → ${e.sign ?? ""}` }, ...(full ? [{ text: ` ${shortWhen(e.t, zone)}`, muted: true }] : [])];
}

/** A conjunction's or opposition's icon, ASPECT_W wide: its two grahas as dots in their colours, overlapping for a
 *  conjunction, apart on a line for an opposition, each graha's abbreviation in its colour on its side (the icon centred
 *  on the moment); what it is, where and when on hover */
const ASPECT_W = 20;
const ASPECT_GAP = 3;     // between the icon and a name
const aspectSide = (e: FinanceEvent) => Math.max(...e.bodies.slice(0, 2).map((b) => textW(grahaStyle(b).abbr, true)));
const aspectW = (e: FinanceEvent) => ASPECT_W + 2 * (aspectSide(e) + ASPECT_GAP);

/** A period's band colour: retrogression red, combustion black */
const bandColor = (e: FinanceEvent) => (e.kind === "station" ? "var(--weak)" : "var(--ink)");
const partsW = (parts: Part[]) => parts.reduce((w, p) => w + textW(p.text, !!p.color), 0) + 2 * FLAG_PAD + 2;

/** ``at``: a moment's x, where its dot goes when it has no room (an aspect's item starts left of it) */
interface LaneEvent extends LaneItem { e: FinanceEvent; at: number }
/** A hovered event and where its callout goes */
interface Hit { e: FinanceEvent; x: number; y: number; above: boolean }
/** The price scale set by hand: its middle and half its height, in price; null fits the price in view */
type YView = { mid: number; half: number };

function PriceChart({
  bars, lo: from, hi: to, fullBars, events, style, tool, grahas, hoverBar, setHoverBar, selection, setSelection,
  yView, setYView, markR, markGap, onPan, onZoom, width, height, intraday, zone, onLatest,
}: {
  /** the bars in view, and a part of a bar either side when the view starts or ends between bars */
  bars: FinanceBar[];
  /** where the view starts and ends, in bars of ``bars`` (fractional: a drag moves it smoothly, a bar at a time or less) */
  lo: number;
  hi: number;
  /** every bar loaded, for the change across a hovered stretch */
  fullBars: FinanceBar[];
  /** the events to draw: the chosen kinds, of the chosen grahas */
  events: FinanceEvent[];
  style: "line" | "candle";
  tool: "pan" | "measure";
  grahas: Set<string>;
  hoverBar: FinanceBar | null;
  setHoverBar: (b: FinanceBar | null) => void;
  selection: { a: number; b: number } | null;
  setSelection: (s: { a: number; b: number } | null) => void;
  /** the price scale as dragged or scrolled on its axis; null: fitted to the price in view */
  yView: YView | null;
  setYView: (v: YView | null) => void;
  /** a Moon mark's radius (an eclipse's 2px more), and its distance from the candles around it */
  markR: number;
  markGap: number;
  /** a drag: the view moves ``bars`` later (earlier when negative) */
  onPan: (bars: number) => void;
  /** a scroll: the view ``scale`` times narrower, about the point ``frac`` of the way across it */
  onZoom: (scale: number, frac: number) => void;
  width: number;
  height: number;
  intraday: boolean;
  /** the zone its times are told in (an IANA name); none, this browser's */
  zone?: string;
  /** away from the latest bars: back to them (the arrow at the price's bottom right) */
  onLatest?: () => void;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<
    | { mode: "pan"; pointerId: number; lastX: number; moved: boolean; startY: number; startMid: number | null }
    | { mode: "sel"; pointerId: number; startT: number }
    | { mode: "scale"; pointerId: number; startY: number; start: YView }
    | null
  >(null);
  const [panning, setPanning] = useState(false);
  const [scaling, setScaling] = useState(false);
  const [hover, setHover] = useState<Hit | null>(null);
  const plotW = Math.max(40, width - PAD.l - PAD.r);
  const left = PAD.l, right = PAD.l + plotW;
  // time runs in bars, each the same width, so the hours and days a market is shut take no room
  const axis = useMemo(() => barAxis(bars.map((b) => b.t)), [bars]);
  const slots = Math.max(to - from, 1e-6);
  const xAt = (t: number) => PAD.l + ((axis.at(t) - from) / slots) * plotW;
  const tAt = (x: number) => axis.time(from + ((x - PAD.l) / plotW) * slots);
  const t0 = axis.time(from), t1 = axis.time(to);

  const inView = useMemo(
    () => events.filter((e) => (isPeriod(e) ? e.t <= t1 && e.t_end! >= t0 : e.t >= t0 && e.t <= t1)),
    [events, t0, t1],
  );

  // the lanes: each event's row, packed so nothing overlaps, as many rows as they need: the price shrinks to make room,
  // and only when it would get under PRICE_MIN of the height do the lanes give up rows
  // each event's label widths (with its time, and without), worked out once for its events, not on every frame of a drag
  const labelW = useMemo(() => new Map(events.map((e) => [e, isPeriod(e)
    ? [textW(eventAbbr(e, grahas), true) + 8, 0]
    : [partsW(flagParts(e, true, zone)), partsW(flagParts(e, false, zone))]])), [events, grahas, zone]);
  const lanes = useMemo(() => {
    const x = (t: number) => PAD.l + ((axis.at(t) - from) / slots) * plotW;
    const items: LaneEvent[][] = LANES.map((l) => inView.filter((e) => l.kinds.includes(e.kind)).map((e) => {
      if (isPeriod(e)) {
        const x0 = Math.max(left, x(e.t)), x1 = Math.min(right, x(e.t_end!));
        return { e, x0, x1: Math.max(x1, x0 + 2), at: x0, widths: labelW.get(e)! };
      }
      return { e, x0: x(e.t), x1: x(e.t), at: x(e.t), widths: labelW.get(e)! };
    }));
    const { packed, heights } = fitLanes(LANES.map((l, i) => ({ items: items[i], maxRows: l.rows })), right, Math.max(0, height * (1 - PRICE_MIN) - AXIS - TOP));
    return { packed, heights };
  }, [inView, labelW, axis, from, slots, plotW, left, right, height]);

  const laneY: number[] = [];
  let y = TOP;
  LANES.forEach((l, i) => { if (l.top) { laneY[i] = y; y += lanes.heights[i]; } });
  const padT = Math.max(y, 12);
  let below = 0;
  LANES.forEach((l, i) => { if (!l.top) below += lanes.heights[i]; });
  const baseY = Math.max(padT + 40, height - AXIS - below);
  y = baseY;
  LANES.forEach((l, i) => { if (!l.top) { laneY[i] = y + GAP; y += lanes.heights[i]; } });
  const plotH = baseY - padT;
  const geo = LANES.map((_, i) => ({ ...laneRows(lanes.packed[i]), y: laneY[i] }));
  // row 0 sits nearest the price, the dots between it and the price
  const rowTop = (i: number, r: number) => {
    const g = geo[i];
    return LANES[i].top ? g.y + (g.rows - 1 - r) * ROW : g.y + (g.dots ? DOTS : 0) + r * ROW;
  };
  const dotsY = (i: number) => (LANES[i].top ? geo[i].y + geo[i].rows * ROW + DOTS / 2 : geo[i].y + DOTS / 2);

  // the Moon's marks on the candles: the chosen tithis, an eclipse in place of its New or Full Moon's mark
  const marks = useMemo(() => {
    const out: { i: number; bar: FinanceBar; e: FinanceEvent; above: boolean }[] = [];
    const at = new Map<string, number>();
    for (const e of inView) {
      if (!ON_CANDLES.has(e.kind)) continue;
      const above = e.kind === "phase" ? e.place !== "below" : e.eclipse === "lunar";
      const i = barAt(bars, e.t, intraday);
      if (i < 0) continue;
      const bar = bars[i], key = `${bar.t}${above}`, had = at.get(key);
      if (had == null) { at.set(key, out.length); out.push({ i, bar, e, above }); }
      else if (e.kind === "eclipse") out[had] = { i, bar, e, above };
    }
    return out;
  }, [inView, bars, intraday]);

  // the price fitted to the bars whose middle is in view (a bar half in at an edge doesn't rescale it)
  const fitted = bars.filter((_, i) => i >= from - 0.5 && i <= to + 0.5);
  const lo = Math.min(...fitted.map((b) => b.l ?? b.c)), hi = Math.max(...fitted.map((b) => b.h ?? b.c));
  // the fitted price leaves room for the marks: a Moon's, and an aspect's beyond it
  const aspectsOn = inView.some(isAspect);
  const room = marks.length || aspectsOn ? markGap + (marks.length ? 2 * (markR + 2) + 2 : 0) + (aspectsOn ? ASPECT_H + 4 : 0) : 0;
  const pad = Math.max((hi - lo) * 0.06, (room * (hi - lo)) / Math.max(plotH - 2 * room, 1)) || hi * 0.02 || 1;
  const auto0 = lo - pad, auto1 = hi + pad;
  const y0 = yView ? yView.mid - yView.half : auto0, y1 = yView ? yView.mid + yView.half : auto1;
  // the scale as it is now (fitted until set by hand), ``f`` times as tall in price about its middle, within reason
  const scaled = (from: YView | null, f: number): YView => {
    const cur = from ?? { mid: (auto0 + auto1) / 2, half: (auto1 - auto0) / 2 }, span = auto1 - auto0 || 1;
    return { mid: cur.mid, half: Math.min(span * 25, Math.max(span * 0.01, cur.half * f)) };
  };
  const yAt = (c: number) => padT + (1 - (c - y0) / (y1 - y0 || 1)) * plotH;
  const yTicks = niceTicks(y0, y1);
  const tTicks = barTicks(bars.map((b) => b.t), (plotW * Math.max(bars.length - 1, 1)) / slots, xAt, 90, zone);
  const candleW = Math.max(2, Math.min(10, (plotW / (slots + 1)) * 0.65));

  // what the drawing depends on but the pointer doesn't: the memoized parts below are redrawn only when one changes, not
  // on every move of the pointer (thousands of candles, marks and flags were rebuilt on each)
  const view = [bars, axis, from, slots, plotW, y0, y1, padT, plotH, baseY, height, candleW, style, markGap, markR, intraday] as const;

  // a mark over its candle, markGap clear of the highest high around it (under the lowest low for the marks below): its
  // candle, two either side, and any more that crowd in under the mark when zoomed out. Placed by price, so it moves and
  // stretches with the price
  // (``half``: the mark's half width)
  const edgeY = (i: number, above: boolean, half: number) => {
    const x = xAt(bars[i].t);
    const near = (k: number) => Math.abs(k - i) <= 2 || Math.abs(xAt(bars[k].t) - x) <= half + candleW / 2 + 4;
    const value = (b: FinanceBar) => (style === "line" ? b.c : above ? b.h ?? b.c : b.l ?? b.c);
    let edge = value(bars[i]);
    for (let k = i - 1; k >= 0 && near(k); k--) edge = above ? Math.max(edge, value(bars[k])) : Math.min(edge, value(bars[k]));
    for (let k = i + 1; k < bars.length && near(k); k++) edge = above ? Math.max(edge, value(bars[k])) : Math.min(edge, value(bars[k]));
    return yAt(edge);
  };
  const markY = (m: { i: number; bar: FinanceBar; above: boolean; e: FinanceEvent }) => {
    const r = m.e.kind === "eclipse" ? markR + 2 : markR;
    return m.above ? edgeY(m.i, true, r) - markGap - r : edgeY(m.i, false, r) + markGap + r;
  };

  // the conjunctions over their candles and the oppositions under them, markGap clear of the price around them as the
  // Moon's marks are, and moved out past a Moon's mark or another aspect they would touch. What is in the way is looked up
  // by 32 px columns, and one pushed out past the price is left out (it was clipped anyway): zoomed out, every aspect of a
  // column was tried against all the others again on each move, which held the page for seconds
  const placed = useMemo(() => {
    const markAt = marks.map((m) => ({ m, x: xAt(m.bar.t), y: markY(m) }));
    type Box = { x0: number; x1: number; y0: number; y1: number; above: boolean };
    const COL = 32, cols = new Map<number, Box[]>();
    const add = (b: Box) => {
      for (let c = Math.floor(b.x0 / COL); c <= Math.floor(b.x1 / COL); c++) {
        const list = cols.get(c);
        if (list) list.push(b); else cols.set(c, [b]);
      }
    };
    markAt.forEach(({ m, x, y }) => {
      const r = m.e.kind === "eclipse" ? markR + 2 : markR;
      add({ x0: x - r, x1: x + r, y0: y - r, y1: y + r, above: m.above });
    });
    const aspects: { e: FinanceEvent; x: number; y: number; w: number; above: boolean }[] = [];
    const h = ASPECT_H / 2;
    for (const e of inView) {
      if (!isAspect(e)) continue;
      const i = barAt(bars, e.t, intraday);
      if (i < 0) continue;
      const above = e.kind === "conjunction", x = xAt(bars[i].t), w = aspectW(e);
      const near = new Set<Box>();
      for (let c = Math.floor((x - w / 2 - 2) / COL); c <= Math.floor((x + w / 2 + 2) / COL); c++) {
        for (const o of cols.get(c) ?? []) if (o.above === above && o.x0 < x + w / 2 + 2 && o.x1 > x - w / 2 - 2) near.add(o);
      }
      const y = pushClear(above ? edgeY(i, true, w / 2) - markGap - h : edgeY(i, false, w / 2) + markGap + h, h, near,
        above, above ? padT : baseY);
      if (above ? y + h < padT : y - h > baseY) continue;
      add({ x0: x - w / 2, x1: x + w / 2, y0: y - h, y1: y + h, above });
      aspects.push({ e, x, y, w, above });
    }
    return { markAt, aspects };
  }, [marks, inView, ...view]);

  // what the pointer can land on: each flag, band and dot, and each Moon mark
  const hits = useMemo(() => {
    const out: { x0: number; x1: number; y0: number; y1: number; hit: Hit }[] = [];
    lanes.packed.forEach((laid, i) => laid.forEach((p) => {
      const top = LANES[i].top;
      const yy = p.fit < 0 ? dotsY(i) - DOTS / 2 : rowTop(i, p.row);
      const h = p.fit < 0 ? DOTS : ROW;
      const x = isPeriod(p.item.e) ? (Math.max(left, p.item.x0) + Math.min(right, p.item.x1)) / 2 : p.item.at;
      const [x0, x1] = p.fit < 0 ? (isPeriod(p.item.e) ? [p.item.x0, p.item.x1] : [p.item.at - 4, p.item.at + 4]) : [p.from, p.to];
      out.push({ x0: x0 - 2, x1: x1 + 2, y0: yy, y1: yy + h, hit: { e: p.item.e, x, y: top ? padT : baseY, above: !top } });
    }));
    placed.markAt.forEach(({ m, x, y: my }) => {
      const up = m.above ? my > 90 : my > height - 90;     // away from the candle, unless that runs off the chart
      const r = markR + 4;
      out.push({ x0: x - r, x1: x + r, y0: my - r, y1: my + r, hit: { e: m.e, x, y: my + (up ? -r - 2 : r + 2), above: up } });
    });
    placed.aspects.forEach((a) => {
      const up = a.above ? a.y > 90 : a.y > height - 90, h = ASPECT_H / 2 + 2;
      out.push({ x0: a.x - a.w / 2, x1: a.x + a.w / 2, y0: a.y - h, y1: a.y + h, hit: { e: a.e, x: a.x, y: a.y + (up ? -h : h), above: up } });
    });
    return out;
  }, [lanes, placed, left, right, padT, baseY, height, markR]);

  const point = (clientX: number, clientY: number, el: Element) => {
    const rect = el.getBoundingClientRect();
    return { x: ((clientX - rect.left) / rect.width) * width, y: ((clientY - rect.top) / rect.height) * height };
  };
  const pick = (clientX: number, el: Element) => nearestBar(bars, tAt(point(clientX, 0, el).x));

  // the price axis: the column right of the price, beside it
  const onAxis = (x: number, y: number) => x > right && y >= padT && y <= baseY;

  // Keep latest inputs in a ref so pointer handlers never go stale mid-drag.
  const panRef = useRef({ tool, slots, plotW, width, height, plotH, onPan, onZoom, setSelection, yView, setYView, scaled, onAxis });
  panRef.current = { tool, slots, plotW, width, height, plotH, onPan, onZoom, setSelection, yView, setYView, scaled, onAxis };
  // a drag's moves, gathered and applied once a frame
  const panAcc = useRef({ bars: 0, frame: 0 });
  useEffect(() => () => cancelAnimationFrame(panAcc.current.frame), []);

  const endDrag = () => { drag.current = null; setPanning(false); setScaling(false); };

  const onPointerDown = (e: React.PointerEvent<SVGSVGElement>) => {
    if (e.button !== 0) return;
    const at = point(e.clientX, e.clientY, e.currentTarget);
    e.currentTarget.setPointerCapture(e.pointerId);
    if (onAxis(at.x, at.y)) {     // the price axis: up stretches the price, down squeezes it
      drag.current = { mode: "scale", pointerId: e.pointerId, startY: e.clientY, start: yView ?? scaled(null, 1) };
      setScaling(true);
      setHover(null);
      return;
    }
    const bar = pick(e.clientX, e.currentTarget);
    setHoverBar(bar);
    if (panRef.current.tool === "measure") {
      drag.current = { mode: "sel", pointerId: e.pointerId, startT: bar.t };
      setSelection({ a: bar.t, b: bar.t });
      return;
    }
    drag.current = { mode: "pan", pointerId: e.pointerId, lastX: e.clientX, moved: false, startY: e.clientY, startMid: yView?.mid ?? null };
    setPanning(true);
    setSelection(null);     // the zoom stays: only zooming out takes it away
  };
  const onPointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    const d = drag.current;
    if (d?.mode === "scale" && d.pointerId === e.pointerId) {
      const { height: h, setYView: setY, scaled: scale } = panRef.current;
      const dy = ((e.clientY - d.startY) / e.currentTarget.getBoundingClientRect().height) * h;
      setY(scale(d.start, Math.exp(dy * 0.006)));
      return;
    }
    if (d?.mode === "pan" && d.pointerId === e.pointerId) {
      const { slots: s, plotW: pw, width: w, height: h, plotH: ph, yView: yv, setYView: setY } = panRef.current;
      const rect = e.currentTarget.getBoundingClientRect();
      // a price scale set by hand moves up and down with the drag too
      if (d.startMid != null && yv) setY({ mid: d.startMid + (((e.clientY - d.startY) / rect.height) * h / ph) * 2 * yv.half, half: yv.half });
      const dxPx = e.clientX - d.lastX;
      if (Math.abs(dxPx) < 1) return;
      d.moved = true;
      d.lastX = e.clientX;
      const dxView = (dxPx / rect.width) * w;
      // drag right → earlier bars, the bars under the pointer staying under it
      const acc = panAcc.current;
      acc.bars -= (dxView / pw) * s;
      acc.frame ||= requestAnimationFrame(() => {
        const by = acc.bars; acc.bars = 0; acc.frame = 0;
        panRef.current.onPan(by);
      });
      setHover(null);
      return;
    }
    const at = point(e.clientX, e.clientY, e.currentTarget);
    if (!d && onAxis(at.x, at.y)) { setHover(null); return; }     // on the price axis: only its own drag
    const bar = nearestBar(bars, tAt(at.x));
    setHoverBar(bar);
    const found = hits.find((h) => at.x >= h.x0 && at.x <= h.x1 && at.y >= h.y0 && at.y <= h.y1)?.hit ?? null;
    setHover((cur) => (cur?.e === found?.e ? cur : found));
    if (d?.mode === "sel" && d.pointerId === e.pointerId) {
      setSelection({ a: d.startT, b: bar.t });
    }
  };
  const onPointerUp = (e: React.PointerEvent<SVGSVGElement>) => {
    const d = drag.current;
    if (!d || d.pointerId !== e.pointerId) return;
    endDrag();
    if (d.mode === "sel") {
      const bar = pick(e.clientX, e.currentTarget);
      if (Math.abs(d.startT - bar.t) < (t1 - t0) * 0.002) setSelection(null);
      else setSelection({ a: d.startT, b: bar.t });
    }
  };

  // Native wheel listener (React's is passive — can't preventDefault). Scroll down = zoom in, up = out; over the price
  // axis, the price's scale (down stretches it)
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    let acc = 1, anchorX = 0, frame = 0, yAcc = 1, yFrame = 0;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      const { width: w, height: h } = panRef.current;
      if (panRef.current.onAxis(((e.clientX - rect.left) / rect.width) * w, ((e.clientY - rect.top) / rect.height) * h)) {
        yAcc *= Math.exp(-e.deltaY * 0.003);
        yFrame ||= requestAnimationFrame(() => {
          const { yView: yv, setYView: setY, scaled: scale } = panRef.current;
          const f = yAcc; yAcc = 1; yFrame = 0;
          setY(scale(yv, f));
        });
        return;
      }
      acc *= Math.exp(e.deltaY * (e.ctrlKey ? 0.012 : 0.003));
      anchorX = e.clientX;
      frame ||= requestAnimationFrame(() => {
        const { width: w, plotW: pw, onZoom: zoom, setSelection: setSel } = panRef.current;
        const scale = acc; acc = 1; frame = 0;
        if (!(scale > 1.0001 || scale < 0.9999)) return;
        const x = ((anchorX - el.getBoundingClientRect().left) / el.getBoundingClientRect().width) * w;
        zoom(scale, pw > 0 ? Math.max(0, Math.min(1, (x - PAD.l) / pw)) : 0.5);
        setSel(null);
      });
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => { el.removeEventListener("wheel", wheel); cancelAnimationFrame(frame); cancelAnimationFrame(yFrame); };
  }, []);

  const sel = selection && (() => {
    const lft = Math.min(selection.a, selection.b), rgt = Math.max(selection.a, selection.b);
    const from = nearestBar(bars, lft), to = nearestBar(bars, rgt);
    const pct = from.c ? ((to.c - from.c) / from.c) * 100 : 0;
    const slice = bars.filter((b) => b.t >= from.t && b.t <= to.t);
    if (slice.length < 2) return null;
    const path = slice.map((b, i) => `${i ? "L" : "M"}${xAt(b.t).toFixed(1)},${yAt(b.c).toFixed(1)}`).join("");
    const under = `${path} L${xAt(slice[slice.length - 1].t).toFixed(1)},${baseY.toFixed(1)} L${xAt(slice[0].t).toFixed(1)},${baseY.toFixed(1)} Z`;
    return { x1: xAt(from.t), x2: xAt(to.t), from, to, pct, under, midX: (xAt(from.t) + xAt(to.t)) / 2 };
  })();

  const hot = hover?.e;
  const hotColor = hot ? (ON_CANDLES.has(hot.kind) ? "var(--ink)" : isPeriod(hot) ? bandColor(hot) : eventColor(hot, grahas)) : "";
  const said = hot && describe(hot, zone);
  // the hovered event's stretch, washed over the price with the price's change across it
  const stretch = hot && !ON_CANDLES.has(hot.kind) ? stretchOf(hot, events) : null;
  const wash = stretch && (() => {
    const x0 = Math.max(left, xAt(stretch.from)), x1 = Math.min(right, xAt(Math.min(stretch.to, t1 + (t1 - t0))));
    if (x1 <= x0) return null;
    const change = changeOver(fullBars, stretch.from, stretch.to);
    return { x0, x1, pct: change?.pct ?? null, change };
  })();
  // the two bars the change is taken on, each candle boxed in purple and a dot on the price used (the start's open or
  // close, the end's close), drawn while in view
  const washEnds = !wash?.change ? [] : [
    { key: "a", bar: wash.change.from, price: wash.change.fromOpen ? wash.change.from.o! : wash.change.from.c,
      label: `From the ${wash.change.fromOpen ? "open" : "close"}, ${fmtPrice(wash.change.fromOpen ? wash.change.from.o : wash.change.from.c)}` },
    { key: "b", bar: wash.change.to, price: wash.change.to.c, label: `To the close, ${fmtPrice(wash.change.to.c)}` },
  ].filter((m) => bars.length && m.bar.t >= bars[0].t && m.bar.t <= bars[bars.length - 1].t);

  const text = (parts: Part[], x: number, yMid: number) => (
    <text x={x + FLAG_PAD} y={yMid} dy=".35em">
      {parts.map((p, k) => (
        <tspan key={k} className={p.color ? "abbr" : p.muted ? "when" : undefined}
          style={p.color ? { fill: `color-mix(in srgb, ${p.color} 80%, var(--ink))` } : undefined}>{p.text}</tspan>
      ))}
    </text>
  );

  // each mark, aspect and lane item drawn plain, and again over itself while hovered (the hover only thickens its strokes)
  const drawMark = ({ m, x, y: my }: (typeof placed.markAt)[number], on: boolean) => {
    if (m.e.kind === "eclipse") return (
      <g key={`${m.e.t}-e${on ? "-hot" : ""}`} className={`finance-moon eclipse ${m.above ? "above" : "below"}${on ? " hot" : ""}`}>
        <circle cx={x} cy={my} r={markR + 2} />
        {m.above && <circle className="core" cx={x} cy={my} r={(markR + 2) * 0.4} />}
      </g>
    );
    const n = m.e.tithi ?? 15, share = litShare(n);
    return (
      <g key={`${m.e.t}-${m.above}${on ? "-hot" : ""}`} className={`finance-moon phase${on ? " hot" : ""}`}>
        <circle className="dark" cx={x} cy={my} r={markR} />
        {share >= 1 ? <circle className="lit" cx={x} cy={my} r={markR} />
          : share > 0 && <path className="lit" d={litPath(x, my, markR, share, n < 15)} />}
        <circle className="rim" cx={x} cy={my} r={markR} />
      </g>
    );
  };
  const drawAspect = ({ e, x: cx, y: cy }: (typeof placed.aspects)[number], on: boolean) => {
    const [a, b] = e.bodies.map(grahaStyle), key = `a${e.t}-${e.bodies.join()}${on ? "-hot" : ""}`;
    const names = (
      <>
        <text x={cx - ASPECT_W / 2 - ASPECT_GAP} y={cy} dy=".35em" textAnchor="end" style={{ fill: a.color }}>{a.abbr}</text>
        <text x={cx + ASPECT_W / 2 + ASPECT_GAP} y={cy} dy=".35em" style={{ fill: b.color }}>{b.abbr}</text>
      </>
    );
    return e.kind === "conjunction" ? (
      <g key={key} className={`finance-aspect${on ? " hot" : ""}`}>
        <circle cx={cx - 3.5} cy={cy} r={5} style={{ fill: a.color }} />
        <circle cx={cx + 3.5} cy={cy} r={5} style={{ fill: b.color }} />
        {names}
      </g>
    ) : (
      <g key={key} className={`finance-aspect opposition${on ? " hot" : ""}`}>
        <line x1={cx - 6} x2={cx + 6} y1={cy} y2={cy} />
        <circle cx={cx - 6} cy={cy} r={3.75} style={{ fill: a.color }} />
        <circle cx={cx + 6} cy={cy} r={3.75} style={{ fill: b.color }} />
        {names}
      </g>
    );
  };
  const drawLaneItem = (i: number, p: (typeof lanes.packed)[number][number], k: number, on: boolean) => {
    const e = p.item.e, c = isPeriod(e) ? bandColor(e) : eventColor(e, grahas), hot = on ? " hot" : "", tail = on ? "-hot" : "";
    const vars = { "--ev": c } as React.CSSProperties;
    if (p.fit < 0) {
      const cy = dotsY(i);
      return isPeriod(e)
        ? <line key={`d${i}-${k}${tail}`} className={`finance-dot-span${hot}`} style={vars} x1={p.item.x0} x2={p.item.x1} y1={cy} y2={cy} />
        : <circle key={`d${i}-${k}${tail}`} className={`finance-dot${hot}`} style={vars} cx={p.item.at} cy={cy} r={2.5} />;
    }
    const ry = rowTop(i, p.row);
    if (isPeriod(e)) {
      const bx0 = p.item.x0, bx1 = p.item.x1;
      const abbr = eventAbbr(e, grahas), lw = textW(abbr, true);
      const lx = p.side === "in" ? bx0 + 4 : p.side === "right" ? bx1 + 3 : bx0 - 3 - lw - 4;
      const openL = e.open_start || xAt(e.t) < left, openR = e.open_end || xAt(e.t_end!) > right;
      return (
        <g key={`b${i}-${k}${tail}`} className={`finance-span${hot}`} style={vars}>
          <rect x={bx0} y={ry + 3} width={bx1 - bx0} height={ROW - 6} rx={2} />
          {openL && <polygon className="open" points={`${bx0 + 1},${ry + ROW / 2} ${bx0 + 5},${ry + 5} ${bx0 + 5},${ry + ROW - 5}`} />}
          {openR && <polygon className="open" points={`${bx1 - 1},${ry + ROW / 2} ${bx1 - 5},${ry + 5} ${bx1 - 5},${ry + ROW - 5}`} />}
          {p.fit === 0 && <text className={p.side === "in" ? "inside" : undefined} x={lx + (openL && p.side === "in" ? 5 : 0)} y={ry + ROW / 2} dy=".35em">{abbr}</text>}
        </g>
      );
    }
    return (
      <g key={`f${i}-${k}${tail}`} className={`finance-flag${hot}`} style={vars}>
        <rect x={p.from} y={ry + 2} width={p.to - p.from} height={ROW - 4} rx={3} />
        {text(flagParts(e, p.fit === 0, zone), p.from, ry + ROW / 2)}
      </g>
    );
  };
  const priceDrawn = useMemo(() => {
    if (style === "line") {
      const line = bars.map((b, i) => `${i ? "L" : "M"}${xAt(b.t).toFixed(1)},${yAt(b.c).toFixed(1)}`).join("");
      const area = `${line} L${xAt(t1).toFixed(1)},${baseY.toFixed(1)} L${xAt(t0).toFixed(1)},${baseY.toFixed(1)} Z`;
      return <><path className="finance-area" d={area} /><path className="finance-line" d={line} /></>;
    }
    return (
      <g className="finance-candles">
        {bars.map((b) => {
          const o = b.o ?? b.c, h = b.h ?? b.c, l = b.l ?? b.c, up = b.c >= o;
          const x = xAt(b.t);
          return (
            <g key={b.t} className={up ? "up" : "down"}>
              <line x1={x} x2={x} y1={yAt(h)} y2={yAt(l)} />
              <rect x={x - candleW / 2} y={yAt(Math.max(o, b.c))} width={candleW} height={Math.max(1, Math.abs(yAt(o) - yAt(b.c)))} />
            </g>
          );
        })}
      </g>
    );
  }, view);
  const marksDrawn = useMemo(() => placed.markAt.map((m) => drawMark(m, false)), [placed, markR]);
  const aspectsDrawn = useMemo(() => placed.aspects.map((a) => drawAspect(a, false)), [placed]);
  const lanesDrawn = useMemo(() => lanes.packed.map((laid, i) => laid.map((p, k) => drawLaneItem(i, p, k, false))),
    [lanes, grahas, zone, ...view]);
  const hotMark = hot ? placed.markAt.find((m) => m.m.e === hot) : undefined;
  const hotAspect = hot ? placed.aspects.find((a) => a.e === hot) : undefined;
  const hotLane = hot ? (() => {
    for (let i = 0; i < lanes.packed.length; i++) {
      const k = lanes.packed[i].findIndex((p) => p.item.e === hot);
      if (k >= 0) return drawLaneItem(i, lanes.packed[i][k], k, true);
    }
    return null;
  })() : null;

  return (
    <>
      <svg ref={svg} className={`finance-svg tool-${tool}${panning ? " panning" : ""}${scaling ? " scaling" : ""}`} width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label="Price chart"
        onPointerDown={onPointerDown} onPointerMove={onPointerMove} onPointerUp={onPointerUp}
        onPointerCancel={endDrag} onLostPointerCapture={endDrag}
        onDoubleClick={(e) => { const at = point(e.clientX, e.clientY, e.currentTarget); if (onAxis(at.x, at.y)) setYView(null); }}
        onPointerLeave={() => { if (!drag.current) { setHoverBar(null); setHover(null); } }}>
        <defs>
          <clipPath id="finance-plot-clip">
            <rect x={PAD.l} y={0} width={plotW} height={height} />
          </clipPath>
          <clipPath id="finance-price-clip">
            <rect x={PAD.l} y={padT} width={plotW} height={plotH} />
          </clipPath>
        </defs>
        <rect className="finance-yaxis" x={right} y={padT} width={Math.max(0, width - right)} height={plotH} />

        {yTicks.map((v) => (
          <g key={v}>
            <line className="finance-grid" x1={PAD.l} x2={right} y1={yAt(v)} y2={yAt(v)} />
            <text className="finance-axis" x={width - 6} y={yAt(v)} dy=".35em" textAnchor="end">{fmtPrice(v)}</text>
          </g>
        ))}
        {LANES.map((l, i) => lanes.heights[i] > 0 && (
          <text key={l.name} className="finance-lane-name" style={l.name === "Retro" ? { fill: "var(--weak)" } : undefined} x={width - 6} y={l.top ? geo[i].y + geo[i].rows * ROW + (geo[i].dots ? DOTS : 0) - ROW / 2 : geo[i].y + (geo[i].dots ? DOTS : 0) + ROW / 2} dy=".35em" textAnchor="end">{l.name}</text>
        ))}

        <g clipPath="url(#finance-plot-clip)">
          {LANES.map((l, i) => lanes.heights[i] > 0 && (
            <rect key={l.name} className="finance-lane" x={left} y={geo[i].y} width={plotW} height={lanes.heights[i] - GAP} />
          ))}
          {tTicks.map((k) => (
            <g key={k.t}>
              <line className="finance-tick" x1={k.x} x2={k.x} y1={padT} y2={baseY} />
              <text className="finance-axis" x={k.x} y={height - 8} textAnchor="middle">{k.label}</text>
            </g>
          ))}

          {wash && (
            <rect className="finance-wash" style={{ "--ev": hotColor } as React.CSSProperties}
              x={wash.x0} width={Math.max(2, wash.x1 - wash.x0)} y={padT} height={plotH} />
          )}

          <g clipPath="url(#finance-price-clip)">
          {priceDrawn}

          {sel && (
            <g className={`finance-sel ${sel.pct >= 0 ? "up" : "down"}`}>
              <path className="finance-sel-area" d={sel.under} />
              <text x={sel.midX} y={padT + 16} textAnchor="middle">
                {sel.pct >= 0 ? "+" : ""}{sel.pct.toFixed(2)}%
              </text>
            </g>
          )}

          {washEnds.map((m) => {
            const h = m.bar.h ?? m.bar.c, l = m.bar.l ?? m.bar.c, w = candleW + 6;
            return (
              <rect key={`box${m.key}`} className="finance-end-bar" x={xAt(m.bar.t) - w / 2} width={w}
                y={yAt(h) - 3} height={Math.max(6, yAt(l) - yAt(h) + 6)} rx={2} />
            );
          })}
          {washEnds.map((m) => (
            <circle key={`dot${m.key}`} className="finance-end-dot" style={{ "--ev": hotColor } as React.CSSProperties}
              cx={xAt(m.bar.t)} cy={yAt(m.price)} r={4}><title>{m.label}</title></circle>
          ))}

          {marksDrawn}
          {hotMark && drawMark(hotMark, true)}
          {aspectsDrawn}
          {hotAspect && drawAspect(hotAspect, true)}

          </g>

          {/* the lanes: sign flags, retrogression and combustion bands */}
          {lanesDrawn}
          {hotLane}

          {wash && wash.pct != null && (
            <g className={`finance-sel ${wash.pct >= 0 ? "up" : "down"}`}>
              <text x={Math.min(Math.max((wash.x0 + wash.x1) / 2, left + 30), right - 30)} y={padT + 16} textAnchor="middle">
                {wash.pct >= 0 ? "+" : ""}{wash.pct.toFixed(2)}%
              </text>
            </g>
          )}
          {hot && !isPeriod(hot) && (
            <line className="finance-guide" style={{ "--ev": hotColor } as React.CSSProperties} x1={hover!.x} x2={hover!.x} y1={padT} y2={baseY} />
          )}

          {hoverBar && (
            <g className="finance-cross">
              <line x1={xAt(hoverBar.t)} x2={xAt(hoverBar.t)} y1={padT} y2={baseY} />
              <circle cx={xAt(hoverBar.t)} cy={yAt(hoverBar.c)} r={3.5} />
            </g>
          )}
        </g>
      </svg>
      {yView && (
        <button type="button" className="finance-auto" style={{ top: baseY - 28 }} data-tip="Fit the price again (or double-click the price axis)"
          onClick={() => setYView(null)}>Auto</button>
      )}
      {onLatest && (
        <button type="button" className="finance-latest" style={{ top: baseY - 46, right: PAD.r + 10 }}
          aria-label="To the latest bar" data-tip="To the latest bar" onClick={onLatest}><Icon name="latest" /></button>
      )}
      {hover && said && (
        <div className="finance-callout" style={{
          left: Math.min(Math.max(hover.x, 165), width - 165),     // half the callout's widest, either side
          ...(hover.above ? { bottom: height - hover.y + 8 } : { top: hover.y + 8 }),
          ...{ "--ev": hotColor },
        } as React.CSSProperties}>
          <strong>{said.title}</strong>
          {said.lines.map((l, i) => <span key={i}>{l}</span>)}
        </div>
      )}
    </>
  );
}

/** A tithi picker: the 15 of the bright half, then the 15 of the dark */
function TithiSelect({ value, set }: { value: string; set: (v: string) => void }) {
  return (
    <select value={value} onChange={(e) => set(e.target.value)}>
      {(["Shukla", "Krishna"] as const).map((paksha, half) => (
        <optgroup key={paksha} label={paksha}>
          {Array.from({ length: 15 }, (_, i) => half * 15 + i + 1).map((n) => <option key={n} value={String(n)}>{tithiName(n)}</option>)}
        </optgroup>
      ))}
    </select>
  );
}

/** The chart's settings behind the gear beside the % tool: which tithis are marked, the marks' size and distance from
 *  the candles, and whether the Moon's conjunctions and its oppositions are drawn, each kept with useSaved or useKept so
 *  the chart follows at once. ``down``: the panel opens below the gear; ``openKey``: the open panel, kept over a refresh. */
function ChartSettings({ openKey, down, className }: { openKey: string; down?: boolean; className?: string }) {
  const [open, setOpen] = useKept<boolean>(openKey, false);
  const [above, setAbove] = useSaved<string>("financeTithiAbove", "15");
  const [below, setBelow] = useSaved<string>("financeTithiBelow", "30");
  const [size, setSize] = useSaved<string>("financeMoonSize", "9");
  const [gap, setGap] = useSaved<string>("financeMarkGap", "16");
  const [moonConj, setMoonConj] = useKept<boolean>("financeMoonConjunctions", true);
  const [moonOpp, setMoonOpp] = useKept<boolean>("financeMoonOppositions", true);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const out = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", out);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", out); document.removeEventListener("keydown", esc); };
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <span className="finance-settings" ref={box}>
      <button type="button" className={className} aria-label="Chart settings" data-tip="Chart settings"
        aria-expanded={open} onClick={() => setOpen(!open)}><Icon name="settings" /></button>
      {open && (
        <div className={`finance-settings-panel${down ? " opens-down" : ""}`} role="dialog" aria-label="Chart settings">
          <h4>Moon phases</h4>
          <label><span>Above the candle</span><TithiSelect value={above} set={setAbove} /></label>
          <label><span>Below the candle</span><TithiSelect value={below} set={setBelow} /></label>
          <label>
            <span>Mark size</span>
            <select value={size} onChange={(e) => setSize(e.target.value)}>
              {MARK_SIZES.map(([v, name]) => <option key={v} value={v}>{name}</option>)}
            </select>
          </label>
          <label>
            <span>Distance from the candles</span>
            <select value={gap} onChange={(e) => setGap(e.target.value)}>
              {MARK_GAPS.map((v) => <option key={v} value={v}>{v} px</option>)}
            </select>
          </label>
          <h4>Conjunctions and oppositions</h4>
          <label className="finance-check">
            <input type="checkbox" checked={moonConj} onChange={(e) => setMoonConj(e.target.checked)} />
            <span>The Moon's conjunctions</span>
          </label>
          <label className="finance-check">
            <input type="checkbox" checked={moonOpp} onChange={(e) => setMoonOpp(e.target.checked)} />
            <span>The Moon's oppositions</span>
          </label>
        </div>
      )}
    </span>
  );
}

/** The events drawn, chosen in one drop-down: a check for each kind, in the order they are drawn. It opens while the
 *  pointer is over it (a moment's grace to reach the list), and a click keeps it open, over a refresh too. */
function EventsMenu({ kinds, toggle }: { kinds: Set<string>; toggle: (id: string) => void }) {
  const [pinned, setPinned] = useKept<boolean>("financeEventsOpen", false);
  const [hovered, setHovered] = useState(false);
  const leave = useRef(0);
  const open = pinned || hovered;
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = () => { setPinned(false); setHovered(false); };
    const out = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) close(); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") close(); };
    document.addEventListener("mousedown", out);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", out); document.removeEventListener("keydown", esc); };
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => window.clearTimeout(leave.current), []);
  const on = EVENT_KINDS.filter((k) => kinds.has(k.id)).length;
  return (
    <span className="finance-settings finance-events" ref={box}
      onMouseEnter={() => { window.clearTimeout(leave.current); setHovered(true); }}
      onMouseLeave={() => { leave.current = window.setTimeout(() => setHovered(false), 250); }}>
      <button type="button" className="finance-gear finance-events-button" aria-expanded={open} aria-haspopup="dialog"
        onClick={() => setPinned(!pinned)}>Events <span className="muted">{on}</span><span aria-hidden="true">▾</span></button>
      {open && (
        <div className="finance-settings-panel finance-checks" role="dialog" aria-label="Events">
          {EVENT_KINDS.map((k) => (
            <label key={k.id}>
              <input type="checkbox" checked={kinds.has(k.id)} onChange={() => toggle(k.id)} />
              <span>{k.label}</span>
            </label>
          ))}
        </div>
      )}
    </span>
  );
}

function SymbolField({ value, onChange, onPick }: { value: string; onChange: (v: string) => void; onPick: (s: string) => void }) {
  const [open, setOpen] = useState(false);
  const [hi, setHi] = useState(0);
  const [q, setQ] = useState(value.trim());
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const t = setTimeout(() => setQ(value.trim()), 180);
    return () => clearTimeout(t);
  }, [value]);
  const search = useQuery({
    queryKey: ["finance-search", q],
    queryFn: () => api.financeSearch(q),
    enabled: open && q.length >= 1,
    staleTime: 60_000,
  });
  const hits = search.data ?? [];
  useEffect(() => { setHi(0); }, [hits]);
  useEffect(() => {
    const hide = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", hide);
    return () => document.removeEventListener("mousedown", hide);
  }, []);
  const pick = (s: FinanceSuggest | string) => {
    const sym = typeof s === "string" ? s : s.symbol;
    onChange(sym);
    onPick(sym);
    setOpen(false);
  };
  return (
    <div className="finance-symbol" ref={box}>
      <input value={value} aria-label="Symbol" placeholder="AAPL or BTC/USDT" spellCheck={false} autoComplete="off"
        aria-autocomplete="list" aria-expanded={open && hits.length > 0}
        onChange={(e) => { onChange(e.target.value); setOpen(true); }}
        onFocus={() => setOpen(true)}
        onKeyDown={(e) => {
          if (!open || !hits.length) return;
          if (e.key === "ArrowDown") { e.preventDefault(); setHi((i) => Math.min(i + 1, hits.length - 1)); }
          else if (e.key === "ArrowUp") { e.preventDefault(); setHi((i) => Math.max(i - 1, 0)); }
          else if (e.key === "Enter" && hits[hi]) { e.preventDefault(); pick(hits[hi]); }
          else if (e.key === "Escape") setOpen(false);
        }} />
      {open && q.length >= 1 && (hits.length > 0 || search.isFetching) && (
        <ul className="finance-suggest" role="listbox">
          {search.isFetching && !hits.length && <li className="muted">Searching…</li>}
          {hits.map((h, i) => (
            <li key={h.symbol} role="option" aria-selected={i === hi} className={i === hi ? "hi" : undefined}
              onMouseEnter={() => setHi(i)} onMouseDown={(e) => { e.preventDefault(); pick(h); }}>
              <strong>{h.symbol}</strong>
              <span>{h.name}</span>
              <em>{h.exchange || h.source}</em>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function Finance() {
  const { birth } = useChart();
  const [symbol, setSymbol] = useSaved<string>("financeSymbol", "AAPL");
  const [draft, setDraft] = useState(symbol);
  const [rangeId, setRangeId] = useSaved<string>("financeRangeId", "Y");
  const [style, setStyle] = useSaved<string>("financeStyle", "line");
  const [tool, setTool] = useSaved<string>("financeTool", "pan");
  // empty grahas by default — chart stays readable until the user picks some
  // nothing chosen at first: the tab opens on the price alone and asks for no events until some are picked (new keys,
  // so a selection kept from before starts empty too)
  const [shownGrahas, setShownGrahas] = useSaved<string>("financeGrahasPicked", "");
  const [shownKinds, setShownKinds] = useSaved<string>("financeEventKindsPicked", "");
  const grahas = useMemo(() => new Set(shownGrahas.split(",").filter(Boolean)), [shownGrahas]);
  const kinds = useMemo(() => new Set(shownKinds.split(",").filter(Boolean)), [shownKinds]);
  // the tithis marked on the candles: Purnima (the Full Moon) above and Amavasya (the New Moon) below, unless chosen otherwise
  const [tithiAbove] = useSaved<string>("financeTithiAbove", "15");
  const [tithiBelow] = useSaved<string>("financeTithiBelow", "30");
  const tithis: [number, number] = [Number(tithiAbove) || 15, Number(tithiBelow) || 30];
  const [markSize] = useSaved<string>("financeMoonSize", "9");
  const [markGap] = useSaved<string>("financeMarkGap", "16");
  // the Moon's conjunctions and its oppositions, each left out when unchecked in the chart's settings
  const [moonConj] = useKept<boolean>("financeMoonConjunctions", true);
  const [moonOpp] = useKept<boolean>("financeMoonOppositions", true);
  // the times told where it is listed (the default) or in this browser's zone
  const [zonePick, setZonePick] = useSaved<string>("financeZone", "listed");
  const preset = RANGES.find((r) => r.id === (rangeId === "M" ? "W" : rangeId)) ?? RANGES[RANGES.length - 1];     // M, kept from before, is W
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [hoverBar, setHoverBar] = useState<FinanceBar | null>(null);
  const [selection, setSelection] = useState<{ a: number; b: number } | null>(null);
  /** How many bars wide the view is, zoomed; null: the timeframe's width */
  const [zoomBars, setZoomBars] = useState<number | null>(null);
  /** End of the prefetch buffer (ms); null = live. Refetch only when pan nears a buffer edge. */
  const [bufferEndMs, setBufferEndMs] = useState<number | null>(null);
  /** The moment at the view's right edge (kept as a time, so a new buffer finds it again); null: the latest bar */
  const [windowEnd, setWindowEnd] = useState<number | null>(null);
  const prefetchTimer = useRef(0);
  /** The price scale set on its axis, kept over a refresh for this symbol and range; another symbol or range fits again */
  const yKey = `${symbol}|${rangeId}`;
  const [yKept, setYKept] = useKept<(YView & { key: string }) | null>("financeYScale", null);
  const yView = yKept?.key === yKey ? { mid: yKept.mid, half: yKept.half } : null;
  const setYView = (v: YView | null) => setYKept(v && { key: yKey, ...v });

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => {
      const { width, height } = e.contentRect;
      if (width && height) setSize({ width: Math.round(width), height: Math.round(height) });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const { width, height } = size;

  useEffect(() => { setDraft(symbol); }, [symbol]);
  /** Where the view goes once the next timeframe's bars come: centred on ``center`` (null: ending at the latest bar),
   *  ``spanMs`` wide (null: the timeframe's width). Null: a fresh view at the latest bars. */
  const pending = useRef<{ center: number | null; spanMs: number | null } | null>(null);
  /** bumped by a date picked, so the view centres on it even when no new bars are needed */
  const [goSeq, setGoSeq] = useState(0);
  /** Opens the view on ``pending``, fetching the bars around it (``ms``: the timeframe's span); a zoom handing over to
   *  another timeframe keeps the view as it was until the new bars come */
  const openOn = (ms: number) => {
    setSelection(null); setHoverBar(null);
    const p = pending.current;
    if (!p?.spanMs) setZoomBars(null);
    if (p?.center == null) { setBufferEndMs(null); setWindowEnd(null); return; }
    const live = Date.now(), bufEnd = Math.min(live, Math.round(p.center + ms));
    setBufferEndMs(live - bufEnd < 60_000 ? null : bufEnd);
    setWindowEnd(Math.min(live, p.center + (p.spanMs ?? ms) / 2));     // near enough until its bars come, then exact
  };
  useEffect(() => openOn(preset.ms), [symbol, rangeId]);     // a new symbol starts afresh at the latest bars, a timeframe where the view was; Line or Candles keeps the zoom

  const ohlc = useQuery({
    queryKey: ["finance-ohlc", symbol, preset.range, preset.interval, bufferEndMs, PAN_BUFFER],
    queryFn: () => api.financeOhlc(symbol, preset.range, preset.interval, undefined, bufferEndMs, PAN_BUFFER),
    enabled: !!symbol.trim(),
    staleTime: 120_000,
    placeholderData: (prev) => prev,
  });

  const bars = ohlc.data?.bars ?? [];
  const intraday = ["5m", "15m", "60m", "1m", "1h"].includes(preset.interval);
  const listedZone = safeZone(ohlc.data?.timezone) ?? "UTC";
  const myZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const zone = zonePick === "mine" ? undefined : listedZone;

  // The view in bars of the buffer: the timeframe's width in bars (counted once, on the latest bars, so it stays the same
  // as the view moves), how wide the view is (zoomed or not), and where it ends. Kept as a time and a width, so a drag
  // moves it a part of a bar at a time and a new buffer arriving mid-drag doesn't move it.
  const bufAxis = useMemo(() => barAxis(bars.map((b) => b.t)), [bars]);
  const widthKept = useRef<{ key: string; n: number } | null>(null);
  const frameN = (() => {
    if (widthKept.current?.key === yKey) return widthKept.current.n;
    if (bars.length < 2) return 2;
    const last = bars[bars.length - 1].t;
    const n = Math.max(2, bars.filter((b) => b.t > last - preset.ms).length - 1);
    if (!ohlc.isPlaceholderData) widthKept.current = { key: yKey, n };
    return n;
  })();
  /** Whether a timeframe has bars at ``t`` (Yahoo keeps intraday bars only so far back; the latest bars always) */
  const keeps = (r: (typeof RANGES)[number], t: number | null) =>
    t == null || ohlc.data?.source !== "yahoo" || !YAHOO_KEEPS[r.interval] || t >= Date.now() - YAHOO_KEEPS[r.interval].ms;
  /** The fewest bars the view zooms in to at ``t``: where none of the finer timeframes has bars, the next one down's span
   *  in this one's bars (a week of W's hourly bars, a month of 3M's daily ones), where a zoom in would have gone on in
   *  it; else 4 (a finer one takes over before then, or this is the finest) */
  const leastBars = (t: number) => {
    const finer = RANGES.slice(0, RANGES.indexOf(preset));
    return finer.length && !finer.some((r) => keeps(r, t)) ? Math.max(4, (frameN * finer[finer.length - 1].ms) / preset.ms) : 4;
  };
  const span =Math.min(zoomBars ?? frameN, Math.max(bars.length - 1, 1));
  const endIdx = bars.length < 2 ? 0
    : windowEnd == null ? bars.length - 1 : Math.min(bars.length - 1, Math.max(span, bufAxis.at(windowEnd)));
  const loIdx = Math.max(0, endIdx - span);
  const first0 = Math.floor(loIdx), last0 = Math.min(bars.length - 1, Math.ceil(endIdx));
  const shownBars = useMemo(() => bars.slice(first0, last0 + 1), [bars, first0, last0]);
  /** the timeframe ending where the view ends, for the change shown at the top */
  const frameBars = useMemo(() => bars.slice(Math.max(0, Math.floor(endIdx - frameN)), last0 + 1), [bars, endIdx, frameN, last0]);

  /** Moves the view's end to ``end`` (bars of the buffer): at the latest bar it follows the live bars again. Near the
   *  buffer's edges a recentred buffer is fetched. */
  const endAt = (end: number, width: number) => {
    const n = bars.length;
    const next = Math.min(n - 1, Math.max(Math.min(width, n - 1), end));
    const nextT = bufAxis.time(next);
    setWindowEnd(next >= n - 1 - 1e-6 && bufferEndMs == null ? null : nextT);
    const nearLeft = next - width <= frameN * 0.35;
    const nearRight = bufferEndMs != null && next >= n - 1 - frameN * 0.1;
    if (!nearLeft && !nearRight) return;
    const live = Date.now();
    const bufEnd = Math.min(live, Math.round(nextT + preset.ms * 0.5));
    const keyed = live - bufEnd < 60_000 ? null : bufEnd;
    window.clearTimeout(prefetchTimer.current);
    prefetchTimer.current = window.setTimeout(() => {
      setBufferEndMs((prev) => (prev === keyed ? prev : keyed));
    }, 160);
  };
  // the new timeframe's bars come: the view centred where it was asked, as wide in time as asked (the timeframe's width
  // at the most, its fewest bars there at the least: a day's view dragged back past the 15-minute bars opens on a week
  // of hourly ones), or ending at the latest bar
  useEffect(() => {
    const p = pending.current;
    if (p == null || ohlc.isPlaceholderData || ohlc.data?.interval !== preset.interval || bars.length < 2) return;
    pending.current = null;
    const n = bars.length, full = Math.min(frameN, n - 1), last = bars[n - 1].t;
    const lo = p.spanMs == null ? null : bufAxis.at(p.center == null ? last - p.spanMs : p.center - p.spanMs / 2);
    const hi = p.spanMs == null ? null : p.center == null ? n - 1 : bufAxis.at(p.center + p.spanMs / 2);
    const width = lo == null || hi == null ? full : Math.min(full, Math.max(leastBars(p.center ?? last), hi - lo));
    setZoomBars(width >= frameN - 1e-6 ? null : width);
    if (p.center == null) { setWindowEnd(null); return; }
    const end = Math.min(n - 1, Math.max(width, bufAxis.at(p.center) + width / 2));
    setWindowEnd(end >= n - 1 - 1e-6 && bufferEndMs == null ? null : bufAxis.time(end));
  }, [bars, ohlc.isPlaceholderData, goSeq]);
  /** The moment in the middle of the view, away from the latest bars; null at them */
  const viewMid = (windowEnd != null || zoomBars != null) && bars.length >= 2 ? bufAxis.time((loIdx + endIdx) / 2) : null;
  /** Another timeframe: away from the latest bars, it opens on the middle of the view */
  const pickRange = (id: string) => {
    if (id === preset.id) return;
    pending.current = viewMid == null ? null : { center: viewMid, spanMs: null };
    setRangeId(id);
  };
  /** A date picked (yyyy-mm-dd): the view centred on its noon by the chart's clock, in this timeframe if it has bars
   *  then, else the finest that does */
  const goToDate = (value: string) => {
    const [y, m, d] = value.split("-").map(Number);
    if (!y || !m || !d) return;
    const t = Math.min(Date.now(), fromClock(Date.UTC(y, m - 1, d, 12), zone));
    pending.current = { center: t, spanMs: null };
    const r = keeps(preset, t) ? preset : RANGES.find((x) => keeps(x, t)) ?? preset;
    if (r.id !== preset.id) { setRangeId(r.id); return; }
    openOn(preset.ms);
    setGoSeq((n) => n + 1);
  };
  /** the date in the middle of the view, for the date picker (today at the latest bars) */
  const midDate = (() => {
    const c = zoneClock(viewMid ?? Date.now(), zone);
    return `${c.getUTCFullYear()}-${pad2(c.getUTCMonth() + 1)}-${pad2(c.getUTCDate())}`;
  })();
  /** Back to the latest bars, live, at the timeframe's width */
  const toLatest = () => { setSelection(null); setZoomBars(null); setBufferEndMs(null); setWindowEnd(null); };
  const away = windowEnd != null || bufferEndMs != null;
  /** Hands the view over to timeframe ``r``, showing [t0, t1] (ending at the latest bar when ``live``), the view kept as
   *  it is until its bars come */
  const handOver = (r: (typeof RANGES)[number], t0: number, t1: number, live: boolean) => {
    pending.current = { center: live ? null : (t0 + t1) / 2, spanMs: t1 - t0 };
    setZoomBars(span);
    setRangeId(r.id);
  };
  const above = (t: number) => RANGES.slice(RANGES.indexOf(preset) + 1).find((r) => keeps(r, t));
  /** A drag: the view ``by`` bars later; dragged back past the earliest bars Yahoo keeps for this timeframe, it goes on
   *  in the next timeframe up that has bars there */
  const panBy = (by: number) => {
    if (bars.length < 2 || pending.current) return;
    const kept = YAHOO_KEEPS[preset.interval];
    if (by < 0 && kept && ohlc.data?.source === "yahoo" && loIdx <= 0.01 && bars[0].t <= Date.now() - kept.ms + 5 * DAY) {
      const t0 = bufAxis.time(loIdx), t1 = bufAxis.time(endIdx), up = above(t0 - DAY);
      if (up) { handOver(up, t0, t1, false); return; }
    }
    endAt(endIdx + by, span);
  };
  /** A scroll: the view ``scale`` times narrower, the bar ``frac`` of the way across staying where it is. Past the
   *  timeframe's width it goes on in the next timeframe up; narrower than the next one down's span, in that one when
   *  Yahoo has its bars there, else it stops at that span (W far back at a week, 3M at a month); 4 bars at the least
   *  on the finest */
  const zoomBy = (scale: number, frac: number) => {
    if (bars.length < 2 || pending.current) return;     // a timeframe on its way: the scroll waits for its bars
    const t0 = bufAxis.time(loIdx), t1 = bufAxis.time(endIdx), spanMs = (t1 - t0) / scale;
    const at = t0 + frac * (t1 - t0), from = at - frac * spanMs, mid = from + spanMs / 2;
    if (scale < 1 && span / scale > Math.min(frameN, bars.length - 1) + 1e-6) {
      const up = above(mid);
      if (up) { handOver(up, from, from + spanMs, windowEnd == null); return; }
    }
    if (scale > 1) {
      const down = RANGES.slice(0, RANGES.indexOf(preset)).reverse().find((r) => keeps(r, mid));
      if (down && spanMs <= down.ms) { handOver(down, from, from + spanMs, false); return; }
    }
    // no narrower than the fewest bars there (a zoom in never widens a view already narrower)
    const width = Math.min(frameN, Math.max(Math.min(span, leastBars(mid)), span / scale), bars.length - 1);
    const pivot = loIdx + frac * span;
    setZoomBars(width >= frameN - 1e-6 ? null : width);
    endAt(pivot - frac * width + width, width);
  };

  // Events cover the whole prefetch buffer so pan doesn't refetch on every drag frame.
  const bufferSpan = bars.length >= 2 ? { start: bars[0].t, end: bars[bars.length - 1].t } : null;

  // with no graha chosen only the eclipses are drawn, so only they are asked for
  // and the Moon's phases while Mo is chosen
  const kindList = useMemo(() => [
    ...([...kinds] as FinanceEventKind[]).filter((k) => k !== "phase" && (grahas.size > 0 || k === "eclipse")),
    ...(grahas.has("Moon") ? ["phase" as const] : []),
  ], [kinds, grahas]);
  const eventsQ = useQuery({
    queryKey: ["finance-events", birth, bufferSpan?.start, bufferSpan?.end, kindList.join(","), tithis.join(",")],
    queryFn: () => api.financeEvents(birth!, bufferSpan!.start, bufferSpan!.end, kindList, tithis),
    enabled: !!birth && !!bufferSpan && kindList.length > 0,
    staleTime: 300_000,
    placeholderData: (prev) => prev,
  });

  const events = useMemo(
    () => (eventsQ.data ?? []).filter((e) => (e.kind === "phase" || kinds.has(e.kind)) && eventMatches(e, grahas)
      && !(e.bodies.includes("Moon") && (e.kind === "conjunction" ? !moonConj : e.kind === "opposition" && !moonOpp))),
    [eventsQ.data, kinds, grahas, moonConj, moonOpp],
  );
  const last = frameBars[frameBars.length - 1] ?? bars[bars.length - 1];
  const first = frameBars[0] ?? bars[0];
  const change = last && first ? last.c - first.c : 0;
  const pct = last && first && first.c ? (change / first.c) * 100 : 0;
  const active = hoverBar ?? shownBars[shownBars.length - 1] ?? last;

  const toggleCsv = (value: string, set: (v: string) => void, id: string) => {
    const next = new Set(value.split(",").filter(Boolean));
    if (next.has(id)) next.delete(id); else next.add(id);
    set([...next].join(","));
  };

  const selPct = selection && shownBars.length ? (() => {
    const from = nearestBar(shownBars, Math.min(selection.a, selection.b));
    const to = nearestBar(shownBars, Math.max(selection.a, selection.b));
    return from.c ? ((to.c - from.c) / from.c) * 100 : 0;
  })() : null;

  return (
    <section className="pane">
      <div className="finance">
        <div className="finance-head">
          <form className="finance-symbol-form" onSubmit={(e) => { e.preventDefault(); const s = draft.trim(); if (s) setSymbol(s); }}>
            <SymbolField value={draft} onChange={setDraft} onPick={(s) => setSymbol(s)} />
            <button type="submit" className="primary">Load</button>
          </form>
          <div role="group" aria-label="Range" className="finance-seg">
            {RANGES.map((r) => (
              <button key={r.id} type="button" aria-pressed={preset.id === r.id} onClick={() => { if (keeps(r, viewMid)) pickRange(r.id); }}
                aria-disabled={!keeps(r, viewMid)} data-tip={keeps(r, viewMid) ? undefined : YAHOO_KEEPS[r.interval].tip}>{r.label}</button>
            ))}
          </div>
          <label className="finance-date" data-tip="Go to a date">
            <Icon name="Timeline" />
            <input type="date" value={midDate} max={midDate > todayIso() ? midDate : todayIso()} aria-label="Go to a date"
              onClick={(e) => e.currentTarget.showPicker?.()} onChange={(e) => { if (e.target.value) goToDate(e.target.value); }} />
          </label>
          <div role="group" aria-label="Chart style" className="finance-seg">
            <button type="button" aria-pressed={style === "line"} onClick={() => setStyle("line")}>Line</button>
            <button type="button" aria-pressed={style === "candle"} onClick={() => setStyle("candle")}>Candles</button>
          </div>
          <div role="group" aria-label="Drag tool" className="finance-seg finance-tool">
            <button type="button" aria-pressed={tool === "pan"} aria-label="Pan" title="Pan"
              onClick={() => { setTool("pan"); setSelection(null); }}><Icon name="hand" /></button>
            <button type="button" aria-pressed={tool === "measure"} aria-label="Measure %" title="Measure %"
              onClick={() => setTool("measure")}><Icon name="percent" /></button>
          </div>
          <ChartSettings openKey="financeSettingsOpen" down className="finance-gear" />
          <div className="finance-meta">
            {ohlc.isPending ? <span className="muted">Loading…</span>
              : ohlc.isError ? <span role="alert" className="error">{ohlc.error.message}</span>
              : ohlc.data && last ? (
                <>
                  <strong>{ohlc.data.name || ohlc.data.symbol}</strong>
                  <span className="finance-price">{fmtPrice(last.c, ohlc.data.currency)}</span>
                  <span className={change >= 0 ? "up" : "down"}>{change >= 0 ? "+" : ""}{pct.toFixed(2)}%</span>
                  <span className="muted">{ohlc.data.source === "ccxt" ? `CCXT · ${ohlc.data.exchange}` : `Yahoo · ${ohlc.data.exchange || "equity"}`}</span>
                </>
              ) : null}
            {selPct != null && Math.abs(selection!.a - selection!.b) > 0 && (
              <span className={selPct >= 0 ? "up" : "down"}>Selection {selPct >= 0 ? "+" : ""}{selPct.toFixed(2)}%</span>
            )}
          </div>
        </div>

        <div ref={box} className="finance-chart">
          {shownBars.length >= 2 && width > 0 && height > 0 ? (
            <PriceChart
              bars={shownBars} lo={loIdx - first0} hi={endIdx - first0} fullBars={bars} events={events} style={style === "candle" ? "candle" : "line"}
              tool={tool === "measure" ? "measure" : "pan"} grahas={grahas}
              hoverBar={hoverBar} setHoverBar={setHoverBar} selection={selection} setSelection={setSelection}
              yView={yView} setYView={setYView} onPan={panBy} onZoom={zoomBy}
              markR={Number(markSize) || 9} markGap={Number(markGap) || 16}
              width={width} height={height} intraday={intraday} zone={zone} onLatest={away ? toLatest : undefined}
            />
          ) : null}
          {shownBars.length >= 2 && width > 0 && height > 0 ? null : (
            <p className="empty">{ohlc.isPending ? "Fetching prices…" : "Enter a Yahoo ticker (AAPL, RELIANCE.NS) or a CCXT pair (BTC/USDT)."}</p>
          )}
          {eventsQ.isError && <p role="alert" className="error banner finance-error">{eventsQ.error.message}</p>}
        </div>

        <div className="finance-ohlc">
          {active ? (
            <span className="finance-when" aria-live="polite">
              <span className="muted">{fmtWhen(active.t, intraday, zone)}</span>
              <select className="finance-zone" translate="no" value={zonePick === "mine" ? "mine" : "listed"} data-tip="Time zone: where it is listed, or yours"
                aria-label="Time zone" onChange={(e) => setZonePick(e.target.value)}>
                <option value="listed">{zonePlace(listedZone)} · {zoneAt(active.t, listedZone)}</option>
                <option value="mine">{zonePlace(myZone)} · {zoneAt(active.t, myZone)}</option>
              </select>
              <span>O <strong>{fmtPrice(active.o ?? active.c)}</strong></span>
              <span>H <strong>{fmtPrice(active.h ?? active.c)}</strong></span>
              <span>L <strong>{fmtPrice(active.l ?? active.c)}</strong></span>
              <span>C <strong>{fmtPrice(active.c)}</strong></span>
              {active.v != null && <span className="muted">Vol {active.v.toLocaleString()}</span>}
            </span>
          ) : <span className="muted">Hover for OHLC · drag to {tool === "measure" ? "measure %" : "slide timeframe"} · scroll to zoom · drag the price axis to stretch or squeeze it</span>}
          {eventsQ.isFetching && <span className="muted">Overlays…</span>}
          <EventsMenu kinds={kinds} toggle={(id) => toggleCsv(shownKinds, setShownKinds, id)} />
          <div role="group" aria-label="Graha overlays" className="astro-chips finance-grahas"
            data-tip={grahas.size === 0 ? "Choose grahas to draw their events; Mo draws the Moon's phases too" : undefined}>
            {GRAHAS.map((g) => (
              <button key={g.id} type="button" aria-pressed={grahas.has(g.id)} title={g.id}
                onClick={() => toggleCsv(shownGrahas, setShownGrahas, g.id)} style={{ "--g": g.color } as React.CSSProperties}>
                <i className="swatch" />{g.abbr}
              </button>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
