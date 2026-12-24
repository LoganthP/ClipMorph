import { vi } from "vitest";
import type { Bootstrap, ClipDetail, ClipSummary, EngineEvent, LanguagePack, Overview, Settings, Status } from "../lib/types";

/** A stand-in for the Rust side. It is only ever imported by tests; the app has no built-in data. */
export const settings = (patch: Partial<Settings> = {}): Settings => ({
  revision: 1, onboarded: true, theme: "light", accent: "teal", density: "comfortable", reduceMotion: true, monitoring: false, privateMode: false,
  captureRichText: true, captureImages: true, trackSource: false, maxTextKb: 1024, maxImageMegapixels: 40, continueInTray: false, launchAtLogin: false,
  globalShortcut: "", protectSensitive: true, sensitiveOverrides: [], autoLockMinutes: 0, diagnostics: false, retentionDays: 90, retentionClips: 0, retentionMb: 1024,
  ocrAutomatic: true, ocrLanguage: "eng", localOnly: true, translationProvider: "builtin", translationUrl: "http://localhost:5000", translationTarget: "en", keepTranslations: true,
  notifyCaptured: false, notifySensitive: true, notifySystem: false, ...patch,
});
export const status = (patch: Partial<Status> = {}): Status => ({ vault: "unlocked", protection: "keychain", monitor: "off", privateMode: false, pendingReviews: 0, ocrPending: 0, keyStore: "Test Store", ...patch });
export const clip = (id: number, patch: Partial<ClipSummary> = {}): ClipSummary => ({
  id, kind: "text", title: `Clip ${id}`, preview: `Clip ${id}`, language: null, byteLength: 6, width: null, height: null, createdAt: Date.now(), capturedAt: Date.now(),
  copyCount: 1, useCount: 0, sourceApp: null, pinned: false, favourite: false, collectionId: null, sensitivity: "safe", ocrState: "none", hasHtml: false, tags: [], colors: [], snippet: null, ...patch,
});
export const detail = (summary: ClipSummary, patch: Partial<ClipDetail> = {}): ClipDetail => ({ summary, body: summary.preview, truncated: false, html: null, ocrText: null, ocrMasked: false, palette: [], nearDuplicates: [], ...patch });
export const overview = (clips: ClipSummary[]): Overview => ({ total: clips.length, text: clips.length, code: 0, images: 0, urls: 0, colors: 0, pinned: 0, storageBytes: 4096, oldestAt: null, recent: clips, frequent: [], pinnedClips: [] });
export const boot = (patch: Partial<Bootstrap> = {}): Bootstrap => ({
  version: "0.0.0", status: status(), settings: settings(), rules: [{ id: "api-key", label: "API key", description: "Known keys", onByDefault: true }],
  capabilities: { os: "linux", session: "x11", monitoring: { level: "supported", detail: "Events." }, sourceApp: { level: "limited", detail: "Active window." }, concealedHint: { level: "supported", detail: "Skipped." } },
  ocr: { available: true, engine: "Tesseract", languages: ["eng"], detail: "Local." }, traySupported: true, unlockError: null, ...patch,
});

export const pack = (from: string, to: string, installed = false): LanguagePack => ({ from, to, downloadBytes: 15_000_000, installedBytes: 21_000_000, installed, files: ["lex", "model", "vocab"] });

type Handler = (args: Record<string, unknown>) => unknown;
export const handlers: Record<string, Handler> = {};
export const calls: { command: string; args: Record<string, unknown> }[] = [];
let listener: ((e: { payload: EngineEvent }) => void) | null = null;

export const invoke = vi.fn(async (command: string, args: Record<string, unknown> = {}) => {
  calls.push({ command, args });
  const h = handlers[command];
  if (!h) throw new Error(`unexpected command ${command}`);
  return h(args);
});
export const listen = vi.fn(async (_: string, f: typeof listener) => { listener = f; return () => { listener = null; }; });
export const emit = (e: EngineEvent) => listener?.({ payload: e });
export const called = (command: string) => calls.filter((c) => c.command === command).map((c) => c.args);

/** Installs an engine holding `clips`, with every read command answered from them. */
export function engine(clips: ClipSummary[] = [], b: Bootstrap = boot()) {
  calls.length = 0;
  for (const k of Object.keys(handlers)) delete handlers[k];
  const state = { settings: b.settings, status: b.status };
  Object.assign(handlers, {
    bootstrap: () => ({ ...b, ...state }),
    status: () => state.status,
    settings: () => state.settings,
    update_settings: (a: { settings: Settings }) => (state.settings = a.settings),
    reviews: () => [], overview: () => overview(clips), collections: () => [], tags: () => [], source_apps: () => [], excluded_apps: () => [], custom_rules: () => [],
    suggest: () => [], remember_search: () => null, performance_stats: () => ({ startupMs: 1, memoryBytes: 1, storageBytes: 1 }), has_translation_key: () => false,
    save_translation: () => "saved", translations: () => ({ items: [], total: 0 }), delete_translations: (a: { ids: number[] }) => a.ids.length, clear_translations: () => 0,
    language_packs: () => [pack("en", "hi"), pack("hi", "en"), pack("es", "en"), pack("en", "ta")], read_pack: () => new ArrayBuffer(8), cancel_pack_download: () => null, remove_pack: () => null,
    test_detection: () => ({ masked: "", labels: [] }), colors: () => [], clips_with_color: () => [], thumbnail: () => new ArrayBuffer(8), full_image: () => new ArrayBuffer(8),
    search: (a: { query: { text: string; offset: number; limit: number } }) => {
      const hits = clips.filter((c) => c.preview.toLowerCase().includes(a.query.text.toLowerCase()));
      return { items: hits.slice(a.query.offset, a.query.offset + a.query.limit), total: hits.length, capped: false, mode: a.query.text ? "words" : "all" };
    },
    clip: (a: { id: number }) => detail(clips.find((c) => c.id === a.id)!),
    copy_clip: () => null, set_flag: () => null, delete_clips: (a: { ids: number[] }) => a.ids.length, set_paused: () => null, set_private_mode: () => null,
  } satisfies Record<string, (a: never) => unknown>);
  return state;
}
