import clsx from "clsx";
import { ArrowRight, Clock3, ExternalLink, KeyRound, LockKeyhole, ShieldAlert, ShieldCheck } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Logo } from "../components/Logo";
import { Button, Passphrase, Select, Toggle } from "../components/ui";
import { api } from "../lib/ipc";
import { timing } from "../lib/motion";
import type { Protection } from "../lib/types";
import { message, useApp } from "../store";

const RETENTION = [["30", "30 days"], ["90", "90 days"], ["365", "1 year"], ["0", "No time limit"]].map(([value, label]) => ({ value: value!, label: label! }));

const WELCOMED = "clipmorph-welcomed";
/** Only ever true before the first vault on this computer. Storage can be unavailable; the screen is then simply shown. */
const isFirstRun = () => { try { return !localStorage.getItem(WELCOMED); } catch { return true; } };

const SLIPS = [
  { from: "https://example.com/rota", to: <><ExternalLink size={16} className="text-accent" /><span className="font-semibold">example.com</span><span className="text-ink-2">Link</span></> },
  { from: "#69B8AE", to: <><span className="size-6 rounded-md bg-[#69B8AE] ring-1 ring-ink/15" /><span className="font-semibold">#69B8AE</span><span className="text-ink-2">Colour</span></> },
  { from: "API_KEY=sk-example", to: <><ShieldAlert size={16} className="text-coral" /><span className="font-semibold">Held back</span><span className="text-ink-2">Looks like a key</span></> },
];

function WelcomeStep({ done }: { done: () => void }) {
  return (
    <>
      <h1 className="text-3xl font-semibold">Welcome to ClipMorph</h1>
      <p className="mt-2 text-ink-2">Copy as you always do. ClipMorph recognises what it is and keeps it where you can find it.</p>
      <div aria-hidden="true" className="mt-6 space-y-2.5">
        {SLIPS.map((s, i) => (
          <motion.div key={s.from} initial={{ opacity: 0, y: -26, rotate: i % 2 ? 1.6 : -1.6 }} animate={{ opacity: 1, y: 0, rotate: 0 }} transition={{ delay: 0.15 + i * 0.14, duration: 0.38, ease: [0.2, 0.8, 0.2, 1] }}
            className="relative h-13 overflow-hidden rounded-xl border border-line bg-card shadow-slip">
            <motion.span initial={{ opacity: 1 }} animate={{ opacity: 0, y: -8 }} transition={{ delay: 1 + i * 0.28, duration: 0.2 }} className="absolute inset-0 flex items-center px-4 font-mono text-[13px] text-ink-2">{s.from}</motion.span>
            <motion.span initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 1.12 + i * 0.28, duration: 0.26 }} className="absolute inset-0 flex items-center gap-2.5 px-4">{s.to}</motion.span>
          </motion.div>
        ))}
      </div>
      <p className="mt-6 text-ink-2">Two short questions, then you're in. Nothing is saved until you say so.</p>
      <Button tone="primary" className="mt-4 h-11 px-5 text-[15px]" onClick={done}>Get started<ArrowRight size={16} /></Button>
    </>
  );
}

function VaultStep({ done }: { done: () => void }) {
  const keyStore = useApp((s) => s.status?.keyStore ?? "credential store");
  const [store, setStore] = useState<{ ok: boolean; error: string | null } | null>(null);
  const [choice, setChoice] = useState<Protection | null>(null);
  const [pass, setPass] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.keyStoreCheck().then(() => setStore({ ok: true, error: null })).catch((e) => setStore({ ok: false, error: message(e) }));
  }, []);
  const picked = choice ?? (store ? (store.ok ? "keychain" : "passphrase") : null);
  const create = async () => {
    if (!picked) return;
    if (picked === "passphrase" && pass !== again) return setError("The two passphrases don't match.");
    setBusy(true);
    setError(null);
    try {
      await api.createVault(picked, picked === "passphrase" ? pass : undefined);
      done();
    } catch (e) {
      setError(message(e));
      setBusy(false);
    }
  };
  const options: [Protection, typeof KeyRound, string, string][] = [
    ["keychain", ShieldCheck, "Unlock with this computer", store?.ok === false ? (store.error ?? "") : `A random key is kept in ${keyStore}. Opens when you sign in.`],
    ["passphrase", KeyRound, "Use a passphrase", "You type it each time ClipMorph starts. It can't be recovered if you forget it."],
    ["session", Clock3, "This session only", "Nothing is written to disk. Everything is gone when you quit."],
  ];
  return (
    <>
      <h1 className="text-2xl font-semibold">Choose how your vault opens</h1>
      <p className="mt-1.5 text-ink-2">Everything you save is encrypted on this computer. There is no unencrypted option.</p>
      <div role="radiogroup" aria-label="Vault protection" className="mt-5 space-y-2">
        {options.map(([value, Icon, title, text]) => (
          <button key={value} type="button" role="radio" aria-checked={picked === value} disabled={value === "keychain" && store?.ok !== true} onClick={() => { setChoice(value); setError(null); }}
            className={clsx("flex w-full items-start gap-3 rounded-xl border bg-card p-3.5 text-left shadow-slip disabled:opacity-60", picked === value ? "border-accent-fill ring-2 ring-accent-fill/35" : "border-line hover:border-ink-3")}>
            <Icon size={19} className="mt-0.5 shrink-0 text-accent" />
            <span><span className="block font-semibold">{title}</span><span className="block text-[13px] text-ink-2">{text}</span></span>
          </button>
        ))}
      </div>
      {picked === "passphrase" && (
        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <Passphrase label="Passphrase" value={pass} onChange={setPass} hint="At least 10 characters" />
          <Passphrase label="Repeat it" value={again} onChange={setAgain} />
        </div>
      )}
      {error && <p role="alert" className="mt-3 text-coral">{error}</p>}
      <div className="mt-6 flex justify-end"><Button tone="primary" onClick={() => void create()} disabled={busy || !picked || (picked === "passphrase" && !pass)}>{busy ? "Creating…" : "Create vault"}<ArrowRight size={15} /></Button></div>
    </>
  );
}

function CaptureStep() {
  const caps = useApp((s) => s.boot?.capabilities);
  const { patchSettings } = useApp.getState();
  const possible = caps?.monitoring.level === "supported" || caps?.monitoring.level === "limited";
  const [monitoring, setMonitoring] = useState(false);
  const [source, setSource] = useState(false);
  const [days, setDays] = useState("90");
  const finish = () => void patchSettings({ onboarded: true, monitoring, trackSource: source, retentionDays: Number(days) });
  return (
    <>
      <h1 className="text-2xl font-semibold">What should ClipMorph save?</h1>
      <p className="mt-1.5 text-ink-2">You can change all of this later in Privacy and Settings.</p>
      <div className="mt-5 divide-y divide-line rounded-xl border border-line bg-card shadow-slip">
        <div className="flex items-center justify-between gap-4 p-3.5">
          <div><div className="font-semibold">Save what I copy automatically</div>
            <div className="text-[13px] text-ink-2">{possible ? "Off unless you turn it on. Otherwise, press Capture to save. " : ""}{caps?.monitoring.level !== "supported" && caps?.monitoring.detail}</div></div>
          <Toggle label="Save what I copy automatically" checked={monitoring} onChange={setMonitoring} disabled={!possible} />
        </div>
        <div className="flex items-center justify-between gap-4 p-3.5">
          <div><div className="font-semibold">Remember which app it came from</div><div className="text-[13px] text-ink-2">{caps?.sourceApp.detail}</div></div>
          <Toggle label="Remember which app it came from" checked={source} onChange={setSource} disabled={caps?.sourceApp.level === "unavailable"} />
        </div>
        <div className="flex items-center justify-between gap-4 p-3.5">
          <div><div className="font-semibold">Delete old clips after</div><div className="text-[13px] text-ink-2">Pinned, favourite and collected clips are kept.</div></div>
          <Select label="Delete old clips after" value={days} onChange={setDays} options={RETENTION} />
        </div>
      </div>
      <div className="mt-4 flex items-start gap-2.5 text-[13px] text-ink-2"><LockKeyhole size={16} className="mt-0.5 shrink-0 text-coral" />Things that look like passwords, keys or card numbers are never saved without asking you. No detector catches everything, so use Private Mode for sensitive work.</div>
      <div className="mt-6 flex justify-end"><Button tone="primary" onClick={finish}>Open ClipMorph<ArrowRight size={15} /></Button></div>
    </>
  );
}

export function Onboarding() {
  const vault = useApp((s) => s.status?.vault);
  const load = useApp((s) => s.load);
  const [welcome, setWelcome] = useState(isFirstRun);
  const step = vault !== "uninitialised" ? "capture" : welcome ? "welcome" : "vault";
  const start = () => {
    try { localStorage.setItem(WELCOMED, "1"); } catch { /* shown again next time, which is harmless */ }
    setWelcome(false);
  };
  return (
    <main className="grid h-full overflow-y-auto bg-bar text-bar-ink lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
      <div className="flex flex-col justify-center gap-5 p-8 lg:p-14">
        <Logo size={92} />
        <p className="font-display text-[34px] leading-[1.08] font-semibold tracking-tight">Your clipboard,<br />evolved.</p>
        <p className="max-w-sm text-bar-ink-2">Copy something and it's usually gone with the next copy. ClipMorph keeps your text, code, images, colours and links together, so you can find them again.</p>
      </div>
      <div className="flex items-center bg-sheet p-8 text-ink lg:rounded-l-3xl lg:p-14">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={step} initial={{ opacity: 0, x: 12 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -12 }} transition={timing.page} className="mx-auto w-full max-w-xl">
            {step === "welcome" ? <WelcomeStep done={start} /> : step === "vault" ? <VaultStep done={() => void load()} /> : <CaptureStep />}
          </motion.div>
        </AnimatePresence>
      </div>
    </main>
  );
}
