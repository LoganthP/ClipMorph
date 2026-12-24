import clsx from "clsx";
import { copyValue } from "../lib/actions";
import { readableOn } from "../lib/color";
import type { ColorInfo } from "../lib/types";

/** A colour with one-click copying of each notation. */
export function SwatchCard({ color, large, note, onOpen, active }: { color: ColorInfo; large?: boolean; note?: string; onOpen?: () => void; active?: boolean }) {
  const ink = readableOn(color.hex);
  return (
    <div className={clsx("overflow-hidden rounded-xl border bg-card shadow-slip", active ? "border-accent-fill ring-2 ring-accent-fill/40" : "border-line")}>
      <button type="button" onClick={onOpen ?? (() => void copyValue(color.hex))} aria-pressed={onOpen ? active : undefined}
        aria-label={onOpen ? `Show ${color.hex}, ${color.name}` : `Copy ${color.hex}`} style={{ background: color.hex, color: ink }}
        className={clsx("flex w-full flex-col items-start justify-end p-3 text-left", large ? "h-32" : "h-22")}>
        <span className={clsx("font-mono font-semibold", large ? "text-xl" : "text-[14px]")}>{color.hex}</span>
        <span className="text-[12px]">{color.name}</span>
      </button>
      <div className={clsx("flex border-t border-line font-mono text-[11.5px]", large && "flex-col text-[12.5px]")}>
        {([["HEX", color.hex], ["RGB", color.rgb], ["HSL", color.hsl]] as const).map(([k, v]) => (
          <button key={k} type="button" onClick={() => void copyValue(v)} title={`Copy ${v}`} aria-label={`Copy ${v}`}
            className={clsx("text-ink-2 hover:bg-accent-soft hover:text-ink", large ? "flex h-8 items-center gap-3 border-t border-line px-3 text-left first:border-t-0" : "h-7 flex-1 border-l border-line first:border-l-0")}>
            {large ? <><span className="w-8 text-ink-3">{k}</span>{v}</> : k}
          </button>
        ))}
      </div>
      {note && <p className="border-t border-line px-3 py-1 text-[12px] text-ink-3">{note}</p>}
    </div>
  );
}
