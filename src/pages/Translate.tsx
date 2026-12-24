import { ArrowLeftRight, ClipboardCopy, FilePlus2, Languages, Send } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { keepTranslation, TranslationHistory } from "../components/TranslationHistory";
import { Button, Empty, Modal, PageHeader, Select } from "../components/ui";
import { copyValue } from "../lib/actions";
import { bytes, count } from "../lib/format";
import { api, AppError } from "../lib/ipc";
import { LANGUAGES } from "../lib/languages";
import { detect, languageName, languages, routeFor, Stopped, stopTranslator, translateHere } from "../lib/translator";
import type { LanguagePack, TranslationRequest } from "../lib/types";
import { message, useApp } from "../store";

const TARGETS = LANGUAGES.map(([value, label]) => ({ value, label }));
const SOURCES = [{ value: "auto", label: "Detect language" }, ...TARGETS];
const MAX = 20_000;

function ServerTranslate() {
  const settings = useApp((s) => s.settings)!;
  const text = useApp((s) => s.translateText);
  const { set, onOutcome } = useApp.getState();
  const [source, setSource] = useState("auto");
  const [target, setTarget] = useState(settings.translationTarget);
  const [request, setRequest] = useState<TranslationRequest | null>(null);
  const [result, setResult] = useState<{ text: string; from: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [version, setVersion] = useState(0);
  const setText = (translateText: string) => set({ translateText });

  const review = async () => {
    setError(null);
    try { setRequest(await api.prepareTranslation(text, source, target)); } catch (e) { setError(message(e)); }
  };
  const send = async () => {
    if (!request) return;
    const { ticket, text: from } = request;
    setRequest(null);
    setBusy(true);
    try { const done = await api.sendTranslation(ticket); setResult({ text: done, from }); await keepTranslation({ source: from, result: done, from: source, to: target }); setVersion((n) => n + 1); } catch (e) { setError(message(e)); } finally { setBusy(false); }
  };
  const swap = () => {
    if (source === "auto") return;
    setSource(target);
    setTarget(source);
    if (result) { setText(result.text); setResult(null); }
  };
  const save = async () => {
    if (!result) return;
    try { onOutcome(await api.captureText(result.text), true); } catch (e) { useApp.getState().toast(message(e), "error"); }
  };

  const stale = result && result.from !== text;
  return (
    <div className="flex h-full flex-col overflow-y-auto px-7 py-7">
      <PageHeader title="Translate" note="Choose Translate on any clip, or paste text here. Nothing is sent until you approve it.">
        <Select label="From" className="w-44" value={source} onChange={setSource} options={SOURCES} />
        <Button aria-label="Swap languages" onClick={swap} disabled={source === "auto"} ><ArrowLeftRight size={15} className="shrink-0" /></Button>
        <Select label="To" className="w-40" value={target} onChange={setTarget} options={TARGETS} />
      </PageHeader>
      <div className="grid shrink-0 gap-4 md:h-[46vh] md:min-h-72 md:grid-cols-2">
        <div className="flex flex-col rounded-2xl border border-line bg-card shadow-slip">
          <textarea value={text} onChange={(e) => setText(e.target.value)} aria-label="Text to translate" placeholder="Text to translate" spellCheck={false} className="min-h-44 flex-1 resize-none rounded-t-2xl bg-transparent p-4 text-[15px] selectable placeholder:text-ink-3 -outline-offset-2" />
          <div className="flex items-center justify-between border-t border-line px-4 py-2.5">
            <span className={text.length > MAX ? "text-coral tnum" : "text-ink-3 tnum"}>{count(text.length)} / {count(MAX)}</span>
            <Button tone="primary" onClick={() => void review()} disabled={busy || !text.trim()}>{busy ? "Translating…" : "Review and translate"}</Button>
          </div>
        </div>
        <div className="flex flex-col rounded-2xl border border-line bg-card shadow-slip" aria-live="polite">
          <div className="min-h-44 flex-1 overflow-y-auto p-4 text-[15px] whitespace-pre-wrap">
            {busy ? <div className="space-y-2.5"><div className="skeleton h-4 w-4/5" /><div className="skeleton h-4 w-3/5" /></div>
              : result ? <span className="selectable">{result.text}</span> : <span className="text-ink-3">The translation appears here.</span>}
          </div>
          <div className="flex min-h-14 items-center justify-between gap-2 border-t border-line px-4 py-2.5">
            <span className="text-[12.5px] text-ink-3">{stale && "The text has changed since this translation."}</span>
            {result && <span className="flex gap-2"><Button onClick={() => void save()}><FilePlus2 size={15} />Save as clip</Button><Button onClick={() => void copyValue(result.text, "Translation")}><ClipboardCopy size={15} />Copy</Button></span>}
          </div>
        </div>
      </div>
      {error && <p role="alert" className="mt-4 rounded-xl bg-coral-soft px-4 py-3">{error}</p>}
      <TranslationHistory version={version} onReuse={(h) => { setText(h.source); setSource(SOURCES.some((o) => o.value === h.from) ? h.from : "auto"); if (TARGETS.some((o) => o.value === h.to)) setTarget(h.to); setResult({ text: h.result, from: h.source }); setError(null); }} />
      <Modal open={!!request} onClose={() => setRequest(null)} title={request?.onThisComputer ? "Send this to the translator on your computer?" : `Send this text to ${request?.host}?`}
        footer={<><Button onClick={() => setRequest(null)}>Cancel</Button><Button tone="primary" onClick={() => void send()}><Send size={14} />Send and translate</Button></>}>
        {request && (
          <div className="space-y-3">
            <p className="text-ink-2">{request.onThisComputer
              ? <>It goes to {request.provider} at <span className="font-mono">{request.host}</span> and stays on this computer.</>
              : <>It leaves this computer and goes to {request.provider} at <span className="font-mono">{request.host}</span>. Their privacy policy applies.</>} Only the {count(request.characters)} characters below are sent.</p>
            <pre className="max-h-56 overflow-auto rounded-xl border border-line bg-card p-3 font-sans whitespace-pre-wrap">{request.text}</pre>
          </div>
        )}
      </Modal>
    </div>
  );
}

function BuiltInTranslate() {
  const settings = useApp((s) => s.settings)!;
  const text = useApp((s) => s.translateText);
  const progress = useApp((s) => s.packProgress);
  const { set, onOutcome, toast } = useApp.getState();
  const [packs, setPacks] = useState<LanguagePack[]>([]);
  const [source, setSource] = useState("auto");
  const [target, setTarget] = useState(settings.translationTarget);
  const [guess, setGuess] = useState<string | null>(null);
  const [result, setResult] = useState<{ text: string; from: string; to: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [stage, setStage] = useState<"idle" | "downloading" | "translating">("idle");
  const [share, setShare] = useState(0);
  const [version, setVersion] = useState(0);
  const setText = (translateText: string) => set({ translateText });
  const refresh = useCallback(() => api.languagePacks().then((p) => { setPacks(p); return p; }), []);
  useEffect(() => { refresh().catch((e) => setError(message(e))); }, [refresh]);

  const sources = languages(packs, "from");
  const targets = languages(packs, "to");
  useEffect(() => {
    if (source !== "auto" || !packs.length) return;
    let live = true;
    const timer = setTimeout(() => {
      if (!text.trim()) return setGuess(null);
      detect(text, languages(packs, "from").map((l) => l.value)).then((g) => live && setGuess(g)).catch(() => live && setGuess(null));
    }, 150);
    return () => { live = false; clearTimeout(timer); };
  }, [text, source, packs]);

  const from = source === "auto" ? guess : source;
  const route = from ? routeFor(packs, from, target) : null;
  const missing = route?.filter((p) => !p.installed) ?? [];
  const size = missing.reduce((n, p) => n + p.downloadBytes, 0);
  const busy = stage !== "idle";
  const same = from !== null && from === target;

  const run = async () => {
    if (!route) return;
    setError(null);
    try {
      if (missing.length) {
        setStage("downloading");
        for (const p of missing) await api.downloadPack(p.from, p.to);
        await refresh();
      }
      setStage("translating");
      setShare(0);
      const done = await translateHere(text, route, setShare);
      setResult({ text: done, from: text, to: target });
      await keepTranslation({ source: text, result: done, from: from!, to: target });
      setVersion((n) => n + 1);
    } catch (e) {
      if (!(e instanceof Stopped) && !(e instanceof AppError && e.code === "cancelled")) setError(message(e));
    } finally {
      setStage("idle");
      set({ packProgress: null });
    }
  };
  const cancel = () => { if (stage === "downloading") void api.cancelPackDownload(); else stopTranslator(); };
  const swap = () => {
    if (!from) return;
    setSource(target);
    setTarget(from);
    if (result) { setText(result.text); setResult(null); }
  };
  const save = async () => {
    if (!result) return;
    try { onOutcome(await api.captureText(result.text), true); } catch (e) { toast(message(e), "error"); }
  };
  const stale = result && (result.from !== text || result.to !== target);
  const percent = stage === "downloading" ? (progress ? Math.round((progress.done / progress.total) * 100) : 0) : Math.round(share * 100);
  const status = busy ? null
    : !text.trim() ? null
      : source === "auto" && !guess ? "Choose the language of this text."
        : same ? `This is already ${languageName(target)}. Choose another language.`
          : !route ? "These two languages can't be translated yet."
            : missing.length ? `Needs a one-time ${bytes(size)} download from Mozilla. Your text isn't sent.` : "Works offline.";

  return (
    <div className="flex h-full flex-col overflow-y-auto px-7 py-7">
      <PageHeader title="Translate" note="Translated on this computer. Your text never leaves it.">
        <Select label="From" className="w-52" value={source} onChange={(v) => { setSource(v); setError(null); }} options={[{ value: "auto", label: guess && text.trim() ? `Detected: ${languageName(guess)}` : "Detect language" }, ...sources]} />
        <Button aria-label="Swap languages" onClick={swap} disabled={!from || busy || same}><ArrowLeftRight size={15} className="shrink-0" /></Button>
        <Select label="To" className="w-48" value={target} onChange={(v) => { setTarget(v); setError(null); }} options={targets} />
      </PageHeader>
      <div className="grid shrink-0 gap-4 md:h-[46vh] md:min-h-72 md:grid-cols-2">
        <div className="flex flex-col rounded-2xl border border-line bg-card shadow-slip">
          <textarea value={text} onChange={(e) => setText(e.target.value)} aria-label="Text to translate" placeholder="Type or paste text, or choose Translate on any clip" spellCheck={false} className="min-h-44 flex-1 resize-none rounded-t-2xl bg-transparent p-4 text-[15px] selectable placeholder:text-ink-3 -outline-offset-2" />
          <div className="flex min-h-14 items-center justify-between gap-3 border-t border-line px-4 py-2.5">
            <span className={`text-[12.5px] ${text.length > MAX ? "text-coral" : "text-ink-2"}`} aria-live="polite">{text.length > MAX ? `Up to ${count(MAX)} characters at a time.` : status}</span>
            {busy ? <Button onClick={cancel}>Cancel</Button>
              : <Button tone="primary" onClick={() => void run()} disabled={!route || !text.trim() || text.length > MAX}>{missing.length ? "Download and translate" : "Translate"}</Button>}
          </div>
        </div>
        <div className="flex flex-col rounded-2xl border border-line bg-card shadow-slip">
          <div className="min-h-44 flex-1 overflow-y-auto p-4 text-[15px] whitespace-pre-wrap" aria-live="polite">
            {busy ? (
              <div className="flex flex-col gap-2 text-ink-2">
                <span>{stage === "downloading" ? "Downloading the language…" : "Translating…"} <span className="tnum">{percent}%</span></span>
                <div role="progressbar" aria-label={stage} aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100} className="h-1.5 overflow-hidden rounded-full bg-well"><div className="h-full rounded-full bg-accent-fill transition-[width] duration-160" style={{ width: `${percent}%` }} /></div>
              </div>
            ) : result ? <span className="selectable" lang={result.to} dir="auto">{result.text}</span> : <span className="text-ink-3">The translation appears here.</span>}
          </div>
          <div className="flex min-h-14 items-center justify-between gap-2 border-t border-line px-4 py-2.5">
            <span className="text-[12.5px] text-ink-3">{stale ? "Out of date. Translate again." : result ? "Machine translation. Check anything important." : ""}</span>
            {result && !busy && <span className="flex gap-2"><Button onClick={() => void save()}><FilePlus2 size={15} />Save as clip</Button><Button onClick={() => void copyValue(result.text, "Translation")}><ClipboardCopy size={15} />Copy</Button></span>}
          </div>
        </div>
      </div>
      {error && <p role="alert" className="mt-4 rounded-xl bg-coral-soft px-4 py-3">{error}</p>}
      <TranslationHistory version={version} onReuse={(h) => { setText(h.source); setSource(sources.some((o) => o.value === h.from) ? h.from : "auto"); if (targets.some((o) => o.value === h.to)) setTarget(h.to); setResult({ text: h.result, from: h.source, to: h.to }); setError(null); }} />
    </div>
  );
}

export default function Translate() {
  const provider = useApp((s) => s.settings!.translationProvider);
  const go = useApp((s) => s.go);
  if (provider === "none")
    return (
      <div className="h-full overflow-y-auto px-7 py-7">
        <PageHeader title="Translate" />
        <Empty icon={<Languages size={24} />} title="Translation is off">
          <p>Turn it on to translate clips on this computer, without sending them anywhere.</p>
          <Button tone="primary" className="mt-4" onClick={() => go("settings")}>Open settings</Button>
        </Empty>
      </div>
    );
  return provider === "builtin" ? <BuiltInTranslate /> : <ServerTranslate />;
}
