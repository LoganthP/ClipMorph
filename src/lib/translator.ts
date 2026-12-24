import { api } from "./ipc";
import type { LanguagePack } from "./types";

const key = (p: LanguagePack) => `${p.from}-${p.to}`;

/** The packs needed to go from one language to another: one, or two by way of English. */
export function routeFor(packs: LanguagePack[], from: string, to: string): LanguagePack[] | null {
  if (from === to) return null;
  const find = (a: string, b: string) => packs.find((p) => p.from === a && p.to === b);
  const direct = find(from, to);
  if (direct) return [direct];
  const [a, b] = [find(from, "en"), find("en", to)];
  return a && b ? [a, b] : null;
}

const SPECIAL: Record<string, string> = { zh_hant: "Chinese (Traditional)", zh: "Chinese (Simplified)", hbs: "Serbo-Croatian", nb: "Norwegian", tl: "Filipino" };
const names = new Intl.DisplayNames(["en"], { type: "language" });
export const languageName = (code: string): string => SPECIAL[code] ?? names.of(code) ?? code;

export function languages(packs: LanguagePack[], side: "from" | "to") {
  return [...new Set(["en", ...packs.map((p) => p[side])])].map((value) => ({ value, label: languageName(value) })).sort((a, b) => a.label.localeCompare(b.label));
}

/** Best guess at the language of a text, on this computer. Short texts are often ambiguous. */
export async function detect(text: string, supported: string[]): Promise<string | null> {
  const { eld } = await import("eld/small");
  const sample = text.slice(0, 2000);
  let code: string = eld.detect(sample).language;
  // The two share a script; these letters and words only occur in Marathi.
  if (code === "mr" && !/ळ|आहे|आणि|नाही|मला|च्या/.test(sample)) code = "hi";
  if (code === "no") code = "nb";
  if (["sr", "hr", "bs"].includes(code) && !supported.includes(code)) code = "hbs";
  if (supported.includes(code) && code !== "") return code;
  return null;
}

let worker: Worker | null = null;
let loaded = new Set<string>();
let abort: (() => void) | null = null;
let idle: ReturnType<typeof setTimeout> | undefined;
let next = 0;

/** Stops any running translation and frees the engine's memory. */
export function stopTranslator() {
  clearTimeout(idle);
  worker?.terminate();
  worker = null;
  loaded = new Set();
  abort?.();
  abort = null;
}

export class Stopped extends Error {}

/** Translates inside the app. Packs in `route` must be installed. */
export async function translateHere(text: string, route: LanguagePack[], onProgress: (share: number) => void): Promise<string> {
  clearTimeout(idle);
  // Each model holds tens of megabytes; keep a few, not every one tried.
  if (loaded.size > 3) stopTranslator();
  const packs = await Promise.all(route.map(async (p) => ({
    key: key(p), from: p.from, to: p.to,
    files: loaded.has(key(p)) ? undefined : Object.fromEntries(await Promise.all(p.files.map(async (kind) => [kind, await api.readPack(p.from, p.to, kind)] as const))),
  })));
  const w = (worker ??= new Worker("/translator/worker.js"));
  const id = ++next;
  try {
    return await new Promise<string>((resolve, reject) => {
      abort = () => reject(new Stopped());
      w.onerror = () => reject(new Error("The translator couldn't start."));
      w.onmessage = ({ data }: MessageEvent<{ id: number; progress?: number; result?: string; error?: string }>) => {
        if (data.id !== id) return;
        if (data.progress !== undefined) onProgress(data.progress);
        else if (data.error !== undefined) reject(new Error("This text couldn't be translated. Try a shorter piece, or remove and download the language again in Settings."));
        else {
          packs.forEach((p) => loaded.add(p.key));
          resolve(data.result ?? "");
        }
      };
      w.postMessage({ id, text, packs }, packs.flatMap((p) => Object.values(p.files ?? {})));
    });
  } catch (e) {
    if (!(e instanceof Stopped)) stopTranslator();
    throw e;
  } finally {
    abort = null;
    clearTimeout(idle);
    idle = setTimeout(stopTranslator, 120_000);
  }
}
