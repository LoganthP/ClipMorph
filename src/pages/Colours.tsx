import clsx from "clsx";
import { Palette, Search } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { ClipRow } from "../components/ClipRow";
import { SwatchCard } from "../components/Swatch";
import { Button, Empty, Input, PageHeader, Segmented } from "../components/ui";
import { copyValue } from "../lib/actions";
import { contrast, cssVariables, harmony, readableOn, type Harmony } from "../lib/color";
import { count, plural } from "../lib/format";
import { api } from "../lib/ipc";
import { timing } from "../lib/motion";
import type { ClipSummary, ColorHit } from "../lib/types";
import { message, useApp } from "../store";

const HARMONIES = [{ value: "shades", label: "Shades" }, { value: "neighbours", label: "Neighbours" }, { value: "opposite", label: "Opposite" }, { value: "triad", label: "Triad" }] as const;
const HEX = /^#[0-9A-F]{6}$/i;

function ContrastCheck({ hex }: { hex: string }) {
  const [other, setOther] = useState("#FFFFFF");
  const valid = HEX.test(other);
  const ratio = valid ? contrast(hex, other) : 0;
  const levels = [["Body text", 4.5], ["Large text and icons", 3], ["Enhanced (AAA)", 7]] as const;
  return (
    <section>
      <h2 className="font-sans text-[14px] tracking-normal mb-1.5 font-semibold">Contrast</h2>
      <div className="flex items-center gap-2">
        <input type="color" value={valid ? other : "#FFFFFF"} onChange={(e) => setOther(e.target.value.toUpperCase())} aria-label="Pick the other colour" className="size-9 shrink-0 rounded-lg border border-line bg-card p-1" />
        <Input value={other} onChange={(e) => setOther(e.target.value)} aria-label="Compare with colour" aria-invalid={!valid} className="font-mono" maxLength={7} />
        <Button small onClick={() => setOther(readableOn(hex))}>Best</Button>
      </div>
      {valid ? (
        <div className="mt-2 overflow-hidden rounded-xl border border-line">
          <div className="grid grid-cols-2 text-center">
            <div className="py-3 font-semibold" style={{ background: hex, color: other }}>Aa</div>
            <div className="py-3 font-semibold" style={{ background: other, color: hex }}>Aa</div>
          </div>
          <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 border-t border-line bg-card px-3 py-2 text-[13px]">
            <dt className="font-semibold">Ratio</dt><dd className="font-semibold tnum">{ratio.toFixed(2)} : 1</dd>
            {levels.map(([label, min]) => <div key={label} className="contents"><dt className="text-ink-2">{label}</dt><dd className={ratio >= min ? "text-accent" : "text-coral"}>{ratio >= min ? "Passes" : "Fails"}</dd></div>)}
          </dl>
        </div>
      ) : <p className="mt-1 text-[12.5px] text-coral">Enter a colour like #24372F.</p>}
    </section>
  );
}

function PaletteMaker({ hex }: { hex: string }) {
  const [kind, setKind] = useState<Harmony>("shades");
  const colors = harmony(hex, kind);
  return (
    <section>
      <div className="mb-1.5 flex items-center justify-between"><h2 className="font-sans text-[14px] tracking-normal font-semibold">Palette from this colour</h2><Button small tone="ghost" onClick={() => void copyValue(cssVariables(colors), "CSS variables")}>Copy CSS</Button></div>
      <Segmented label="Palette type" value={kind} onChange={setKind} options={HARMONIES} />
      <div className="mt-2 flex h-14 overflow-hidden rounded-xl border border-line">
        {colors.map((c, i) => (
          <motion.button key={i} type="button" initial={false} animate={{ backgroundColor: c }} transition={timing.page} onClick={() => void copyValue(c)} title={`Copy ${c}`} aria-label={`Copy ${c}`}
            className="flex-1 font-mono text-[10px] opacity-100 hover:flex-[1.4]" style={{ color: readableOn(c) }} />
        ))}
      </div>
    </section>
  );
}

function Detail({ color, onSimilar }: { color: ColorHit; onSimilar: () => void }) {
  const [clips, setClips] = useState<ClipSummary[]>([]);
  const revision = useApp((s) => s.revision);
  const { browse, open } = useApp.getState();
  useEffect(() => {
    let live = true;
    api.clipsWithColor(color.hex).then((c) => live && setClips(c)).catch(() => live && setClips([]));
    return () => { live = false; };
  }, [color.hex, revision]);
  return (
    <div className="space-y-5">
      <SwatchCard color={color} large />
      <Button className="w-full" onClick={onSimilar}>Find similar colours</Button>
      <PaletteMaker hex={color.hex} />
      <ContrastCheck hex={color.hex} />
      <section>
        <h2 className="font-sans text-[14px] tracking-normal mb-1.5 font-semibold">Where it came from</h2>
        <div className="space-y-2">{clips.slice(0, 8).map((c) => <ClipRow key={c.id} clip={c} compact onOpen={() => { browse({}); open(c.id); }} />)}</div>
      </section>
    </div>
  );
}

export default function Colours() {
  const revision = useApp((s) => s.revision);
  const [text, setText] = useState("");
  const [tolerance, setTolerance] = useState(12);
  const [source, setSource] = useState<"all" | "images">("all");
  const [hits, setHits] = useState<ColorHit[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      api.colors(text, tolerance, source === "images")
        .then((h) => { if (live) { setHits(h); setError(null); } })
        .catch((e) => live && setError(message(e)));
    }, 90);
    return () => { live = false; clearTimeout(timer); };
  }, [text, tolerance, source, revision]);
  const byColour = !!hits?.length && hits[0]!.distance !== null;
  const color = hits?.find((h) => h.hex === picked) ?? hits?.[0];
  return (
    <div className="flex h-full">
      <div className="min-w-0 flex-1 overflow-y-auto px-7 py-7">
        <PageHeader title="Colours" note="Every colour from the images, code and text you've saved.">
          <Segmented label="Colour source" value={source} onChange={setSource} options={[{ value: "all", label: "Everything" }, { value: "images", label: "From images" }]} />
        </PageHeader>
        <div className="mb-5 flex flex-wrap items-center gap-x-5 gap-y-3">
          <div className="relative min-w-64 flex-1">
            <Search size={16} className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3" />
            <Input value={text} onChange={(e) => setText(e.target.value)} aria-label="Search colours" placeholder="#69B8AE, rgb(105, 184, 174), hsl(172, 36%, 57%) or salmon" className="h-10 pl-9" spellCheck={false} />
          </div>
          <label className={clsx("flex items-center gap-2.5 text-[13px] font-semibold", !byColour && "opacity-45")}>
            Similarity
            <input type="range" min={1} max={40} value={41 - tolerance} disabled={!byColour && !!hits?.length} onChange={(e) => setTolerance(41 - Number(e.target.value))} aria-label="How similar colours must be" aria-valuetext={tolerance < 6 ? "Nearly identical" : tolerance < 16 ? "Similar" : "Loosely related"} className="w-32 accent-[var(--accent)]" />
            <span className="w-28 font-normal text-ink-2">{tolerance < 6 ? "Nearly identical" : tolerance < 16 ? "Similar" : "Loosely related"}</span>
          </label>
        </div>
        {error ? <p role="alert" className="text-coral">{error}</p> : !hits ? <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">{Array.from({ length: 8 }, (_, i) => <div key={i} className="skeleton h-30" />)}</div>
          : hits.length === 0 ? <Empty icon={<Palette size={24} />} title={text ? "No matching colours" : "No colours yet"}><p>{text ? "Lower the similarity, or try another value or name." : "Copy a colour value, some CSS or an image, and its colours appear here."}</p></Empty>
            : (
              <>
                <p className="mb-2 text-[13px] text-ink-2 tnum" aria-live="polite">{plural(hits.length, "colour")}{hits.length === 1000 && ". Search to narrow this down."}</p>
                <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">
                  <AnimatePresence initial={false}>
                    {hits.slice(0, 400).map((h) => (
                      <motion.div key={h.hex} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={timing.insert}>
                        <SwatchCard color={h} active={h.hex === color?.hex} onOpen={() => setPicked(h.hex)} note={h.distance !== null && h.distance > 0 ? `Difference ${h.distance.toFixed(1)}` : `In ${count(h.clips)} ${h.clips === 1 ? "clip" : "clips"}`} />
                      </motion.div>
                    ))}
                  </AnimatePresence>
                </div>
              </>
            )}
      </div>
      {color && <aside aria-label="Colour details" className="w-[348px] shrink-0 overflow-y-auto border-l border-line p-5"><Detail key={color.hex} color={color} onSimilar={() => setText(color.hex)} /></aside>}
    </div>
  );
}
