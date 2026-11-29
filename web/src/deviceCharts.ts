import { api, type CloudChart } from "./api";

/** Where Save puts a chart (Settings > Display > Save charts to): the account's cloud, or this browser on this device. */
export type SaveTo = "cloud" | "device";

// The charts saved on this device: in this browser's IndexedDB, each a .vs file's text under its name, as the cloud keeps them.
// They stay in this browser on this device (and this address: 127.0.0.1 and the tunnel link are two); clearing the site's data removes them.
const DB = "sudarshana", STORE = "charts";
interface Row { name: string; content: string; updated: number }   // updated: seconds, as the cloud's

let opened: Promise<IDBDatabase> | null = null;
function db(): Promise<IDBDatabase> {
  opened ??= new Promise((done, fail) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE, { keyPath: "name" });
    r.onsuccess = () => done(r.result);
    r.onerror = () => { opened = null; fail(new Error("This browser won't keep charts on this device.")); };
  });
  return opened;
}
/** one transaction on the store; resolves with the last request's result once it has been written */
async function run<T>(mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest<T> | void): Promise<T> {
  const t = (await db()).transaction(STORE, mode);
  const req = work(t.objectStore(STORE));
  return new Promise((done, fail) => {
    t.oncomplete = () => done(req ? req.result : (undefined as T));
    t.onerror = t.onabort = () => fail(t.error ?? new Error("Couldn't save on this device."));
  });
}

/** What the Open chart list shows of a .vs file: as server/auth.py _summary does for the cloud's; empty for one it can't read. */
export function summary(content: string): Omit<CloudChart, "name" | "updated"> {
  try {
    const d = JSON.parse(content), b = d.birth ?? {}, m = d.meta ?? {};
    if (b.year == null || b.month == null || b.day == null) return {};
    const notes = String(d.notes ?? "").trim();
    return { year: b.year, month: b.month, day: b.day, hour: b.hour_local ?? null, tz: b.tz_east_hours, place: m.city || b.place || "", state: m.state || "",
      country: m.country || "", notes: !!notes, lat: b.latitude, lon: b.longitude_east, city: m.city || "", dst: !!m.dst, gender: m.gender || 0,
      noteText: notes, category: String(d.category ?? "") };
  } catch { return {}; }
}

/** A chart saved again has no category in its file: it keeps the one it was saved under (server/auth.py _keep_category). */
function keepCategory(old: string | undefined, next: string) {
  try {
    const was = JSON.parse(old ?? "{}").category, d = JSON.parse(next);
    return !was || !d || typeof d !== "object" || "category" in d ? next : JSON.stringify({ ...d, category: was }, null, 2) + "\n";
  } catch { return next; }
}

const get = (name: string) => run<Row | undefined>("readonly", (s) => s.get(name));

export const device = {
  /** newest first, each with its birth moment and place, like the cloud's list */
  list: async (): Promise<CloudChart[]> => (await run<Row[]>("readonly", (s) => s.getAll()))
    .sort((a, b) => b.updated - a.updated).map((r) => ({ name: r.name, updated: r.updated, ...summary(r.content) })),
  chart: async (name: string) => {
    const r = await get(name);
    if (!r) throw new Error("No chart of that name on this device.");
    return { name, content: r.content };
  },
  /** under its name: the same name again overwrites it */
  save: async (name: string, content: string) => {
    const old = await get(name);
    await run("readwrite", (s) => { s.put({ name, content: keepCategory(old?.content, content), updated: Math.floor(Date.now() / 1000) }); });
    return { name };
  },
  rename: async (old: string, name: string) => {
    const r = await get(old);
    if (!r) throw new Error("No chart of that name on this device.");
    if (await get(name)) throw new Error(`There is already a chart named ${name} on this device.`);
    await run("readwrite", (s) => { s.delete(old); s.put({ ...r, name }); });
    return { name };
  },
  remove: async (name: string) => { await run("readwrite", (s) => { s.delete(name); }); return { name }; },
};

/** The saved charts Save writes to and the top bar's unsaved marks read: the cloud's or this device's, as the setting says. */
export const saved = (to: SaveTo) => to === "device"
  ? { key: ["deviceCharts"], list: device.list, chart: device.chart, save: device.save, rename: device.rename, remove: device.remove }
  : { key: ["cloudCharts"], list: api.cloudCharts, chart: api.cloudChart, save: api.saveCloudChart, rename: api.renameCloudChart, remove: api.deleteCloudChart };
