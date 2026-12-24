import * as Popover from "@radix-ui/react-popover";
import clsx from "clsx";
import { Heart, Pin, Search, SlidersHorizontal, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { mod } from "../lib/format";
import { api } from "../lib/ipc";
import type { Kind, Query, Sort } from "../lib/types";
import { EMPTY_QUERY, useApp } from "../store";
import { useCollections, useTags } from "./Organise";
import { Button, Input, Select } from "./ui";

const KINDS: { label: string; kinds: Kind[] }[] = [
  { label: "All", kinds: [] }, { label: "Text", kinds: ["text", "rich"] }, { label: "Code", kinds: ["code"] },
  { label: "Images", kinds: ["image"] }, { label: "Links", kinds: ["url"] }, { label: "Colours", kinds: ["color"] },
];
const SORTS: { value: Sort; label: string }[] = [
  { value: "auto", label: "Best match" }, { value: "newest", label: "Newest first" }, { value: "oldest", label: "Oldest first" }, { value: "mostUsed", label: "Most used" },
];
const chip = (on: boolean) => clsx("inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[13px] font-semibold whitespace-nowrap transition-colors duration-120",
  on ? "border-accent-fill bg-accent-soft text-ink" : "border-line bg-card text-ink-2 hover:border-ink-3 hover:text-ink");

const toDay = (t: number | null) => {
  if (t === null) return "";
  const d = new Date(t);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const fromDay = (v: string, end: boolean) => (v ? new Date(`${v}T${end ? "23:59:59.999" : "00:00:00"}`).getTime() : null);

function MoreFilters({ query }: { query: Query }) {
  const { setQuery } = useApp.getState();
  const tags = useTags();
  const collections = useCollections();
  const [apps, setApps] = useState<string[]>([]);
  const revision = useApp((s) => s.revision);
  useEffect(() => { api.sourceApps().then(setApps).catch(() => setApps([])); }, [revision]);
  const active = (query.from !== null ? 1 : 0) + (query.to !== null ? 1 : 0) + query.tags.length + query.apps.length + (query.collectionId !== null ? 1 : 0);
  return (
    <Popover.Root>
      <Popover.Trigger className={chip(active > 0)}><SlidersHorizontal size={14} />Filters{active > 0 && ` (${active})`}</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" sideOffset={6} collisionPadding={12} className="z-[60] w-80 space-y-3 rounded-2xl border border-line bg-card p-4 shadow-up">
          <div className="grid grid-cols-2 gap-2">
            <label className="text-[13px] font-semibold">From<Input type="date" value={toDay(query.from)} max={toDay(Date.now())} onChange={(e) => setQuery({ from: fromDay(e.target.value, false) })} className="mt-1" /></label>
            <label className="text-[13px] font-semibold">To<Input type="date" value={toDay(query.to)} max={toDay(Date.now())} onChange={(e) => setQuery({ to: fromDay(e.target.value, true) })} className="mt-1" /></label>
          </div>
          <div>
            <div className="mb-1 text-[13px] font-semibold">Collection</div>
            <Select label="Collection" className="w-full" value={query.collectionId === null ? "any" : String(query.collectionId)} onChange={(v) => setQuery({ collectionId: v === "any" ? null : Number(v) })}
              options={[{ value: "any", label: "Any collection" }, ...collections.map((c) => ({ value: String(c.id), label: c.name }))]} />
          </div>
          {tags.length > 0 && (
            <div>
              <div className="mb-1 text-[13px] font-semibold">Tags</div>
              <div className="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto">
                {tags.map((t) => {
                  const on = query.tags.includes(t.name);
                  return <button key={t.id} type="button" aria-pressed={on} onClick={() => setQuery({ tags: on ? query.tags.filter((x) => x !== t.name) : [...query.tags, t.name] })} className={clsx(chip(on), "h-7")}><span className="size-2 rounded-full" style={{ background: t.color }} />{t.name}</button>;
                })}
              </div>
            </div>
          )}
          {apps.length > 0 && (
            <div>
              <div className="mb-1 text-[13px] font-semibold">Copied from</div>
              <Select label="Copied from" className="w-full" value={query.apps[0] ?? "any"} onChange={(v) => setQuery({ apps: v === "any" ? [] : [v] })} options={[{ value: "any", label: "Any app" }, ...apps.map((a) => ({ value: a, label: a }))]} />
            </div>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

export function Filters({ query, action }: { query: Query; action?: ReactNode }) {
  const { setQuery, set } = useApp.getState();
  const collections = useCollections();
  const [text, setText] = useState(query.text);
  const [external, setExternal] = useState(query.text);
  const input = useRef<HTMLInputElement>(null);
  // The palette can replace the search text while this box is mounted.
  if (external !== query.text) {
    setExternal(query.text);
    setText(query.text);
  }
  const commit = (v: string) => { setText(v); setExternal(v); setQuery({ text: v }); };
  const collection = collections.find((c) => c.id === query.collectionId);
  const filtered = JSON.stringify({ ...query, text: "", sort: "auto" }) !== JSON.stringify(EMPTY_QUERY);
  return (
    <div className="space-y-3">
      <div className="flex gap-2">
        <div className="relative flex-1">
          <Search size={16} className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3" />
          <input ref={input} type="text" value={text} aria-label="Search clips" placeholder="Search text, code, links, colours and text in images" spellCheck={false}
            onChange={(e) => commit(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") void api.rememberSearch(text).catch(() => {}); if (e.key === "Escape" && text) { e.stopPropagation(); commit(""); } }}
            onBlur={() => void api.rememberSearch(text).catch(() => {})}
            className="h-10 w-full rounded-xl border border-line bg-card pr-20 pl-9 shadow-press selectable placeholder:text-ink-3" />
          {text ? <button type="button" aria-label="Clear search" onClick={() => { commit(""); input.current?.focus(); }} className="absolute top-1/2 right-2 grid size-7 -translate-y-1/2 place-items-center rounded-md text-ink-3 hover:bg-well"><X size={15} /></button>
            : <button type="button" tabIndex={-1} onClick={() => set({ paletteOpen: true })} className="absolute top-1/2 right-3 -translate-y-1/2 font-mono text-[11px] text-ink-3">{mod} K</button>}
        </div>
        <Select label="Sort by" className="h-10 w-36" value={!text && query.sort === "newest" ? "auto" : query.sort} onChange={(sort) => setQuery({ sort })} options={text ? SORTS : SORTS.map((s) => (s.value === "auto" ? { ...s, label: "Recent" } : s)).filter((s) => s.value !== "newest")} />
        {action}
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        {KINDS.map((k) => {
          const on = k.kinds.join() === query.kinds.join();
          return <button key={k.label} type="button" aria-pressed={on} onClick={() => setQuery({ kinds: k.kinds })} className={chip(on)}>{k.label}</button>;
        })}
        <span className="mx-1 h-5 w-px bg-line" />
        <button type="button" aria-pressed={query.pinned} onClick={() => setQuery({ pinned: !query.pinned })} className={chip(query.pinned)}><Pin size={13} />Pinned</button>
        <button type="button" aria-pressed={query.favourite} onClick={() => setQuery({ favourite: !query.favourite })} className={chip(query.favourite)}><Heart size={13} />Favourites</button>
        <MoreFilters query={query} />
        {collection && <button type="button" onClick={() => setQuery({ collectionId: null })} className={chip(true)} aria-label={`Stop filtering by ${collection.name}`}><span className="size-2.5 rounded-[3px]" style={{ background: collection.color }} />{collection.name}<X size={13} /></button>}
        {query.tags.map((t) => <button key={t} type="button" onClick={() => setQuery({ tags: query.tags.filter((x) => x !== t) })} className={chip(true)} aria-label={`Stop filtering by ${t}`}>{t}<X size={13} /></button>)}
        {filtered && <Button small tone="ghost" onClick={() => setQuery({ ...EMPTY_QUERY, text, sort: query.sort })}>Clear filters</Button>}
      </div>
    </div>
  );
}
