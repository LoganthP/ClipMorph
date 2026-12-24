import { ClipboardCopy, ExternalLink, FolderInput, Heart, Languages, Pin, Plus, ScanText, Tag as TagIcon, Trash2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { copyClip, copyValue, removeClips, setFlag, tagClips } from "../lib/actions";
import { bytes, count, fullDate, KIND_LABEL, languageLabel, plural } from "../lib/format";
import { Highlighted } from "../lib/highlight";
import { api } from "../lib/ipc";
import type { ClipDetail } from "../lib/types";
import { attempt, message, useApp } from "../store";
import { MoveMenu, TagEditor, useCollections } from "./Organise";
import { splitUrl } from "./Preview";
import { SwatchCard } from "./Swatch";
import { Thumb } from "./Thumb";
import { Button, IconButton } from "./ui";

export function useClip(id: number | null) {
  const revision = useApp((s) => s.revision);
  const [state, setState] = useState<{ id: number; clip: ClipDetail | null; error: string | null } | null>(null);
  useEffect(() => {
    // While the panel animates out its clip may already be deleted, so it keeps what it shows.
    if (id === null || useApp.getState().activeId !== id) return;
    let live = true;
    api.clip(id)
      .then((clip) => live && setState({ id, clip, error: null }))
      .catch((e) => live && setState({ id, clip: null, error: message(e) }));
    return () => { live = false; };
  }, [id, revision]);
  return state?.id === id ? state : null;
}

const FRAME_CSS = (dark: boolean) => `<style>body{margin:12px;font:14px/1.55 system-ui,sans-serif;color:${dark ? "#f1eee4" : "#24372f"};overflow-wrap:anywhere}
a{color:${dark ? "#84cec3" : "#21736a"}}pre,code{font-family:ui-monospace,monospace;font-size:12.5px}table{border-collapse:collapse}td,th{border:1px solid #8886;padding:3px 7px}
img{display:none}blockquote{margin:0;padding-left:12px;border-left:3px solid #8886}</style>`;

/** Already sanitised by the engine; the sandbox also removes scripts, forms and navigation. */
function RichFrame({ html }: { html: string }) {
  const dark = document.documentElement.dataset.theme === "dark";
  return <iframe title="Formatted text" sandbox="" srcDoc={FRAME_CSS(dark) + html} className="h-64 w-full rounded-xl border border-line bg-card" />;
}

function OcrSection({ clip }: { clip: ClipDetail }) {
  const ocr = useApp((s) => s.boot?.ocr);
  const { id, ocrState } = clip.summary;
  const changed = useApp((s) => s.changed);
  const request = async () => {
    if (await attempt(() => api.requestOcr(id))) changed();
  };
  return (
    <section>
      <div className="mb-1.5 flex items-center justify-between">
        <h3 className="font-semibold">Text in this image</h3>
        {clip.ocrText && <Button small tone="ghost" onClick={() => void copyClip(clip.summary, "ocrText")}><ClipboardCopy size={13} />Copy text</Button>}
      </div>
      {ocrState === "queued" ? (
        <div className="flex items-center justify-between rounded-xl bg-well px-3 py-2 text-ink-2">
          Reading text on this computer…
          <Button small tone="ghost" onClick={() => void attempt(() => api.cancelOcr(id)).then(changed)}>Cancel</Button>
        </div>
      ) : clip.ocrText !== null ? (
        <>
          <p className="max-h-40 overflow-y-auto rounded-xl bg-well px-3 py-2 text-[13px] whitespace-pre-wrap selectable">{clip.ocrText || "No text found."}</p>
          {clip.ocrMasked && <p className="mt-1 text-[12.5px] text-coral">Something here looked like a secret, so it is masked in search. The image itself still shows it.</p>}
        </>
      ) : !ocr?.available ? (
        <p className="text-[13px] text-ink-2">{ocr?.detail}</p>
      ) : (
        <div className="flex items-center justify-between gap-2 text-[13px] text-ink-2">
          {ocrState === "failed" ? "The text couldn't be read." : ocrState === "cancelled" ? "Reading was cancelled." : "Not read yet."}
          <Button small onClick={() => void request()}><ScanText size={14} />Read text</Button>
        </div>
      )}
    </section>
  );
}

export function Inspector({ id, onClose }: { id: number; onClose: () => void }) {
  const state = useClip(id);
  const collections = useCollections();
  const { open, set, go } = useApp.getState();
  if (!state) return <div className="space-y-3 p-5" aria-label="Loading clip"><div className="skeleton h-6 w-1/2" /><div className="skeleton h-44" /><div className="skeleton h-5 w-2/3" /></div>;
  if (!state.clip) return <div className="p-5"><p className="text-ink-2">{state.error}</p><Button className="mt-3" onClick={onClose}>Close</Button></div>;
  const { clip } = state;
  const c = clip.summary;
  const collection = collections.find((x) => x.id === c.collectionId);
  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-1 border-b border-line px-4 py-2.5">
        <h2 className="flex-1 truncate font-semibold">{c.kind === "code" && c.language ? languageLabel(c.language) : KIND_LABEL[c.kind]}</h2>
        <IconButton label={c.pinned ? "Unpin" : "Pin"} active={c.pinned} onClick={() => void setFlag([id], "pinned", !c.pinned)}><Pin size={16} fill={c.pinned ? "currentColor" : "none"} /></IconButton>
        <IconButton label={c.favourite ? "Remove from favourites" : "Add to favourites"} active={c.favourite} onClick={() => void setFlag([id], "favourite", !c.favourite)}><Heart size={16} fill={c.favourite ? "currentColor" : "none"} /></IconButton>
        <IconButton label="Delete" onClick={() => removeClips([id])}><Trash2 size={16} /></IconButton>
        <IconButton label="Close details" onClick={onClose}><X size={16} /></IconButton>
      </div>
      <div className="min-h-0 flex-1 space-y-5 overflow-y-auto p-4">
        {c.sensitivity !== "safe" && (
          <p className="rounded-xl bg-coral-soft px-3 py-2 text-[13px]">
            {c.sensitivity === "masked" ? "Secrets were masked before this was saved. The original was never stored."
              : c.sensitivity === "approved" ? "This looked like it contains a secret. You chose to keep the original."
                : "This image shows something that looks like a secret."}
          </p>
        )}
        {c.kind === "image" ? <Thumb id={id} full alt={clip.ocrText || c.title} className="max-h-80 w-full rounded-xl border border-line" />
          : c.kind === "color" && clip.palette[0] ? <SwatchCard color={clip.palette[0]} large />
            : c.kind === "url" ? (
              <div className="rounded-xl border border-line bg-card p-3.5">
                <div className="font-display text-lg font-semibold">{splitUrl(clip.body).host}</div>
                <p className="mt-0.5 font-mono text-[12.5px] break-all text-ink-2 selectable">{clip.body}</p>
              </div>
            ) : clip.html ? <RichFrame html={clip.html} />
              : (
                <pre className={`max-h-96 overflow-auto rounded-xl border border-line bg-card p-3.5 selectable ${c.kind === "code" ? "font-mono text-[12.5px] leading-[1.6]" : "font-sans whitespace-pre-wrap break-words"}`}>
                  <Highlighted code={clip.body} language={c.kind === "code" ? c.language : null} />
                </pre>
              )}
        {clip.truncated && <p className="text-[12.5px] text-ink-2">Showing the beginning. Copying uses the whole clip.</p>}

        <div className="flex flex-wrap gap-2">
          <Button tone="primary" onClick={() => void copyClip(c)}><ClipboardCopy size={15} />Copy</Button>
          {clip.html && <Button onClick={() => void copyClip(c, "plainText")}>Copy plain text</Button>}
          {c.kind === "url" && <Button onClick={() => void attempt(() => api.openLink(id))}><ExternalLink size={15} />Open in browser</Button>}
          {c.kind !== "image" && c.kind !== "color" && c.kind !== "url" && (
            <Button onClick={() => { set({ translateText: clip.body }); go("translate"); }}><Languages size={15} />Translate</Button>
          )}
        </div>

        {c.kind === "image" && <OcrSection clip={clip} />}

        {clip.palette.length > 0 && c.kind !== "color" && (
          <section>
            <h3 className="mb-1.5 font-semibold">{c.kind === "image" ? "Palette" : "Colours in this clip"}</h3>
            <div className="flex flex-wrap gap-1.5">
              {clip.palette.map((p) => (
                <button key={p.hex} type="button" onClick={() => void copyValue(p.hex)} aria-label={`Copy ${p.hex}, ${p.name}`}
                  className="flex h-8 items-center gap-2 rounded-lg border border-line bg-card pr-2.5 pl-1 font-mono text-[12px] hover:border-ink-3">
                  <span className="size-6 rounded-md ring-1 ring-ink/15" style={{ background: p.hex }} />{p.hex}
                </button>
              ))}
            </div>
          </section>
        )}

        <section>
          <h3 className="mb-1.5 font-semibold">Organise</h3>
          <div className="flex flex-wrap items-center gap-1.5">
            <MoveMenu ids={[id]} current={c.collectionId}>
              <Button small><FolderInput size={14} />{collection?.name ?? "Add to collection"}</Button>
            </MoveMenu>
            {c.tags.map((t) => (
              <span key={t.name} className="inline-flex h-7 items-center gap-1.5 rounded-full border border-line bg-card pr-1 pl-2.5 text-[12.5px]">
                <span className="size-2 rounded-full" style={{ background: t.color }} />{t.name}
                <button type="button" aria-label={`Remove tag ${t.name}`} onClick={() => void tagClips([id], t.name, false)} className="grid size-5 place-items-center rounded-full text-ink-3 hover:bg-well"><X size={12} /></button>
              </span>
            ))}
            <TagEditor ids={[id]} current={c.tags.map((t) => t.name)}>
              <Button small tone="ghost">{c.tags.length ? <Plus size={14} /> : <TagIcon size={14} />}Add tag</Button>
            </TagEditor>
          </div>
        </section>

        {clip.nearDuplicates.length > 0 && (
          <section>
            <h3 className="mb-1.5 font-semibold">Looks almost the same</h3>
            <div className="flex flex-wrap gap-2">
              {clip.nearDuplicates.map((d) => (
                <button key={d.id} type="button" onClick={() => open(d.id)} aria-label={`Open ${d.title}`} className="rounded-lg border border-line hover:border-ink-3">
                  <Thumb id={d.id} alt={d.title} className="h-14 w-20 rounded-lg" />
                </button>
              ))}
            </div>
          </section>
        )}

        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 border-t border-line pt-4 text-[13px] [&_dd]:tnum [&_dt]:text-ink-3">
          <dt>Last copied</dt><dd>{fullDate(c.capturedAt)}</dd>
          {c.createdAt !== c.capturedAt && <><dt>First copied</dt><dd>{fullDate(c.createdAt)}</dd></>}
          {c.sourceApp && <><dt>From</dt><dd>{c.sourceApp}</dd></>}
          <dt>Size</dt><dd>{bytes(c.byteLength)}{c.width ? `, ${c.width} × ${c.height}` : c.kind !== "color" ? `, ${count(clip.body.length)}${clip.truncated ? "+" : ""} characters` : ""}</dd>
          {c.useCount > 0 && <><dt>Used again</dt><dd>{plural(c.useCount, "time")}</dd></>}
        </dl>
      </div>
    </div>
  );
}
