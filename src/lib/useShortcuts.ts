import { useEffect } from "react";
import { PAGES, useApp } from "../store";
import { api } from "./ipc";
import { isMac, mod } from "./format";

export const SHORTCUTS: [string, string][] = [
  [`${mod} K`, "Search and commands"],
  [`${mod} 1–6`, "Switch workspace"],
  [`${mod} N`, "Write a clip"],
  [`${mod} Shift V`, "Capture the clipboard now"],
  [`${mod} ,`, "Settings"],
  [`${mod} L`, "Lock vault"],
  ["↑ ↓", "Move through clips"],
  ["Enter", "Copy the highlighted clip"],
  ["Space", "Select the highlighted clip"],
  [`${mod} A`, "Select all loaded clips"],
  ["P", "Pin or unpin"],
  ["F", "Add or remove favourite"],
  ["Delete", "Delete"],
  ["Esc", "Clear selection or close"],
];

export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(isMac ? e.metaKey : e.ctrlKey) || e.altKey) return;
      const s = useApp.getState();
      const key = e.key.toLowerCase();
      const run = (f: () => void) => { e.preventDefault(); f(); };
      if (key === "k") return run(() => s.set({ paletteOpen: !s.paletteOpen }));
      // Everything else waits while a dialog is open.
      if (document.querySelector('[role="dialog"]')) return;
      if (key === "n" && !e.shiftKey) return run(() => s.set({ quickCaptureOpen: true }));
      if (key === "v" && e.shiftKey) return run(() => void s.capture());
      if (key === ",") return run(() => s.go("settings"));
      if (key === "l") return run(() => { if (s.status?.protection !== "session") void api.lock(); });
      const page = PAGES[Number(key) - 1];
      if (page) return run(() => s.go(page));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
