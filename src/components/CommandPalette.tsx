import * as Dialog from "@radix-ui/react-dialog";
import clsx from "clsx";
import { ClipboardPlus, Clock, EyeOff, Folder, Hash, Lock, Moon, PencilLine, Search, Settings2, Sun, TextSearch, type LucideIcon } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { copyClip } from "../lib/actions";
import { mod } from "../lib/format";
import { api } from "../lib/ipc";
import { timing } from "../lib/motion";
import type { ClipSummary, Suggestion } from "../lib/types";
import { attempt, EMPTY_QUERY, PAGES, useApp } from "../store";
import { KIND_ICON, Preview } from "./Preview";
import { PAGE_LABEL } from "./TopBar";
import { Kbd } from "./ui";

interface Entry { key: string; group: string; icon: LucideIcon; label: string; clip?: ClipSummary; run: () => void; alt?: () => void }

function useCommands(): Entry[] {
  const { go, set, capture, patchSettings, browse } = useApp.getState();
  const settings = useApp((s) => s.settings);
  const status = useApp((s) => s.status);
  const close = () => set({ paletteOpen: false });
  const cmd = (label: string, icon: LucideIcon, run: () => void): Entry => ({ key: label, group: "Commands", label, icon, run: () => { close(); run(); } });
  const dark = document.documentElement.dataset.theme === "dark";
  return [
    cmd("Capture clipboard now", ClipboardPlus, () => void capture()),
    cmd("Write a clip", PencilLine, () => set({ quickCaptureOpen: true })),
    cmd(settings?.privateMode ? "Turn off Private Mode" : "Turn on Private Mode", EyeOff, () => void attempt(() => api.setPrivateMode(!settings?.privateMode))),
    cmd("Show pinned clips", Hash, () => browse({ pinned: true })),
    cmd(dark ? "Use light theme" : "Use dark theme", dark ? Sun : Moon, () => void patchSettings({ theme: dark ? "light" : "dark" })),
    ...(status?.protection === "session" ? [] : [cmd("Lock vault", Lock, () => void attempt(() => api.lock()))]),
    ...[...PAGES, "settings" as const].map((p) => cmd(`Go to ${PAGE_LABEL[p]}`, p === "settings" ? Settings2 : TextSearch, () => go(p))),
  ];
}

const SUGGESTION_ICON = { recent: Clock, tag: Hash, collection: Folder, word: Search };

function Body() {
  const { set, browse, open } = useApp.getState();
  const commands = useCommands();
  const [text, setText] = useState("");
  const [found, setFound] = useState<{ text: string; clips: ClipSummary[]; total: number; suggestions: Suggestion[] }>({ text: "", clips: [], total: 0, suggestions: [] });
  const [at, setAt] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const close = () => set({ paletteOpen: false });

  useEffect(() => {
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const [page, suggestions] = await Promise.all([
          text.trim() ? api.search({ ...EMPTY_QUERY, text }, 0, 7) : Promise.resolve({ items: [], total: 0 }),
          api.suggest(text),
        ]);
        if (live) { setFound({ text, clips: page.items, total: page.total, suggestions }); setAt(0); }
      } catch {
        if (live) setFound({ text, clips: [], total: 0, suggestions: [] });
      }
    }, text ? 90 : 0);
    return () => { live = false; clearTimeout(timer); };
  }, [text]);

  const searchFor = (q: string) => { void api.rememberSearch(q).catch(() => {}); browse({ text: q }); };
  const collectionByName = async (name: string) => {
    const c = (await api.collections()).find((x) => x.name === name);
    if (c) browse({ collectionId: c.id });
  };
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const entries: Entry[] = [
    ...found.clips.map((c): Entry => ({
      key: `clip-${c.id}`, group: "Clips", icon: KIND_ICON[c.kind], label: c.title, clip: c,
      run: () => { searchFor(text); open(c.id); },
      alt: () => { close(); void copyClip(c); },
    })),
    ...(found.total > found.clips.length && found.text ? [{ key: "all", group: "Clips", icon: TextSearch, label: `Show all ${found.total.toLocaleString()} results`, run: () => searchFor(text) }] : []),
    ...found.suggestions.map((s): Entry => ({
      key: `${s.kind}-${s.value}`, group: text ? "Suggestions" : "Recent searches", icon: SUGGESTION_ICON[s.kind], label: s.value,
      run: () => s.kind === "tag" ? browse({ tags: [s.value] }) : s.kind === "collection" ? void collectionByName(s.value) : searchFor(s.value),
    })),
    ...commands.filter((c) => words.every((w) => c.label.toLowerCase().includes(w))),
  ];
  const current = Math.min(at, entries.length - 1);

  useEffect(() => {
    listRef.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [current]);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setAt((current + (e.key === "ArrowDown" ? 1 : -1) + entries.length) % Math.max(1, entries.length));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const entry = entries[current];
      if (!entry) return;
      if ((e.ctrlKey || e.metaKey) && entry.alt) entry.alt();
      else entry.run();
    }
  };

  return (
    <>
      <div className="flex items-center gap-3 border-b border-line px-4">
        <Search size={18} className="text-ink-3" />
        <input autoFocus value={text} onChange={(e) => setText(e.target.value)} onKeyDown={onKey} placeholder="Search clips, or type a command" spellCheck={false}
          role="combobox" aria-expanded="true" aria-controls="palette-list" aria-activedescendant={entries[current] ? `palette-${current}` : undefined} aria-label="Search clips and commands"
          className="h-13 flex-1 bg-transparent text-[16px] outline-none selectable placeholder:text-ink-3" />
      </div>
      <div ref={listRef} id="palette-list" role="listbox" aria-label="Results" className="max-h-[52vh] overflow-y-auto p-2">
        {entries.map((e, i) => (
          <div key={e.key}>
            {entries[i - 1]?.group !== e.group && <div className="px-2.5 pt-2 pb-1 text-[12px] font-semibold text-ink-3">{e.group}</div>}
            <div id={`palette-${i}`} role="option" aria-selected={i === current} onPointerMove={() => i !== current && setAt(i)} onClick={() => e.run()}
              className={clsx("flex items-center gap-3 rounded-lg px-2.5 py-2", i === current && "bg-accent-soft")}>
              {e.clip ? <div className="min-w-0 flex-1"><Preview clip={e.clip} compact /></div> : <><e.icon size={16} className="shrink-0 text-ink-3" /><span className="truncate">{e.label}</span></>}
            </div>
          </div>
        ))}
        {entries.length === 0 && <p className="px-3 py-8 text-center text-ink-2">Nothing matches “{text}”.</p>}
      </div>
      <div className="flex flex-wrap gap-x-4 gap-y-1 border-t border-line px-4 py-2 text-[12px] text-ink-2">
        <span><Kbd>Enter</Kbd> open</span><span><Kbd>{mod} Enter</Kbd> copy</span>
        <span className="ml-auto">Try <code className="font-mono">type:code</code>, <code className="font-mono">tag:work</code>, <code className="font-mono">after:yesterday</code></span>
      </div>
    </>
  );
}

export function CommandPalette() {
  const isOpen = useApp((s) => s.paletteOpen);
  const set = useApp((s) => s.set);
  return (
    <Dialog.Root open={isOpen} onOpenChange={(paletteOpen) => set({ paletteOpen })}>
      <AnimatePresence>
        {isOpen && (
          <Dialog.Portal forceMount>
            <Dialog.Overlay asChild forceMount>
              <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={timing.palette} className="fixed inset-0 z-50 bg-[#0e1713]/40" />
            </Dialog.Overlay>
            <Dialog.Content asChild forceMount aria-describedby={undefined}>
              <motion.div initial={{ opacity: 0, y: -8, x: "-50%" }} animate={{ opacity: 1, y: 0, x: "-50%" }} exit={{ opacity: 0, y: -6, x: "-50%" }} transition={timing.palette}
                className="glass fixed top-[11vh] left-1/2 z-50 w-[min(640px,calc(100vw-2rem))] overflow-hidden rounded-2xl border border-line shadow-up">
                <Dialog.Title className="sr-only">Search and commands</Dialog.Title>
                <Body />
              </motion.div>
            </Dialog.Content>
          </Dialog.Portal>
        )}
      </AnimatePresence>
    </Dialog.Root>
  );
}
