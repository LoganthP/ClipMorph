import { useEffect } from "react";
import { useApp } from "../store";

const KEY = "clipmorph-appearance";

/** Applies theme, accent and motion preferences. Only the look is remembered outside the vault, so
 *  the lock screen can match; nothing personal is in it. */
export function useAppearance() {
  const settings = useApp((s) => s.settings);
  const unlocked = useApp((s) => s.status?.vault === "unlocked");
  useEffect(() => {
    let look = { theme: "system", accent: "teal", reduceMotion: false };
    if (unlocked && settings) {
      look = { theme: settings.theme, accent: settings.accent, reduceMotion: settings.reduceMotion };
      try { localStorage.setItem(KEY, JSON.stringify(look)); } catch { /* storage may be unavailable */ }
    } else {
      try { look = { ...look, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") }; } catch { /* keep defaults */ }
    }
    const root = document.documentElement;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const theme = look.theme === "system" ? (media.matches ? "dark" : "light") : look.theme;
      if (root.dataset.theme && root.dataset.theme !== theme) {
        root.dataset.fading = "";
        setTimeout(() => delete root.dataset.fading, 240);
      }
      root.dataset.theme = theme;
      root.dataset.accent = look.accent;
      root.toggleAttribute("data-reduce-motion", look.reduceMotion);
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings, unlocked]);
}
