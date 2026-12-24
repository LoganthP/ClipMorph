import type { Kind } from "./types";

const DAY = 86_400_000;
const startOfDay = (t: number) => new Date(t).setHours(0, 0, 0, 0);

export function timeAgo(at: number, now = Date.now()): string {
  const s = Math.round((now - at) / 1000);
  if (s < 45) return "just now";
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))} min ago`;
  if (startOfDay(at) === startOfDay(now)) return clock(at);
  return `${dayLabel(at, now)}, ${clock(at)}`;
}

export const clock = (at: number) => new Date(at).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });

export function dayLabel(at: number, now = Date.now()): string {
  const days = Math.round((startOfDay(now) - startOfDay(at)) / DAY);
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  const d = new Date(at);
  if (days > 1 && days < 7) return d.toLocaleDateString(undefined, { weekday: "long" });
  const sameYear = d.getFullYear() === new Date(now).getFullYear();
  return d.toLocaleDateString(undefined, { day: "numeric", month: "long", year: sameYear ? undefined : "numeric" });
}

export const fullDate = (at: number) => new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v < 10 ? v.toFixed(1) : Math.round(v)} ${units[i]}`;
}

export const count = (n: number) => n.toLocaleString();
export const plural = (n: number, one: string, many = `${one}s`) => `${count(n)} ${n === 1 ? one : many}`;

export const KIND_LABEL: Record<Kind, string> = {
  text: "Text", rich: "Formatted text", code: "Code", url: "Link", color: "Colour", image: "Image",
};

const LANGUAGES: Record<string, string> = {
  javascript: "JavaScript", typescript: "TypeScript", csharp: "C#", cpp: "C++", c: "C", php: "PHP", sql: "SQL",
  css: "CSS", html: "HTML", json: "JSON", yaml: "YAML", toml: "TOML", powershell: "PowerShell", dockerfile: "Dockerfile",
};
export const languageLabel = (l: string) => LANGUAGES[l] ?? l.charAt(0).toUpperCase() + l.slice(1);

export const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);
export const mod = isMac ? "⌘" : "Ctrl";
