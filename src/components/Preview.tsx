import clsx from "clsx";
import { Code2, Image as ImageIcon, Link2, Palette, Pilcrow, Type } from "lucide-react";
import { languageLabel } from "../lib/format";
import { Highlighted, Marked } from "../lib/highlight";
import type { ClipSummary, Kind } from "../lib/types";
import { Thumb } from "./Thumb";

export const KIND_ICON: Record<Kind, typeof Type> = { text: Type, rich: Pilcrow, code: Code2, url: Link2, color: Palette, image: ImageIcon };

export function splitUrl(raw: string): { host: string; rest: string } {
  try {
    const u = new URL(raw.trim().startsWith("www.") ? `https://${raw.trim()}` : raw.trim());
    if (u.protocol === "mailto:") return { host: u.pathname, rest: "Email address" };
    return { host: u.host.replace(/^www\./, ""), rest: decodeURI(u.pathname + u.search + u.hash).replace(/^\/$/, "") };
  } catch {
    return { host: raw, rest: "" };
  }
}

/** Each kind of clip looks like what it is. */
export function Preview({ clip, compact }: { clip: ClipSummary; compact?: boolean }) {
  const lines = compact ? "line-clamp-1" : "line-clamp-2";
  if (clip.kind === "image")
    return (
      <div className="flex items-center gap-3">
        <Thumb id={clip.id} alt={clip.title} className={clsx("shrink-0 rounded-lg border border-line", compact ? "h-9 w-14" : "h-18 w-28")} />
        <div className="min-w-0">
          <div className="font-semibold tnum">{clip.width} × {clip.height}</div>
          {clip.snippet ? <p className="line-clamp-2 text-[13px] text-ink-2">“<Marked text={clip.snippet} />”</p>
            : !compact && clip.colors.length > 0 && (
              <div className="mt-1.5 flex gap-1" aria-hidden="true">
                {clip.colors.map((c) => <span key={c} className="size-3.5 rounded-full ring-1 ring-ink/15" style={{ background: c }} />)}
              </div>
            )}
        </div>
      </div>
    );
  if (clip.kind === "color") {
    const hex = clip.colors[0] ?? clip.title;
    return (
      <div className="flex items-center gap-3">
        <span className={clsx("shrink-0 rounded-lg ring-1 ring-ink/15", compact ? "h-9 w-14" : "h-12 w-28")} style={{ background: hex }} />
        <div>
          <div className="font-mono text-[14px] font-semibold">{hex}</div>
          {clip.preview.trim().toUpperCase() !== hex && <div className="font-mono text-[12px] text-ink-2">{clip.preview}</div>}
        </div>
      </div>
    );
  }
  if (clip.kind === "url") {
    const { host, rest } = splitUrl(clip.preview);
    return (
      <div className="flex items-center gap-3">
        <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-accent-soft font-display text-[15px] font-bold text-accent uppercase">{host.charAt(0)}</span>
        <div className="min-w-0">
          <div className="truncate font-semibold">{host}</div>
          <div className="truncate text-[13px] text-ink-2">{clip.snippet ? <Marked text={clip.snippet} /> : rest || "Home page"}</div>
        </div>
      </div>
    );
  }
  if (clip.kind === "code") {
    const all = clip.preview.trim();
    const code = compact ? all.split("\n", 1)[0]! : all.split("\n", 3).join("\n");
    return (
      <pre className={clsx("overflow-hidden rounded-lg bg-well px-3 font-mono text-[12.5px] leading-[1.55] text-ink", compact ? "py-1 text-ellipsis" : "max-h-[74px] py-2")}>
        <code>{clip.snippet ? <Marked text={compact ? clip.snippet.replace(/\s*\n\s*/g, " ") : clip.snippet} /> : <Highlighted code={code} language={clip.language} />}</code>
      </pre>
    );
  }
  return (
    <p className={clsx("break-words", lines, clip.kind === "rich" && "font-medium")}>
      {clip.snippet ? <Marked text={clip.snippet} /> : clip.preview.trim() || "Blank text"}
    </p>
  );
}

export const kindLabel = (c: ClipSummary) => (c.kind === "code" && c.language ? languageLabel(c.language) : null);
