import { attempt, useApp } from "../store";
import { plural } from "./format";
import { api } from "./ipc";
import type { ClipSummary } from "./types";

const app = () => useApp.getState();

export const copyClip = (clip: ClipSummary, how: "original" | "plainText" | "ocrText" = "original") =>
  attempt(() => api.copyClip(clip.id, how), how === "ocrText" ? "Text from the image copied" : "Copied");

export const copyValue = (text: string, label = text) => attempt(() => api.copyValue(text), `${label} copied`);

export async function setFlag(ids: number[], flag: "pinned" | "favourite", on: boolean) {
  if (await attempt(() => api.setFlag(ids, flag, on))) app().changed();
}

/** Asks first: deleted clips can't be brought back. */
export function removeClips(ids: number[]) {
  confirmation.ask({
    title: ids.length === 1 ? "Delete this clip?" : `Delete ${plural(ids.length, "clip")}?`,
    body: "This removes the content, its preview and its search entries. It can't be undone.",
    action: "Delete",
    run: async () => {
      // Close the details first, or they would ask for a clip that is already gone.
      const { activeId, set } = app();
      const wasOpen = activeId !== null && ids.includes(activeId);
      if (wasOpen) set({ activeId: null });
      if (await attempt(() => api.deleteClips(ids), ids.length === 1 ? "Clip deleted" : `${plural(ids.length, "clip")} deleted`)) {
        app().select(new Set());
        app().changed();
      } else if (wasOpen) set({ activeId });
    },
  });
}

export async function moveClips(ids: number[], collection: number | null, name: string) {
  if (await attempt(() => api.moveClips(ids, collection), collection === null ? "Removed from its collection" : `Moved to ${name}`)) app().changed();
}

export async function tagClips(ids: number[], name: string, add: boolean) {
  if (await attempt(() => api.tagClips(ids, name, add))) app().changed();
}

export interface Question { title: string; body: string; action: string; run: () => Promise<unknown> }

/** Lets any menu or shortcut open the one confirmation dialog mounted in App. */
export const confirmation = {
  listener: null as ((q: Question) => void) | null,
  ask(q: Question) {
    this.listener?.(q);
  },
};
