import { ArrowRight, ClipboardPlus, EyeOff, History, PencilLine, Pin, Play, Search, Trash2 } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { ClipRow } from "../components/ClipRow";
import { MONITOR_LABEL } from "../components/TopBar";
import { Button, Empty, Kbd, Toggle } from "../components/ui";
import { bytes, count, mod, plural } from "../lib/format";
import { api } from "../lib/ipc";
import type { ClipSummary, MonitorState, Overview as Data, Query } from "../lib/types";
import { attempt, message, useApp } from "../store";

const MONITOR_TEXT: Record<MonitorState, string> = {
  off: "Clips are saved only when you press Capture.",
  active: "New copies are saved to your encrypted vault.",
  paused: "Nothing is captured until you resume.",
  private: "Nothing is saved, not even with Capture.",
  unavailable: "Use Capture while ClipMorph is open.",
};

function StatusCard({ data }: { data: Data }) {
  const status = useApp((s) => s.status);
  const settings = useApp((s) => s.settings);
  const lastSkipped = useApp((s) => s.lastSkipped);
  const { set, go } = useApp.getState();
  if (!status || !settings) return null;
  const m = status.monitor;
  return (
    <section aria-label="Monitoring and privacy" className="rounded-2xl bg-bar p-5 text-bar-ink shadow-slip">
      <div className="flex items-center gap-2.5">
        <span className={`size-2.5 rounded-full ${m === "active" ? "bg-accent-fill" : m === "off" ? "bg-bar-ink-2/60" : "bg-coral-fill"}`} />
        <h2 className="text-[17px] font-semibold">{MONITOR_LABEL[m]}</h2>
      </div>
      <p className="mt-1 text-bar-ink-2">{MONITOR_TEXT[m]}</p>
      <div className="mt-4 flex flex-wrap gap-2">
        {m === "off" && <Button tone="coral" onClick={() => set({ consentOpen: true })}><Play size={14} />Turn on monitoring…</Button>}
        {(m === "active" || m === "paused") && <Button tone="coral" onClick={() => void attempt(() => api.setPaused(m === "active"))}>{m === "active" ? "Pause" : "Resume"}</Button>}
      </div>
      <label className="mt-4 flex items-center justify-between border-t border-bar-2 pt-3.5">
        <span className="flex items-center gap-2 font-semibold"><EyeOff size={15} />Private Mode</span>
        <Toggle label="Private Mode" checked={status.privateMode} onChange={(on) => void attempt(() => api.setPrivateMode(on))} />
      </label>
      <dl className="mt-3.5 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 border-t border-bar-2 pt-3.5 text-[13px] [&_dd]:text-right [&_dt]:text-bar-ink-2">
        <dt>Vault</dt><dd>{status.protection === "session" ? "This session only" : status.protection === "passphrase" ? "Encrypted, passphrase" : `Encrypted, ${status.keyStore}`}</dd>
        <dt>Storage</dt><dd className="tnum">{bytes(data.storageBytes)}</dd>
        <dt>Kept for</dt><dd>{settings.retentionDays ? plural(settings.retentionDays, "day") : "No time limit"}</dd>
        {status.ocrPending > 0 && <><dt>Reading images</dt><dd className="tnum">{count(status.ocrPending)} left</dd></>}
      </dl>
      {lastSkipped && <p className="mt-3 rounded-lg bg-bar-2 px-3 py-2 text-[12.5px]">Last skipped: {lastSkipped}</p>}
      <button type="button" onClick={() => go("privacy")} className="on-bar mt-3.5 inline-flex items-center gap-1 text-[13px] font-semibold text-coral-fill hover:underline">Privacy Center <ArrowRight size={14} /></button>
    </section>
  );
}

function Counts({ data }: { data: Data }) {
  const { browse, go } = useApp.getState();
  const items: [string, number, () => void][] = [
    ["Text", data.text, () => browse({ kinds: ["text", "rich"] })],
    ["Code", data.code, () => browse({ kinds: ["code"] })],
    ["Images", data.images, () => browse({ kinds: ["image"] })],
    ["Links", data.urls, () => browse({ kinds: ["url"] })],
    ["Colours", data.colors, () => go("colours")],
    ["Pinned", data.pinned, () => browse({ pinned: true })],
  ];
  return (
    <div className="flex flex-wrap items-baseline gap-x-7 gap-y-2">
      <button type="button" onClick={() => browse({})} className="text-left hover:text-accent">
        <span className="font-display text-[44px] leading-none font-semibold tnum">{count(data.total)}</span>
        <span className="ml-2 text-ink-2">{data.total === 1 ? "clip" : "clips"}</span>
      </button>
      {items.map(([label, n, run]) => (
        <button key={label} type="button" onClick={run} className="group text-left">
          <span className="font-display text-xl font-semibold tnum group-hover:text-accent">{count(n)}</span>
          <span className="ml-1.5 text-[13px] text-ink-2 underline-offset-3 group-hover:underline">{label}</span>
        </button>
      ))}
    </div>
  );
}

function Shelf({ title, icon, clips, all }: { title: string; icon?: ReactNode; clips: ClipSummary[]; all?: Partial<Query> }) {
  const { browse, open } = useApp.getState();
  const fresh = useApp((s) => s.freshId);
  if (!clips.length) return null;
  return (
    <section aria-label={title}>
      <div className="mb-2 flex items-center justify-between">
        <h2 className="flex items-center gap-2 text-[17px] font-semibold">{icon}{title}</h2>
        {all && <Button small tone="ghost" onClick={() => browse(all)}>See all</Button>}
      </div>
      <div className="flex flex-col gap-2">
        {clips.map((c) => <ClipRow key={c.id} clip={c} compact fresh={c.id === fresh} onOpen={() => { browse(all ?? {}); open(c.id); }} />)}
      </div>
    </section>
  );
}

export function Overview() {
  const revision = useApp((s) => s.revision);
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { set, capture } = useApp.getState();
  useEffect(() => {
    let live = true;
    api.overview().then((d) => { if (live) { setData(d); setError(null); } }).catch((e) => live && setError(message(e)));
    return () => { live = false; };
  }, [revision]);

  if (error) return <Empty icon={<Search />} title="The overview couldn't be loaded"><p role="alert">{error}</p></Empty>;
  if (!data) return <div className="space-y-4 p-7" aria-label="Loading"><div className="skeleton h-12 w-72" /><div className="skeleton h-64" /></div>;
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto grid max-w-[1180px] gap-7 px-7 py-7 lg:grid-cols-[minmax(0,1fr)_320px]">
        <div className="min-w-0 space-y-7">
          <h1 className="sr-only">Overview</h1>
          {data.total > 0 && <div className="flex items-start justify-between gap-6"><Counts data={data} /><Button tone="danger" onClick={() => set({ deleting: "all" })}><Trash2 size={14} />Delete all…</Button></div>}
          <button type="button" onClick={() => set({ paletteOpen: true })} className="flex h-12 w-full items-center gap-3 rounded-xl border border-line bg-card px-4 text-left text-ink-3 shadow-press hover:border-ink-3">
            <Search size={18} /><span className="flex-1">Find anything you've copied</span><Kbd>{mod} K</Kbd>
          </button>
          {data.total === 0 ? (
            <div className="rounded-2xl border border-dashed border-line">
              <Empty icon={<ClipboardPlus size={24} />} title="Your vault is empty">
                <p>Copy something anywhere on your computer, then save it here.</p>
                <div className="mt-4 flex flex-wrap justify-center gap-2">
                  <Button tone="primary" onClick={() => void capture()}><ClipboardPlus size={15} />Capture clipboard</Button>
                  <Button onClick={() => set({ quickCaptureOpen: true })}><PencilLine size={15} />Write a clip</Button>
                </div>
              </Empty>
            </div>
          ) : <Shelf title="Recent" clips={data.recent} all={{}} />}
        </div>
        <div className="min-w-0 space-y-7">
          <StatusCard data={data} />
          <Shelf title="Pinned" icon={<Pin size={15} />} clips={data.pinnedClips} all={{ pinned: true }} />
          <Shelf title="Used most" icon={<History size={15} />} clips={data.frequent} all={{ sort: "mostUsed" }} />
        </div>
      </div>
    </div>
  );
}
