import { create } from "zustand";
import { api, AppError } from "./lib/ipc";
import { stopTranslator } from "./lib/translator";
import { KIND_LABEL } from "./lib/format";
import type { Bootstrap, CaptureOutcome, EngineEvent, Query, SensitiveReview, Settings, Status } from "./lib/types";

export const PAGES = ["overview", "clips", "collections", "colours", "translate", "privacy"] as const;
export type PageName = (typeof PAGES)[number] | "settings";

export interface Toast {
  id: number;
  text: string;
  tone: "ok" | "info" | "error";
  action?: { label: string; run: () => void };
}

export const EMPTY_QUERY: Query = {
  text: "", kinds: [], tags: [], apps: [], collectionId: null, from: null, to: null, pinned: false, favourite: false, sort: "auto",
};

interface State {
  boot: Bootstrap | null;
  bootError: string | null;
  status: Status | null;
  settings: Settings | null;
  page: PageName;
  query: Query;
  /** Bumped whenever saved data changes; views refetch when it does. */
  revision: number;
  freshId: number | null;
  activeId: number | null;
  inspectorOpen: boolean;
  selected: Set<number>;
  reviews: SensitiveReview[];
  reviewing: boolean;
  lastSkipped: string | null;
  toasts: Toast[];
  paletteOpen: boolean;
  quickCaptureOpen: boolean;
  consentOpen: boolean;
  /** Which clips the "Delete all" dialog is about: everything, or what a search shows. */
  deleting: "all" | Query | null;
  translateText: string;
  packProgress: { done: number; total: number; key: string } | null;

  load: () => Promise<void>;
  refreshStatus: () => Promise<void>;
  go: (page: PageName) => void;
  browse: (query: Partial<Query>) => void;
  setQuery: (patch: Partial<Query>) => void;
  open: (id: number | null) => void;
  select: (ids: Set<number>) => void;
  changed: () => void;
  patchSettings: (patch: Partial<Settings>) => Promise<boolean>;
  toast: (text: string, tone?: Toast["tone"], action?: Toast["action"]) => void;
  dismiss: (id: number) => void;
  onOutcome: (o: CaptureOutcome, manual: boolean) => void;
  onEvent: (e: EngineEvent) => void;
  capture: () => Promise<void>;
  set: (patch: Partial<State>) => void;
}

let toastId = 0;

export const useApp = create<State>((set, get) => ({
  boot: null,
  bootError: null,
  status: null,
  settings: null,
  page: "overview",
  query: EMPTY_QUERY,
  revision: 0,
  freshId: null,
  activeId: null,
  inspectorOpen: true,
  selected: new Set(),
  reviews: [],
  reviewing: false,
  lastSkipped: null,
  toasts: [],
  paletteOpen: false,
  quickCaptureOpen: false,
  consentOpen: false,
  deleting: null,
  translateText: "",
  packProgress: null,

  set: (patch) => set(patch),

  load: async () => {
    try {
      const boot = await api.bootstrap();
      const reviews = boot.status.vault === "unlocked" ? await api.reviews() : [];
      set((s) => ({ boot, bootError: null, status: boot.status, settings: boot.settings, reviews, revision: s.revision + 1 }));
    } catch (e) {
      set({ bootError: message(e) });
    }
  },

  refreshStatus: async () => {
    const before = get().status?.vault;
    const [status, settings] = await Promise.all([api.status(), api.settings()]);
    set({ status, settings });
    if (before !== status.vault) {
      // Nothing from an unlocked vault may stay on screen or in memory once it is locked.
      if (status.vault !== "unlocked") {
        stopTranslator();
        set({ activeId: null, deleting: null, selected: new Set(), reviews: [], query: EMPTY_QUERY, translateText: "", paletteOpen: false, quickCaptureOpen: false, reviewing: false, page: "overview" });
      }
      await get().load();
    }
  },

  go: (page) => set({ page, selected: new Set(), paletteOpen: false }),
  browse: (patch) => set({ page: "clips", query: { ...EMPTY_QUERY, ...patch }, selected: new Set(), paletteOpen: false }),
  setQuery: (patch) => set((s) => ({ query: { ...s.query, ...patch }, selected: new Set() })),
  open: (activeId) => set((s) => ({ activeId, inspectorOpen: activeId !== null || s.inspectorOpen })),
  select: (selected) => set({ selected }),
  changed: () => set((s) => ({ revision: s.revision + 1 })),

  patchSettings: async (patch) => {
    const old = get().settings;
    if (!old) return false;
    set({ settings: { ...old, ...patch } });
    try {
      const settings = await api.updateSettings({ ...old, ...patch });
      set({ settings, status: await api.status() });
      return true;
    } catch (e) {
      set({ settings: old });
      get().toast(message(e), "error");
      return false;
    }
  },

  toast: (text, tone = "ok", action) => {
    const id = ++toastId;
    set((s) => ({ toasts: [...s.toasts.filter((t) => t.text !== text).slice(-3), { id, text, tone, action }] }));
    setTimeout(() => get().dismiss(id), tone === "error" || action ? 9000 : 3200);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  onOutcome: (o, manual) => {
    const { toast, settings } = get();
    if (o.outcome === "saved" || o.outcome === "duplicate") {
      set((s) => ({ revision: s.revision + 1, freshId: o.id }));
      if (manual || settings?.notifyCaptured)
        toast(o.outcome === "saved" ? `${KIND_LABEL[o.kind]} saved` : "Already saved. Moved to the top.", "ok",
          manual ? { label: "Show", run: () => { get().browse({}); get().open(o.id); } } : undefined);
    } else if (o.outcome === "blocked") {
      set((s) => ({ reviews: [...s.reviews.filter((r) => r.id !== o.review.id && r.masked !== o.review.masked), o.review], reviewing: manual || s.reviewing }));
      if (!manual && settings?.notifySensitive)
        toast("Possible secret copied. It wasn't saved.", "info", { label: "Review", run: () => set({ reviewing: true }) });
    } else {
      set({ lastSkipped: o.message });
      if (manual) toast(o.message, "info");
    }
  },

  onEvent: (e) => {
    switch (e.type) {
      case "captured":
        get().onOutcome(e.outcome, false);
        break;
      case "captureFailed":
        set({ lastSkipped: e.message });
        // Copying a file is routine, not an error; it is only noted on the status card.
        if (e.code !== "clipboard" || !e.message.includes("copied files")) get().toast(e.message, "error");
        break;
      case "packProgress":
        set({ packProgress: { done: e.done, total: e.total, key: `${e.from}-${e.to}` } });
        break;
      case "libraryChanged":
        get().changed();
        break;
      case "ocrFinished":
        get().changed();
        void get().refreshStatus();
        break;
      case "statusChanged":
        void get().refreshStatus();
        break;
    }
  },

  capture: async () => {
    try {
      get().onOutcome(await api.captureNow(), true);
    } catch (e) {
      get().toast(message(e), "error");
    }
  },
}));

export const message = (e: unknown) => (e instanceof AppError || e instanceof Error ? e.message : "Something went wrong. Please try again.");

/** Runs an action and shows its error, if any. Returns whether it worked. */
export async function attempt(f: () => Promise<unknown>, success?: string): Promise<boolean> {
  try {
    await f();
    if (success) useApp.getState().toast(success);
    return true;
  } catch (e) {
    useApp.getState().toast(message(e), "error");
    return false;
  }
}
