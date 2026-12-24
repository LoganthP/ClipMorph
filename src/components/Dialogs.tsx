import { ShieldAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { confirmation, type Question } from "../lib/actions";
import { api } from "../lib/ipc";
import { plural } from "../lib/format";
import type { ClipSummary, Query, SensitiveReview } from "../lib/types";
import { message, useApp } from "../store";
import { Button, Confirm, Modal, Toggle } from "./ui";

export function ConfirmHost() {
  const [q, setQ] = useState<Question | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    confirmation.listener = (next) => { setQ(next); setOpen(true); };
    return () => { confirmation.listener = null; };
  }, []);
  return <Confirm open={open} onClose={() => setOpen(false)} title={q?.title ?? ""} body={q?.body ?? ""} action={q?.action ?? ""} onConfirm={() => q?.run()} />;
}

export function QuickCapture() {
  const open = useApp((s) => s.quickCaptureOpen);
  const set = useApp((s) => s.set);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const close = () => set({ quickCaptureOpen: false });
  const save = async () => {
    try {
      const outcome = await api.captureText(text);
      close();
      setText("");
      setError(null);
      useApp.getState().onOutcome(outcome, true);
    } catch (e) {
      setError(message(e));
    }
  };
  return (
    <Modal open={open} onClose={close} title="Write a clip" description="Type or paste anything you want to keep."
      footer={<><Button onClick={close}>Cancel</Button><Button tone="primary" onClick={() => void save()} disabled={!text.trim()}>Save clip</Button></>}>
      <textarea value={text} onChange={(e) => setText(e.target.value)} aria-label="Clip content" autoFocus spellCheck={false}
        onKeyDown={(e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && text.trim()) void save(); }}
        className="h-44 w-full resize-y rounded-xl border border-line bg-card p-3 font-mono text-[13px] shadow-press selectable" />
      {error && <p role="alert" className="mt-2 text-coral">{error}</p>}
    </Modal>
  );
}

/** Every clip a search finds. The list is fixed before anything is deleted, so what was counted is what goes. */
async function allMatching(query: Query): Promise<ClipSummary[]> {
  const found = new Map<number, ClipSummary>();
  for (;;) {
    const page = await api.search(query, found.size, 500);
    const before = found.size;
    page.items.forEach((c) => found.set(c.id, c));
    if (found.size === before || found.size >= page.total) return [...found.values()];
  }
}

function DeleteClipsForm({ about, onClose }: { about: "all" | Query; onClose: () => void }) {
  const [keep, setKeep] = useState(true);
  const [found, setFound] = useState<ClipSummary[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (about === "all") return;
    let live = true;
    allMatching(about).then((c) => live && setFound(c)).catch((e) => live && setError(message(e)));
    return () => { live = false; };
  }, [about]);
  const ids = (found ?? []).filter((c) => !keep || !(c.pinned || c.favourite)).map((c) => c.id);
  const run = async () => {
    setBusy(true);
    const s = useApp.getState();
    try {
      s.set({ activeId: null });
      let n = 0;
      if (about === "all") n = await api.clearHistory(keep);
      else for (let i = 0; i < ids.length; i += 500) n += await api.deleteClips(ids.slice(i, i + 500));
      s.toast(`${plural(n, "clip")} deleted`);
      onClose();
    } catch (e) {
      setError(message(e));
    }
    setBusy(false);
    s.select(new Set());
    s.changed();
  };
  return (
    <>
      <p className="text-ink-2">{about === "all" ? "Clips, images, recognised text and recent searches are deleted from your vault." : "Only the clips your search and filters show are deleted."} This can't be undone. Backups you made aren't changed.</p>
      <label className="mt-4 flex items-center justify-between gap-4 rounded-xl border border-line bg-card px-4 py-3">
        <span className="font-semibold">Keep pinned and favourites</span><Toggle label="Keep pinned and favourites" checked={keep} onChange={setKeep} />
      </label>
      {error && <p role="alert" className="mt-3 text-coral">{error}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <Button onClick={onClose}>Cancel</Button>
        <Button tone="coral" disabled={busy || (about !== "all" && !ids.length)} onClick={() => void run()}>
          {busy ? "Deleting…" : about === "all" ? (keep ? "Delete all others" : "Delete every clip") : !found ? "Counting…" : ids.length ? `Delete ${plural(ids.length, "clip")}` : "Nothing to delete"}
        </Button>
      </div>
    </>
  );
}

export function DeleteClips() {
  const about = useApp((s) => s.deleting);
  const set = useApp((s) => s.set);
  const close = () => set({ deleting: null });
  return <Modal open={!!about} onClose={close} title={about === "all" ? "Delete all clips?" : "Delete these clips?"}>{about && <DeleteClipsForm about={about} onClose={close} />}</Modal>;
}

/** Turning monitoring on always passes through here, so consent is explicit every time. */
export function MonitoringConsent() {
  const open = useApp((s) => s.consentOpen);
  const caps = useApp((s) => s.boot?.capabilities);
  const { set, patchSettings } = useApp.getState();
  const close = () => set({ consentOpen: false });
  const possible = caps?.monitoring.level === "supported" || caps?.monitoring.level === "limited";
  const accept = async () => {
    if (await patchSettings({ monitoring: true })) {
      close();
      useApp.getState().toast("Monitoring is on");
    }
  };
  return (
    <Modal open={open} onClose={close} title={possible ? "Save what you copy automatically?" : "Monitoring isn't available here"}
      footer={possible
        ? <><Button onClick={close}>Not now</Button><Button tone="primary" onClick={() => void accept()}>Turn on monitoring</Button></>
        : <Button onClick={close}>Close</Button>}>
      {possible ? (
        <ul className="list-disc space-y-2 pl-5 text-ink-2">
          <li>Everything you copy in any app is saved to your encrypted vault on this computer. Nothing is uploaded.</li>
          <li>Items that look like passwords or keys are held back until you review them. Detection is a safety net, not a guarantee.</li>
          <li>Apps you exclude and items marked private by password managers are skipped.</li>
          <li>It stops when you close ClipMorph, unless you separately allow it to stay in the tray.</li>
          <li>You can pause it, or turn on Private Mode, from the top bar at any time.</li>
        </ul>
      ) : <p className="text-ink-2">{caps?.monitoring.detail}</p>}
      {caps?.monitoring.level === "limited" && <p className="mt-3 rounded-xl bg-well px-3 py-2 text-[13px]">{caps.monitoring.detail}</p>}
    </Modal>
  );
}

function Review({ review, more }: { review: SensitiveReview; more: number }) {
  const [keep, setKeep] = useState<number[]>([]);
  const [masked, setMasked] = useState(review.masked);
  const [sure, setSure] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const toggle = async (i: number) => {
    const next = keep.includes(i) ? keep.filter((k) => k !== i) : [...keep, i];
    try {
      setMasked(await api.previewMasking(review.id, next));
      setKeep(next);
      setError(null);
    } catch (e) {
      setError(message(e));
    }
  };
  const resolve = async (action: "saveMasked" | "saveOriginal" | "discard") => {
    setBusy(true);
    try {
      const outcome = await api.resolveReview(review.id, action === "saveMasked" ? { action, keep } : { action });
      const s = useApp.getState();
      const reviews = s.reviews.filter((r) => r.id !== review.id);
      s.set({ reviews, reviewing: reviews.length > 0, toasts: s.toasts.filter((t) => t.action?.label !== "Review") });
      if (outcome) s.onOutcome(outcome, true);
      else s.toast("Discarded. Nothing was saved.", "info");
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <div className="min-h-0 space-y-3">
        <pre className="max-h-56 overflow-auto rounded-xl border border-line bg-card p-3 font-mono text-[12.5px] whitespace-pre-wrap break-all">{masked}</pre>
        <fieldset>
          <legend className="mb-1 font-semibold">Mask these</legend>
          {review.findings.map((f, i) => (
            <label key={i} className="flex h-8 items-center gap-2.5">
              <input type="checkbox" checked={!keep.includes(i)} onChange={() => void toggle(i)} className="size-4 accent-[var(--accent)]" />{f.label}
            </label>
          ))}
        </fieldset>
        {keep.length > 0 && <p className="text-[13px] text-coral">Unticked items are shown above and will be saved as they are.</p>}
        <p className="text-[13px] text-ink-2">The original is only in memory and is forgotten after {Math.max(1, Math.round(review.expiresInSeconds / 60))} minutes, or when you lock or quit.{more > 0 && ` ${more} more to review after this.`}</p>
        {error && <p role="alert" className="text-coral">{error}</p>}
      </div>
      <div className="mt-4 flex flex-wrap justify-end gap-2">
        {sure ? (
          <div className="flex w-full flex-wrap items-center justify-between gap-2 rounded-xl bg-coral-soft px-3 py-2">
            <span className="text-[13px]">Save it unmasked in your encrypted vault?</span>
            <span className="flex gap-2"><Button small onClick={() => setSure(false)}>No</Button><Button small tone="coral" disabled={busy} onClick={() => void resolve("saveOriginal")}>Save original</Button></span>
          </div>
        ) : (
          <>
            <Button tone="ghost" className="mr-auto" onClick={() => setSure(true)}>Keep original…</Button>
            <Button disabled={busy} onClick={() => void resolve("discard")}>Discard</Button>
            <Button tone="primary" disabled={busy} onClick={() => void resolve("saveMasked")}>Save masked copy</Button>
          </>
        )}
      </div>
    </>
  );
}

export function ReviewDialog() {
  const reviewing = useApp((s) => s.reviewing);
  const reviews = useApp((s) => s.reviews);
  const set = useApp((s) => s.set);
  const first = reviews[0];
  useEffect(() => {
    if (!reviewing) return;
    // Items expire in the engine; don't offer one that is already gone.
    api.reviews().then((r) => useApp.getState().set({ reviews: r, reviewing: r.length > 0 })).catch(() => {});
  }, [reviewing]);
  return (
    <Modal open={reviewing && !!first} onClose={() => set({ reviewing: false })} title="This looks like a secret, so it wasn't saved"
      description={<span className="flex items-start gap-2"><ShieldAlert size={16} className="mt-0.5 shrink-0 text-coral" />Check the masked version before you save it. Detection can miss things and can be wrong.</span>}>
      {first && <Review key={first.id} review={first} more={reviews.length - 1} />}
    </Modal>
  );
}
