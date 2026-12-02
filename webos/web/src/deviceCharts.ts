import { api, chartName, type CloudChart } from "./api";
import { download } from "./Windows";

/** Where Save puts a chart (Settings > Display > Save charts to): the account's cloud, or a folder on this PC. */
export type SaveTo = "cloud" | "device";

// The charts saved on this PC: real .vs files in a folder the user picks once (Chrome and Edge's File System Access).
// Each Save writes "<name>.vs" there, overwriting the file of that name; clearing the browser's data can't touch them.
// Only the folder's handle is kept in this browser (IndexedDB): if that is cleared, the app asks for the folder again.
// A browser without folder access (Safari, Firefox) downloads the file instead, into its downloads folder.

/** the parts of the File System Access API the app uses (Chromium only, so not in TypeScript's DOM types) */
type Access = { mode: "readwrite" };
export type Folder = FileSystemDirectoryHandle & {
  queryPermission(a: Access): Promise<PermissionState>; requestPermission(a: Access): Promise<PermissionState>;
  values(): AsyncIterable<FileSystemHandle>;
};
type FileTypes = { description: string; accept: Record<string, string[]> }[];
type Pickers = {
  showDirectoryPicker(o?: { id?: string; mode?: "readwrite"; startIn?: Folder | "documents" }): Promise<Folder>;
  showOpenFilePicker(o?: { multiple?: boolean; types?: FileTypes; startIn?: Folder | "documents"; id?: string }): Promise<FileSystemFileHandle[]>;
  showSaveFilePicker(o?: { suggestedName?: string; types?: FileTypes; startIn?: Folder | "documents"; id?: string }): Promise<FileSystemFileHandle>;
};
const pickers = window as unknown as Partial<Pickers>;
/** this browser can keep a folder (Chrome, Edge): else Save downloads the file */
export const folderAccess = typeof pickers.showDirectoryPicker === "function";
const TYPES: FileTypes = [{ description: "Chart files", accept: { "text/plain": [".vs", ".jhd", ".s"] } }];
const RW: Access = { mode: "readwrite" };
const cancelled = (e: unknown) => (e as Error)?.name === "AbortError";

// the folder's handle, kept in IndexedDB (a handle can't go in localStorage)
const DB = "sudarshana-folder", STORE = "handles", KEY = "charts";
function idb(mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest | void): Promise<unknown> {
  return new Promise((done, fail) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onerror = () => fail(r.error);
    r.onsuccess = () => {
      const t = r.result.transaction(STORE, mode), req = work(t.objectStore(STORE));
      t.oncomplete = () => { done(req ? req.result : undefined); r.result.close(); };
      t.onerror = t.onabort = () => fail(t.error);
    };
  });
}
let folder: Folder | null | undefined;   // undefined: not read yet
/** the folder chosen for charts, if any (its permission may still need asking) */
export async function chartFolder(): Promise<Folder | null> {
  if (folder === undefined) folder = folderAccess ? ((await idb("readonly", (s) => s.get(KEY)).catch(() => null)) as Folder | undefined) ?? null : null;
  return folder;
}
/** Choose the folder (from a click: the browser asks only then); null when the user cancels. */
export async function chooseFolder(): Promise<Folder | null> {
  try {
    const now = await chartFolder();
    const f = await pickers.showDirectoryPicker!({ id: "charts", mode: "readwrite", startIn: now ?? "documents" });
    await idb("readwrite", (s) => s.put(f, KEY));
    return (folder = f);
  } catch (e) { if (cancelled(e)) return null; throw e; }
}
/** the folder, allowed for writing: asked for (from a click) when ask, else only if the browser already allows it */
async function allowed(ask: boolean): Promise<Folder | null> {
  const f = await chartFolder();
  if (!f) return ask ? chooseFolder() : null;
  if ((await f.queryPermission(RW)) === "granted") return f;
  return ask && (await f.requestPermission(RW)) === "granted" ? f : null;
}
/** What Open chart > This PC shows of the folder: its name, and whether the browser still has to ask before reading it. */
export async function folderState(): Promise<{ name: string; ready: boolean } | null> {
  const f = await chartFolder();
  return f ? { name: f.name, ready: (await f.queryPermission(RW)) === "granted" } : null;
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

/** a chart's name as a file name: the characters no file name may have become "-" */
const fileName = (name: string) => name.replace(/[\\/:*?"<>|]/g, "-").trim() + ".vs";
/** the chart files in the folder, by chart name: a .vs before a .jhd of the same name */
async function files(f: Folder) {
  const found = new Map<string, FileSystemFileHandle>();
  for await (const h of f.values()) {
    if (h.kind !== "file" || !/\.(vs|s|jhd)$/i.test(h.name)) continue;
    const name = chartName(h.name), was = found.get(name);
    if (!was || /\.jhd$/i.test(was.name)) found.set(name, h as FileSystemFileHandle);
  }
  return found;
}
async function write(f: Folder, file: string, content: string) {
  const w = await (await f.getFileHandle(file, { create: true })).createWritable();
  await w.write(content);
  await w.close();
}
async function find(name: string) {
  const f = await allowed(false);
  const h = f && (await files(f)).get(name);
  if (!f || !h) throw new Error(`No chart named ${name} in the folder.`);
  return { f, h };
}

export const device = {
  /** the folder's charts, newest first, each with its birth moment and place (a .jhd shows its name only); none till it is allowed */
  list: async (): Promise<CloudChart[]> => {
    const f = await allowed(false);
    if (!f) return [];
    const rows = await Promise.all([...(await files(f))].map(async ([name, h]) => {
      const file = await h.getFile();
      return { name, updated: Math.floor(file.lastModified / 1000), ...(/\.jhd$/i.test(h.name) ? {} : summary(await file.text())) };
    }));
    return rows.sort((a, b) => b.updated - a.updated);
  },
  chart: async (name: string) => { const { h } = await find(name); return { name, content: await (await h.getFile()).text() }; },
  /** "<name>.vs" into the folder, overwriting the file of that name; without folder access, a download */
  save: async (name: string, content: string) => {
    if (!folderAccess) { download(fileName(name), content); return { name }; }
    const f = await allowed(true);
    if (!f) throw new Error("Choose a folder for your charts first (Settings > Display > Save charts to).");
    await write(f, fileName(name), content);
    return { name };
  },
  rename: async (old: string, name: string) => {
    const { f, h } = await find(old);
    if ((await files(f)).has(name)) throw new Error(`There is already a chart named ${name} in the folder.`);
    await write(f, /\.jhd$/i.test(h.name) ? fileName(name).replace(/\.vs$/, ".jhd") : fileName(name), await (await h.getFile()).text());
    await f.removeEntry(h.name);
    return { name };
  },
  /** the folder allowed (from a click): chosen first if there is none */
  ready: async () => { await allowed(true); },
  remove: async (name: string) => { const { f, h } = await find(name); await f.removeEntry(h.name); return { name }; },
};

/** A file the user saves (Download .vs / .jhd): a save dialog that opens in the charts' folder, else a plain download.
 *  The dialog comes first, while the click still counts, and the file is made after. */
export async function saveFile(name: string, make: () => Promise<string>) {
  if (!pickers.showSaveFilePicker) return download(name, await make());
  const f = await chartFolder();
  let h: FileSystemFileHandle;
  try { h = await pickers.showSaveFilePicker({ suggestedName: name, types: TYPES, ...(f ? { startIn: f } : { id: "charts" }) }); }
  catch (e) { if (cancelled(e)) return; throw e; }
  const w = await h.createWritable();
  await w.write(await make());
  await w.close();
}
/** Chart files the user opens, from a dialog that opens in the charts' folder; null where the browser has no such dialog (use an <input type=file>). */
export async function pickFiles(): Promise<File[] | null> {
  if (!pickers.showOpenFilePicker) return null;
  const f = await chartFolder();
  try { return await Promise.all((await pickers.showOpenFilePicker({ multiple: true, types: TYPES, ...(f ? { startIn: f } : { id: "charts" }) })).map((h) => h.getFile())); }
  catch (e) { if (cancelled(e)) return []; throw e; }
}

/** The saved charts Save writes to and the top bar's unsaved marks read: the cloud's or this PC's folder, as the setting says.
 *  ready: before anything slow, from the Save click, so the browser may still ask for the folder. */
export const saved = (to: SaveTo) => to === "device"
  ? { key: ["deviceCharts"], ready: () => (folderAccess ? device.ready() : Promise.resolve()), list: device.list, chart: device.chart, save: device.save, rename: device.rename, remove: device.remove }
  : { key: ["cloudCharts"], ready: () => Promise.resolve(), list: api.cloudCharts, chart: api.cloudChart, save: api.saveCloudChart, rename: api.renameCloudChart, remove: api.deleteCloudChart };
