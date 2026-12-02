import assert from "node:assert/strict";
import { test } from "node:test";
import { barAxis, barTicks, fitLanes, laneHeight, laneRows, packRows, pushClear, ROW, shortWhen, timeTicks, zoneOffset, type LaneItem } from "./financeLanes.ts";

const overlaps = (a: { from: number; to: number }, b: { from: number; to: number }) => a.from < b.to && b.from < a.to;

test("packed rows never overlap, and what has no room becomes a dot", () => {
  // twelve flags 20px apart, each 80px wide: more than three rows can hold
  const items: LaneItem[] = Array.from({ length: 12 }, (_, i) => ({ x0: 10 + i * 20, x1: 10 + i * 20, widths: [80] }));
  const placed = packRows(items, 3, 1000);
  for (let r = 0; r < 3; r++) {
    const row = placed.filter((p) => p.row === r);
    row.forEach((a, i) => row.slice(i + 1).forEach((b) => assert.ok(!overlaps(a, b), `row ${r}: ${a.from}-${a.to} and ${b.from}-${b.to}`)));
  }
  assert.ok(placed.some((p) => p.fit === -1), "some had no room");
  assert.equal(placed.length, 12, "nothing is dropped");
  assert.deepEqual(laneRows(placed), { rows: 3, dots: true });
});

test("a flag gives up its time before it becomes a dot", () => {
  const items: LaneItem[] = [{ x0: 0, x1: 0, widths: [120, 40] }, { x0: 60, x1: 60, widths: [120, 40] }];
  const placed = packRows(items, 1, 1000);
  assert.equal(placed[0].fit, 0);
  assert.equal(placed[1].fit, -1);       // its short label still runs into the first's long one
  const two = packRows([{ x0: 0, x1: 0, widths: [40] }, { x0: 60, x1: 60, widths: [120, 40] }], 1, 1000);
  assert.equal(two[1].fit, 0);
  const cut = packRows([{ x0: 0, x1: 0, widths: [40] }, { x0: 60, x1: 60, widths: [120, 40] }], 1, 150);
  assert.equal(cut[1].fit, 1);           // the long label runs off the edge or into the first: the short one fits
  const short = packRows([{ x0: 0, x1: 0, widths: [50, 40] }, { x0: 50, x1: 50, widths: [120, 40] }], 2, 70);
  assert.equal(short[1].side, "left");   // near the right edge the label hangs left of its moment
});

test("a band holds its label when it fits, else puts it beside", () => {
  const [wide] = packRows([{ x0: 0, x1: 100, widths: [30] }], 1, 1000);
  assert.deepEqual([wide.side, wide.from, wide.to], ["in", 0, 100]);
  const [narrow] = packRows([{ x0: 0, x1: 10, widths: [30] }], 1, 1000);
  assert.equal(narrow.side, "right");
  assert.ok(narrow.to >= 40);
});

test("lanes give up rows to fit the height, the lowest first on a tie", () => {
  const busy = (n: number): LaneItem[] => Array.from({ length: n }, (_, i) => ({ x0: i * 5, x1: i * 5, widths: [100] }));
  const lanes = [{ items: busy(6), maxRows: 3 }, { items: busy(6), maxRows: 3 }];
  const all = fitLanes(lanes, 1000, 1000);
  assert.deepEqual(all.heights, [laneHeight(3, true), laneHeight(3, true)]);
  const tight = fitLanes(lanes, 1000, 2 * laneHeight(2, true) + ROW);
  assert.deepEqual(tight.heights, [laneHeight(3, true), laneHeight(2, true)]);
  assert.deepEqual(fitLanes([{ items: [], maxRows: 3 }], 1000, 0).heights, [0]);    // an empty lane takes no room
});

test("date ticks keep their distance and fit the span", () => {
  const t0 = Date.UTC(2026, 0, 1), year = 365 * 86_400_000;
  const months = timeTicks(t0, t0 + year, 1200);
  assert.ok(months.length >= 6 && months.length <= 13, `${months.length} ticks a year`);
  months.forEach((m, i) => i && assert.ok(((m.t - months[i - 1].t) / year) * 1200 >= 80));
  assert.ok(months.every((m) => m.t >= t0 && m.t <= t0 + year));
  const hours = timeTicks(t0, t0 + 86_400_000, 1200);
  assert.ok(hours.length >= 8, `${hours.length} ticks a day`);
  assert.ok(hours.some((h) => /^\d\d:00$/.test(h.label)));
  assert.deepEqual(timeTicks(t0, t0, 1200), []);
});

test("on the bar axis each bar takes the same width, a night or weekend shut none", () => {
  const H = 3_600_000;
  // two sessions of hourly bars, 9:00 to 15:00, a night between
  const day1 = Array.from({ length: 7 }, (_, i) => 9 * H + i * H);
  const ts = [...day1, ...day1.map((t) => t + 24 * H)];
  const ax = barAxis(ts);
  assert.equal(ax.step, H);
  ts.forEach((t, i) => assert.equal(ax.at(t), i));
  assert.equal(ax.at(15 * H + 9 * H), 6.5, "the night takes one bar's width");
  assert.equal(ax.at(ts[0] - H), -1);
  assert.equal(ax.time(ax.at(12.5 * H)), 12.5 * H);
  const ticks = barTicks(ts, 1300, (t) => (ax.at(t) / 13) * 1300);
  for (let i = 1; i < ticks.length; i++) assert.ok(ticks[i].x - ticks[i - 1].x >= 90 * 0.75, "ticks don't crowd");
  assert.ok(ticks.some((k) => !k.label.includes(":")), "the second day is named");
});

test("ticks and flags follow the zone asked for", () => {
  const t = Date.UTC(2026, 8, 17, 13, 30);     // 09:30 in New York (EDT), 19:00 in Kolkata
  assert.equal(shortWhen(t, "America/New_York"), "17 Sep 09:30");
  assert.equal(shortWhen(t, "Asia/Kolkata"), "17 Sep 19:00");
  assert.equal(zoneOffset(t, "UTC"), 0);
  const ticks = timeTicks(Date.UTC(2026, 8, 17, 0), Date.UTC(2026, 8, 20, 0), 1200, 90, "America/New_York");
  const midnight = ticks.find((k) => !k.label.includes(":"))!;
  assert.equal(shortWhen(midnight.t, "America/New_York").slice(-5), "00:00", "a day's tick at New York's midnight");
});

/** ``boxes`` handed to pushClear, failing once it has gone round them ``cap`` times: a loop that never ends fails the
 *  test, not hangs it */
function counted(boxes: { y0: number; y1: number }[], cap = 100) {
  let passes = 0;
  return { [Symbol.iterator]() { assert.ok(++passes <= cap, `went round its boxes ${cap} times`); return boxes[Symbol.iterator](); } };
}
const clearOf = (y: number, h: number, o: { y0: number; y1: number }) => o.y0 >= y + h + 2 - 1e-9 || o.y1 <= y - h - 2 + 1e-9;

test("an aspect pushed past a box it touches ends there, though the sum back comes a hair short", () => {
  // the opposition that froze the page: put under this box at 510.5292081112646 + 2 + 6, the sum back to the box's
  // bottom, 518.5292081112646 - 6 - 2, is a hair short of it, so it still touched the box and was put there again
  const a = 510.5292081112646, h = 6;
  assert.ok(a + 2 + h - h - 2 < a, "the sum back comes short");
  assert.equal(pushClear(505, h, counted([{ y0: a - 12, y1: a }]), false, 560), a + 2 + h);
});

test("an aspect is pushed past a stack of boxes, away from the price, or left past the price's edge", () => {
  const h = 6, under = [456.53, 470.53, 484.53, 498.53].map((y0) => ({ y0, y1: y0 + 12 }));
  const y = pushClear(460, h, counted(under), false, 560);
  assert.ok(under.every((o) => clearOf(y, h, o)), `${y} clear of every box`);
  assert.ok(y > 510, "below the lowest box");
  const over = [100, 114, 128].map((y0) => ({ y0, y1: y0 + 12 }));
  const up = pushClear(135, h, counted(over), true, 40);
  assert.ok(over.every((o) => clearOf(up, h, o)) && up < 100, `${up} over the highest box`);
  assert.ok(pushClear(135, h, counted(over), true, 110) + h < 110, "past the price's top it stops: the chart leaves it out");
});

test("pushClear always ends, clear of every box or past the edge, wherever the boxes fall", () => {
  let seed = 7;
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  for (let k = 0; k < 3000; k++) {
    const above = k % 2 === 0, h = 6, limit = above ? 60 + rand() * 100 : 400 + rand() * 200;
    const boxes = Array.from({ length: 1 + Math.floor(rand() * 12) }, () => {
      const y0 = 50 + rand() * 550;
      return { y0, y1: y0 + 6 + rand() * 18 };
    });
    const start = 100 + rand() * 450, y = pushClear(start, h, counted(boxes), above, limit);
    assert.ok(above ? y <= start : y >= start, "only ever moved away from the price");
    assert.ok((above ? y + h < limit : y - h > limit) || boxes.every((o) => clearOf(y, h, o)), `case ${k}: ${y} clear or out`);
  }
});
