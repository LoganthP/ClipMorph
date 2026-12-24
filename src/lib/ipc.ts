import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type * as T from "./types";

/** Every engine error arrives as a code and a sentence that can be shown as it is. */
export class AppError extends Error {
  constructor(readonly code: string, message: string) {
    super(message);
  }
}

async function call<R>(command: string, args?: Record<string, unknown>): Promise<R> {
  try {
    return await invoke<R>(command, args);
  } catch (e) {
    const w = e as Partial<T.WireError> | string;
    if (typeof w === "object" && w?.message) throw new AppError(w.code ?? "unknown", w.message);
    throw new AppError("unknown", "ClipMorph couldn't do that. Please try again.");
  }
}

export const onEngineEvent = (f: (e: T.EngineEvent) => void) => listen<T.EngineEvent>("clipmorph", (e) => f(e.payload));

export const PAGE_SIZE = 60;

export const api = {
  bootstrap: () => call<T.Bootstrap>("bootstrap"),
  status: () => call<T.Status>("status"),
  keyStoreCheck: () => call<void>("key_store_check"),
  createVault: (protection: T.Protection, passphrase?: string) => call<void>("create_vault", { protection, passphrase }),
  unlock: (passphrase?: string) => call<void>("unlock", { passphrase }),
  lock: () => call<void>("lock"),
  rotateKey: (passphrase?: string) => call<void>("rotate_key", { passphrase }),
  changeProtection: (to: T.Protection, current?: string, newPassphrase?: string) =>
    call<void>("change_protection", { to, current, newPassphrase }),
  eraseVault: () => call<void>("erase_vault"),

  settings: () => call<T.Settings>("settings"),
  updateSettings: (settings: T.Settings) => call<T.Settings>("update_settings", { settings }),
  setPrivateMode: (on: boolean) => call<void>("set_private_mode", { on }),
  setPaused: (on: boolean) => call<void>("set_paused", { on }),

  captureNow: () => call<T.CaptureOutcome>("capture_now"),
  captureText: (text: string) => call<T.CaptureOutcome>("capture_text", { text }),

  search: (q: T.Query, offset = 0, limit = PAGE_SIZE) =>
    call<T.Page>("search", { query: { ...q, offset, limit, utcOffsetMinutes: -new Date().getTimezoneOffset() } }),
  suggest: (prefix: string) => call<T.Suggestion[]>("suggest", { prefix }),
  rememberSearch: (query: string) => call<void>("remember_search", { query }),
  clearRecentSearches: () => call<void>("clear_recent_searches"),
  overview: () => call<T.Overview>("overview"),
  clip: (id: number) => call<T.ClipDetail>("clip", { id }),
  thumbnail: (id: number) => call<ArrayBuffer>("thumbnail", { id }),
  fullImage: (id: number) => call<ArrayBuffer>("full_image", { id }),
  copyClip: (id: number, how: "original" | "plainText" | "ocrText" = "original") => call<void>("copy_clip", { id, how }),
  copyValue: (text: string) => call<void>("copy_value", { text }),
  deleteClips: (ids: number[]) => call<number>("delete_clips", { ids }),
  clearHistory: (keepPinned: boolean) => call<number>("clear_history", { keepPinned }),
  setFlag: (ids: number[], flag: "pinned" | "favourite", on: boolean) => call<void>("set_flag", { ids, flag, on }),
  openLink: (id: number) => call<void>("open_link", { id }),

  collections: () => call<T.Collection[]>("collections"),
  saveCollection: (id: number | null, input: T.CollectionInput) => call<number>("save_collection", { id, input }),
  deleteCollection: (id: number) => call<void>("delete_collection", { id }),
  reorderCollections: (ids: number[]) => call<void>("reorder_collections", { ids }),
  moveClips: (ids: number[], collection: number | null) => call<number>("move_clips", { ids, collection }),
  tags: () => call<T.Tag[]>("tags"),
  updateTag: (id: number, name: string, color: string) => call<void>("update_tag", { id, name, color }),
  deleteTag: (id: number) => call<void>("delete_tag", { id }),
  tagClips: (ids: number[], name: string, add: boolean) => call<void>("tag_clips", { ids, name, add }),
  sourceApps: () => call<string[]>("source_apps"),

  colors: (query: string, tolerance: number, imagesOnly: boolean) => call<T.ColorHit[]>("colors", { query, tolerance, imagesOnly }),
  clipsWithColor: (hex: string) => call<T.ClipSummary[]>("clips_with_color", { hex }),

  excludedApps: () => call<string[]>("excluded_apps"),
  setExcludedApp: (name: string, excluded: boolean) => call<void>("set_excluded_app", { name, excluded }),
  customRules: () => call<T.CustomRule[]>("custom_rules"),
  saveCustomRule: (id: number | null, name: string, pattern: string, enabled: boolean) =>
    call<void>("save_custom_rule", { id, name, pattern, enabled }),
  deleteCustomRule: (id: number) => call<void>("delete_custom_rule", { id }),
  testDetection: (text: string) => call<{ masked: string; labels: string[] }>("test_detection", { text }),
  reviews: () => call<T.SensitiveReview[]>("reviews"),
  previewMasking: (id: string, keep: number[]) => call<string>("preview_masking", { id, keep }),
  resolveReview: (id: string, choice: T.SensitiveChoice) => call<T.CaptureOutcome | null>("resolve_review", { id, choice }),

  ocrStatus: () => call<T.OcrStatus>("ocr_status"),
  requestOcr: (id: number) => call<void>("request_ocr", { id }),
  cancelOcr: (id?: number) => call<void>("cancel_ocr", { id }),

  hasTranslationKey: () => call<boolean>("has_translation_key"),
  setTranslationKey: (key?: string) => call<void>("set_translation_key", { key }),
  prepareTranslation: (text: string, source: string, target: string) =>
    call<T.TranslationRequest>("prepare_translation", { text, source, target }),
  sendTranslation: (ticket: string) => call<string>("send_translation", { ticket }),

  saveTranslation: (translation: T.NewTranslation) => call<"saved" | "off" | "looksSecret">("save_translation", { translation }),
  translations: (search: string, offset: number, limit: number) => call<{ items: T.Translation[]; total: number }>("translations", { search, offset, limit }),
  deleteTranslations: (ids: number[]) => call<number>("delete_translations", { ids }),
  clearTranslations: () => call<number>("clear_translations"),

  languagePacks: () => call<T.LanguagePack[]>("language_packs"),
  downloadPack: (from: string, to: string) => call<void>("download_pack", { from, to }),
  cancelPackDownload: () => call<void>("cancel_pack_download"),
  removePack: (from: string, to: string) => call<void>("remove_pack", { from, to }),
  readPack: (from: string, to: string, kind: string) => call<ArrayBuffer>("read_pack", { from, to, kind }),

  diagnostics: () => call<string>("diagnostics"),
  createBackup: (passphrase: string) => call<number | null>("create_backup", { passphrase }),
  restoreBackup: (passphrase: string) => call<{ added: number; alreadyPresent: number } | null>("restore_backup", { passphrase }),
  performanceStats: (uiReady: boolean) => call<T.PerformanceStats>("performance_stats", { uiReady }),
};
