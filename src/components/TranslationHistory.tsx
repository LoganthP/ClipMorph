import { ArrowRight, ClipboardCopy, History, RotateCcw, Search, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { confirmation, copyValue } from "../lib/actions";
import { fullDate, plural, timeAgo } from "../lib/format";
import { api } from "../lib/ipc";
import { languageName } from "../lib/translator";
import type { NewTranslation, Translation } from "../lib/types";
import { attempt, message, useApp } from "../store";
import { Button, Checkbox, IconButton, Input } from "./ui";

const PAGE = 30;
const name = (code: string) => (code === "auto" ? "Detected language" : languageName(code));

/** Adds a finished translation to the history, if the engine's privacy rules allow it. */
export async function keepTranslation(t: NewTranslation) {
  try {
    if ((await api.saveTranslation(t)) === "looksSecret")
      useApp.getState().toast("Not added to history: it looks like it contains a secret.", "info");
  } catch (e) {
    useApp.getState().toast(message(e), "error");
  }
}

export function clearTranslations(done: () => void) {
  confirmation.ask({
    title: "Delete the whole translation history?", body: "Every saved translation is removed from the vault. Your clips aren't affected. This can't be undone.", action: "Delete all translations",
    run: async () => {
      if (await attempt(async () => { const n = await api.clearTranslations(); useApp.getState().toast(`${plural(n, "translation")} deleted`); })) done();
    },
  });
}

/** `version` changes when there is something new to show. */
export function TranslationHistory({ version, onReuse }: { version: number; onReuse: (t: Translation) => void }) {
  const keep = useApp((s) => s.settings!.keepTranslations);
  const secretive = useApp((s) => s.settings!.privateMode);
  const { patchSettings } = useApp.getState();
  const [search, setSearch] = useState("");
  const [limit, setLimit] = useState(PAGE);
  const [page, setPage] = useState<{ items: Translation[]; total: number } | null>(null);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [round, setRound] = useState(0);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const items: Translation[] = [];
        let total = 0;
        do {
          const p = await api.translations(search, items.length, Math.min(100, limit - items.length));
          total = p.total;
          items.push(...p.items);
          if (!p.items.length) break;
        } while (items.length < Math.min(limit, total));
        if (!live) return;
        setPage({ items, total });
        setPicked((old) => new Set(items.filter((t) => old.has(t.id)).map((t) => t.id)));
        setError(null);
      } catch (e) {
        if (live) setError(message(e));
      }
    }, search ? 120 : 0);
    return () => { live = false; clearTimeout(timer); };
  }, [search, limit, version, round]);

  const refresh = useCallback(() => { setPicked(new Set()); setRound((n) => n + 1); }, []);
  const items = page?.items ?? [];
  const toggle = (id: number) => setPicked((old) => { const next = new Set(old); if (!next.delete(id)) next.add(id); return next; });
  const remove = (ids: number[]) => confirmation.ask({
    title: ids.length === 1 ? "Delete this translation?" : `Delete ${plural(ids.length, "translation")}?`, body: "It's removed from your history. This can't be undone.",
    action: ids.length === 1 ? "Delete translation" : `Delete ${ids.length}`,
    run: async () => { if (await attempt(() => api.deleteTranslations(ids), ids.length === 1 ? "Translation deleted" : `${plural(ids.length, "translation")} deleted`)) refresh(); },
  });

  return (
    <section aria-label="Translation history" className="mt-7 shrink-0 pb-4">
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <h2 className="mr-auto flex items-center gap-2 text-[17px] font-semibold"><History size={17} />History{!!page?.total && <span className="font-sans text-[13px] font-normal text-ink-3 tnum">{page.total}</span>}</h2>
        {(!!page?.total || search) && (
          <>
            <div className="relative">
              <Search size={14} className="absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-3" />
              <Input value={search} onChange={(e) => { setSearch(e.target.value); setLimit(PAGE); }} aria-label="Search translations" placeholder="Search translations" className="w-52 pl-8" spellCheck={false} />
            </div>
            <Button tone="danger" onClick={() => clearTranslations(refresh)}><Trash2 size={14} />Delete all…</Button>
          </>
        )}
      </div>
      {error ? <p role="alert" className="text-coral">{error}</p>
        : !page ? <div className="skeleton h-20" />
          : items.length === 0 ? (
            <div className="rounded-2xl border border-dashed border-line px-5 py-7 text-center text-ink-2">
              {search ? "No saved translation matches."
                : !keep ? <>New translations aren't being saved. <button type="button" className="font-semibold text-accent underline underline-offset-3" onClick={() => void patchSettings({ keepTranslations: true })}>Turn history on</button></>
                  : secretive ? "Private Mode is on, so translations aren't saved." : "Your translations are saved here, in your encrypted vault."}
            </div>
          ) : (
            <div className="overflow-hidden rounded-2xl border border-line bg-card shadow-slip">
              <div className="flex min-h-12 flex-wrap items-center gap-3 border-b border-line bg-sheet px-4 py-2">
                <Checkbox label="Select every translation shown" checked={picked.size === items.length ? true : picked.size ? "mixed" : false} onChange={() => setPicked(picked.size === items.length ? new Set() : new Set(items.map((t) => t.id)))} />
                <span className="text-[13px] text-ink-2 tnum" aria-live="polite">{picked.size ? `${picked.size} selected` : "Select all"}</span>
                {picked.size > 0 && <span className="ml-auto flex gap-2"><Button small tone="danger" onClick={() => remove([...picked])}><Trash2 size={13} />Delete selected</Button><Button small tone="ghost" onClick={() => setPicked(new Set())}><X size={13} />Clear</Button></span>}
              </div>
              <ul className="divide-y divide-line">
                {items.map((t) => (
                  <li key={t.id} className={picked.has(t.id) ? "flex items-start gap-3 bg-accent-soft px-4 py-3" : "flex items-start gap-3 px-4 py-3"}>
                    <Checkbox label={`Select “${t.source.slice(0, 40)}”`} checked={picked.has(t.id)} onChange={() => toggle(t.id)} />
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-x-1.5 text-[12px] text-ink-3"><span className="font-semibold text-ink-2">{name(t.from)}</span><ArrowRight size={12} /><span className="font-semibold text-ink-2">{name(t.to)}</span><time className="ml-1.5" dateTime={new Date(t.createdAt).toISOString()} title={fullDate(t.createdAt)}>{timeAgo(t.createdAt)}</time></div>
                      <p className="mt-1 line-clamp-2 text-[13px] break-words whitespace-pre-line text-ink-2" dir="auto">{t.source}</p>
                      <p className="mt-0.5 line-clamp-3 text-[15px] font-medium break-words whitespace-pre-line selectable" lang={t.to} dir="auto">{t.result}</p>
                    </div>
                    <div className="flex shrink-0">
                      <IconButton label="Copy translation" onClick={() => void copyValue(t.result, "Translation")}><ClipboardCopy size={16} /></IconButton>
                      <IconButton label="Open again" onClick={() => onReuse(t)}><RotateCcw size={15} /></IconButton>
                      <IconButton label="Delete translation" onClick={() => remove([t.id])}><Trash2 size={15} /></IconButton>
                    </div>
                  </li>
                ))}
              </ul>
              {page.total > items.length && <div className="border-t border-line p-2 text-center"><Button small tone="ghost" onClick={() => setLimit(limit + PAGE)}>Show more</Button></div>}
            </div>
          )}
    </section>
  );
}
