import { useVirtualizer } from "@tanstack/react-virtual";
import clsx from "clsx";
import { ClipboardPlus, Heart, PanelRight, Pin, SearchX, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { ClipRow } from "../components/ClipRow";
import { Filters } from "../components/Filters";
import { Inspector } from "../components/Inspector";
import { MoveMenu, TagEditor } from "../components/Organise";
import { Button, Empty, IconButton } from "../components/ui";
import { copyClip, removeClips, setFlag } from "../lib/actions";
import { count, dayLabel, plural } from "../lib/format";
import { timing } from "../lib/motion";
import { useClips } from "../lib/useClips";
import { EMPTY_QUERY, useApp } from "../store";

const MODE_NOTE = {
  all: null, words: null,
  contains: "No whole-word matches, so these contain your text inside longer words.",
  similar: "No exact matches. These are spelled similarly.",
};

function useWide(px: number) {
  const [wide, setWide] = useState(() => window.innerWidth >= px);
  useEffect(() => {
    const f = () => setWide(window.innerWidth >= px);
    window.addEventListener("resize", f);
    return () => window.removeEventListener("resize", f);
  }, [px]);
  return wide;
}

export function Clips() {
  const query = useApp((s) => s.query);
  const activeId = useApp((s) => s.activeId);
  const inspectorOpen = useApp((s) => s.inspectorOpen);
  const selected = useApp((s) => s.selected);
  const fresh = useApp((s) => s.freshId);
  const compact = useApp((s) => s.settings?.density === "compact");
  const { open, select, set, capture } = useApp.getState();
  const clips = useClips(query);
  const { need, at } = clips;
  const scroller = useRef<HTMLDivElement>(null);
  const [cursor, setCursor] = useState(-1);
  const wide = useWide(1040);
  const narrowed = JSON.stringify({ ...query, sort: "auto" }) !== JSON.stringify(EMPTY_QUERY);
  const byDay = !query.text && (query.sort === "auto" || query.sort === "newest");

  // TanStack Virtual manages its own memoisation.
  const list = useVirtualizer({
    count: clips.total,
    getScrollElement: () => scroller.current,
    estimateSize: () => (compact ? 62 : 96),
    overscan: 6,
    getItemKey: (i) => at(i)?.id ?? `pending-${i}`,
  });
  const rows = list.getVirtualItems();
  const first = rows[0]?.index ?? 0;
  const last = rows.at(-1)?.index ?? 0;
  useEffect(() => need(first, last), [need, first, last]);
  useEffect(() => { scroller.current?.scrollTo({ top: 0 }); }, [query]);

  const toggle = useCallback((id: number) => {
    const next = new Set(useApp.getState().selected);
    if (!next.delete(id)) next.add(id);
    select(next);
  }, [select]);

  const onRow = (i: number, id: number) => (e: React.MouseEvent) => {
    setCursor(i);
    if (e.shiftKey && cursor >= 0) {
      const next = new Set(selected);
      for (let k = Math.min(cursor, i); k <= Math.max(cursor, i); k++) { const c = at(k); if (c) next.add(c.id); }
      select(next);
    } else if (e.ctrlKey || e.metaKey) toggle(id);
    else open(id);
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.target !== e.currentTarget) return;
    const clip = cursor >= 0 ? at(cursor) : undefined;
    const ids = selected.size ? [...selected] : clip ? [clip.id] : [];
    const move = (to: number) => {
      const i = Math.max(0, Math.min(clips.total - 1, to));
      setCursor(i);
      list.scrollToIndex(i);
      const c = at(i);
      if (c && (activeId !== null || wide)) open(c.id);
    };
    const handled = () => e.preventDefault();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") { handled(); select(new Set(clips.loaded().map((c) => c.id))); return; }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    switch (e.key) {
      case "ArrowDown": handled(); move(cursor + 1); break;
      case "ArrowUp": handled(); move(cursor - 1); break;
      case "Home": handled(); move(0); break;
      case "End": handled(); move(clips.total - 1); break;
      case "PageDown": handled(); move(cursor + 8); break;
      case "PageUp": handled(); move(cursor - 8); break;
      case "Enter": if (clip) { handled(); void copyClip(clip); } break;
      case " ": if (clip) { handled(); toggle(clip.id); } break;
      case "p": if (clip) void setFlag(ids, "pinned", !clip.pinned); break;
      case "f": if (clip) void setFlag(ids, "favourite", !clip.favourite); break;
      case "Delete": case "Backspace": if (ids.length) { handled(); removeClips(ids); } break;
      case "Escape": if (selected.size) select(new Set()); else open(null); break;
    }
  };

  const showInspector = inspectorOpen && activeId !== null;
  const inspector = showInspector && <Inspector id={activeId} onClose={() => open(null)} />;
  const note = clips.stale ? null : MODE_NOTE[clips.mode];
  const active = cursor >= 0 ? at(cursor) : undefined;

  return (
    <div className="flex h-full">
      <div className="relative flex min-w-0 flex-1 flex-col">
        <div className="px-6 pt-5 pb-3">
          <h1 className="sr-only">Clips</h1>
          <Filters query={query} action={<Button tone="danger" className="h-10" disabled={clips.loading || clips.total === 0} onClick={() => set({ deleting: narrowed ? query : "all" })}><Trash2 size={14} />{narrowed ? "Delete these…" : "Delete all…"}</Button>} />
          <div className="mt-3 flex min-h-6 items-center justify-between text-[13px] text-ink-2">
            <span aria-live="polite">{clips.loading ? "Loading…" : <><span className="tnum">{count(clips.total)}{clips.capped && "+"}</span> {clips.total === 1 ? "clip" : "clips"}{note && <span className="ml-2 text-ink-3">{note}</span>}</>}</span>
            {activeId !== null && !inspectorOpen && wide && <Button small tone="ghost" onClick={() => set({ inspectorOpen: true })}><PanelRight size={14} />Show details</Button>}
            {showInspector && wide && <IconButton label="Hide details" onClick={() => set({ inspectorOpen: false })}><PanelRight size={15} /></IconButton>}
          </div>
        </div>
        <div ref={scroller} tabIndex={0} onKeyDown={onKey} onFocus={() => cursor < 0 && clips.total > 0 && setCursor(0)} role="group" aria-label={`Clip list${active ? `, on ${active.title}` : ""}`}
          className={clsx("group/list min-h-0 flex-1 overflow-y-auto px-6 pb-24 -outline-offset-2", clips.stale && "opacity-70")}>
          {clips.error ? <Empty icon={<SearchX size={24} />} title="Clips couldn't be loaded"><p role="alert">{clips.error}</p></Empty>
            : !clips.loading && clips.total === 0 ? (
              !narrowed ? (
                <Empty icon={<ClipboardPlus size={24} />} title="No clips yet"><p>Copy something, then press Capture.</p><Button tone="primary" className="mt-4" onClick={() => void capture()}>Capture clipboard</Button></Empty>
              ) : <Empty icon={<SearchX size={24} />} title="Nothing matches"><p>Try fewer words, or clear the filters.</p></Empty>
            ) : (
              <div className="relative" style={{ height: list.getTotalSize() }}>
                {rows.map((v) => {
                  const clip = at(v.index);
                  const day = clip && byDay ? dayLabel(clip.capturedAt) : null;
                  const before = byDay && v.index > 0 ? at(v.index - 1) : undefined;
                  const heading = day && (v.index === 0 || (before && dayLabel(before.capturedAt) !== day)) ? day : null;
                  return (
                    <div key={v.key} data-index={v.index} ref={list.measureElement} className="absolute inset-x-0 top-0 pb-2" style={{ transform: `translateY(${v.start}px)` }}>
                      {heading && <h2 className="pt-2 pb-1.5 font-sans text-[13px] font-bold tracking-normal text-ink-2">{heading}</h2>}
                      {clip ? (
                        <div className={clsx("rounded-xl", cursor === v.index && "outline-accent-fill/70 group-focus/list:outline-2 group-focus/list:outline-offset-1")}>
                          <ClipRow clip={clip} compact={compact} fresh={clip.id === fresh} active={clip.id === activeId} selected={selected.has(clip.id)} selecting={selected.size > 0}
                            onOpen={onRow(v.index, clip.id)} onToggle={() => { setCursor(v.index); toggle(clip.id); }} />
                        </div>
                      ) : <div className="skeleton" style={{ height: compact ? 54 : 88 }} />}
                    </div>
                  );
                })}
              </div>
            )}
        </div>
        <AnimatePresence>
          {selected.size > 0 && (
            <motion.div initial={{ opacity: 0, y: 16, x: "-50%" }} animate={{ opacity: 1, y: 0, x: "-50%" }} exit={{ opacity: 0, y: 12, x: "-50%" }} transition={timing.toast} role="toolbar" aria-label="Selected clips"
              className="glass absolute bottom-5 left-1/2 flex max-w-[calc(100%-2rem)] flex-wrap items-center gap-1.5 rounded-2xl border border-line px-3 py-2 shadow-up">
              <span className="px-1 font-semibold whitespace-nowrap tnum">{plural(selected.size, "clip")}</span>
              <Button small onClick={() => void setFlag([...selected], "pinned", true)}><Pin size={14} />Pin</Button>
              <Button small onClick={() => void setFlag([...selected], "favourite", true)}><Heart size={14} />Favourite</Button>
              <MoveMenu ids={[...selected]} />
              <TagEditor ids={[...selected]} />
              <Button small tone="danger" onClick={() => removeClips([...selected])}><Trash2 size={14} />Delete</Button>
              <Button small tone="ghost" onClick={() => select(new Set())}>Clear</Button>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      <AnimatePresence initial={false}>
        {inspector && (wide ? (
          <motion.aside key="side" aria-label="Clip details" initial={{ width: 0, opacity: 0 }} animate={{ width: 390, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={timing.drawer} className="shrink-0 overflow-hidden border-l border-line bg-sheet">
            <div className="h-full w-[389px]">{inspector}</div>
          </motion.aside>
        ) : (
          <motion.aside key="drawer" aria-label="Clip details" initial={{ x: "100%" }} animate={{ x: 0 }} exit={{ x: "100%" }} transition={timing.drawer} className="absolute inset-y-0 right-0 z-30 w-[min(400px,92vw)] border-l border-line bg-sheet shadow-up">{inspector}</motion.aside>
        ))}
      </AnimatePresence>
    </div>
  );
}
