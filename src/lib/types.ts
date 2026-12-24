/** Mirrors the serialised types of clipmorph-core. */
export type Kind = "text" | "rich" | "code" | "url" | "color" | "image";
export type Protection = "keychain" | "passphrase" | "session";
export type MonitorState = "off" | "active" | "paused" | "private" | "unavailable";
export type SupportLevel = "supported" | "limited" | "manualOnly" | "unavailable";

export interface Status {
  vault: "uninitialised" | "locked" | "unlocked";
  protection: Protection | null;
  monitor: MonitorState;
  privateMode: boolean;
  pendingReviews: number;
  ocrPending: number;
  keyStore: string;
}

export interface Settings {
  revision: number;
  onboarded: boolean;
  theme: "light" | "dark" | "system";
  accent: "teal" | "coral" | "sage" | "forest";
  density: "comfortable" | "compact";
  reduceMotion: boolean;
  monitoring: boolean;
  privateMode: boolean;
  captureRichText: boolean;
  captureImages: boolean;
  trackSource: boolean;
  maxTextKb: number;
  maxImageMegapixels: number;
  continueInTray: boolean;
  launchAtLogin: boolean;
  globalShortcut: string;
  protectSensitive: boolean;
  sensitiveOverrides: [string, boolean][];
  autoLockMinutes: number;
  diagnostics: boolean;
  retentionDays: number;
  retentionClips: number;
  retentionMb: number;
  ocrAutomatic: boolean;
  ocrLanguage: string;
  localOnly: boolean;
  translationProvider: "none" | "builtin" | "libretranslate" | "deepl";
  translationUrl: string;
  translationTarget: string;
  keepTranslations: boolean;
  notifyCaptured: boolean;
  notifySensitive: boolean;
  notifySystem: boolean;
}

export interface Support { level: SupportLevel; detail: string }
export interface Capabilities {
  os: "windows" | "macos" | "linux";
  session: "native" | "x11" | "wayland" | "none";
  monitoring: Support;
  sourceApp: Support;
  concealedHint: Support;
}
export interface OcrStatus { available: boolean; engine: string | null; languages: string[]; detail: string }
export interface RuleInfo { id: string; label: string; description: string; onByDefault: boolean }
export interface WireError { code: string; message: string }

export interface Bootstrap {
  version: string;
  status: Status;
  settings: Settings;
  capabilities: Capabilities;
  ocr: OcrStatus;
  rules: RuleInfo[];
  traySupported: boolean;
  unlockError: WireError | null;
}

export interface ClipSummary {
  id: number;
  kind: Kind;
  title: string;
  preview: string;
  language: string | null;
  byteLength: number;
  width: number | null;
  height: number | null;
  createdAt: number;
  capturedAt: number;
  copyCount: number;
  useCount: number;
  sourceApp: string | null;
  pinned: boolean;
  favourite: boolean;
  collectionId: number | null;
  sensitivity: "safe" | "masked" | "approved" | "flagged";
  ocrState: "none" | "queued" | "done" | "failed" | "cancelled";
  hasHtml: boolean;
  tags: { name: string; color: string }[];
  colors: string[];
  snippet: string | null;
}

export interface ColorInfo { hex: string; rgb: string; hsl: string; name: string }
export interface ClipDetail {
  summary: ClipSummary;
  body: string;
  truncated: boolean;
  html: string | null;
  ocrText: string | null;
  ocrMasked: boolean;
  palette: (ColorInfo & { weight: number })[];
  nearDuplicates: ClipSummary[];
}
export interface ColorHit extends ColorInfo { clips: number; fromImages: boolean; distance: number | null }

export interface Page { items: ClipSummary[]; total: number; capped: boolean; mode: "all" | "words" | "contains" | "similar" }
export interface Overview {
  total: number; text: number; code: number; images: number; urls: number; colors: number; pinned: number;
  storageBytes: number; oldestAt: number | null;
  recent: ClipSummary[]; frequent: ClipSummary[]; pinnedClips: ClipSummary[];
}

export type Sort = "auto" | "newest" | "oldest" | "mostUsed";
export interface Query {
  text: string;
  kinds: Kind[];
  tags: string[];
  apps: string[];
  collectionId: number | null;
  from: number | null;
  to: number | null;
  pinned: boolean;
  favourite: boolean;
  sort: Sort;
}

export interface Rule { field: string; op: string; value: string }
export interface Collection { id: number; name: string; color: string; smart: boolean; matchAll: boolean; rules: Rule[]; count: number }
export type CollectionInput = Omit<Collection, "id" | "count">;
export interface Tag { id: number; name: string; color: string; count: number }
export interface Suggestion { kind: "recent" | "tag" | "collection" | "word"; value: string }
export interface CustomRule { id: number; name: string; pattern: string; enabled: boolean }

export interface SensitiveReview {
  id: string;
  masked: string;
  findings: { rule: string; label: string }[];
  sourceApp: string | null;
  expiresInSeconds: number;
}
export type SensitiveChoice = { action: "saveMasked"; keep: number[] } | { action: "saveOriginal" } | { action: "discard" };

export type CaptureOutcome =
  | { outcome: "saved"; id: number; kind: Kind }
  | { outcome: "duplicate"; id: number; kind: Kind }
  | { outcome: "blocked"; review: SensitiveReview }
  | { outcome: "skipped"; reason: string; message: string };

export type EngineEvent =
  | { type: "captured"; outcome: CaptureOutcome }
  | { type: "captureFailed"; code: string; message: string }
  | { type: "libraryChanged" }
  | { type: "statusChanged" }
  | { type: "packProgress"; from: string; to: string; done: number; total: number }
  | { type: "ocrFinished"; id: number; state: string };

export interface NewTranslation { source: string; result: string; from: string; to: string }
export interface Translation extends NewTranslation { id: number; createdAt: number }

export interface LanguagePack { from: string; to: string; downloadBytes: number; installedBytes: number; installed: boolean; files: string[] }

export interface TranslationRequest {
  ticket: string; provider: string; host: string; onThisComputer: boolean;
  characters: number; text: string; source: string; target: string;
}
export interface PerformanceStats { startupMs: number; memoryBytes: number; storageBytes: number }
