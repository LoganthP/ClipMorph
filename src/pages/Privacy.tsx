import { Copy, Download, KeyRound, Lock, Plus, RotateCw, Trash2, Upload, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Button, IconButton, Input, Line, Modal, PageHeader, Panel, Passphrase, Select, Toggle } from "../components/ui";
import { clearTranslations } from "../components/TranslationHistory";
import { confirmation, copyValue } from "../lib/actions";
import { bytes, plural } from "../lib/format";
import { api } from "../lib/ipc";
import type { CustomRule, Protection } from "../lib/types";
import { attempt, message, useApp } from "../store";
import { RetentionLines } from "./Retention";

function Exclusions() {
  const [apps, setApps] = useState<string[]>([]);
  const [seen, setSeen] = useState<string[]>([]);
  const [name, setName] = useState("");
  const os = useApp((s) => s.boot?.capabilities.os);
  const support = useApp((s) => s.boot?.capabilities.sourceApp);
  const refresh = useCallback(() => {
    api.excludedApps().then(setApps).catch(() => {});
    api.sourceApps().then(setSeen).catch(() => {});
  }, []);
  useEffect(refresh, [refresh]);
  const change = async (app: string, excluded: boolean) => {
    if (await attempt(() => api.setExcludedApp(app, excluded))) { setName(""); refresh(); }
  };
  const example = os === "windows" ? "KeePassXC (the .exe name)" : os === "macos" ? "1Password" : "KeePassXC (the window class)";
  return (
    <Line stack title="Excluded apps" hint={support?.level === "unavailable" ? `Not possible in this session. ${support.detail}` : "Nothing copied from these apps is captured automatically."}>
      {apps.map((a) => <span key={a} className="inline-flex h-8 items-center gap-1 rounded-full border border-line bg-sheet pr-1 pl-3 text-[13px] font-semibold">{a}<button type="button" aria-label={`Stop excluding ${a}`} onClick={() => void change(a, false)} className="grid size-6 place-items-center rounded-full text-ink-3 hover:bg-well"><X size={13} /></button></span>)}
      <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); void change(name, true); }}>
        <Input list="seen-apps" value={name} onChange={(e) => setName(e.target.value)} placeholder={example} aria-label="App to exclude" className="h-8 w-60" />
        <datalist id="seen-apps">{seen.map((s) => <option key={s} value={s} />)}</datalist>
        <Button small type="submit" className="h-8" disabled={!name.trim()}><Plus size={14} />Exclude</Button>
      </form>
    </Line>
  );
}

function SensitiveRules() {
  const settings = useApp((s) => s.settings)!;
  const rules = useApp((s) => s.boot?.rules ?? []);
  const patch = useApp((s) => s.patchSettings);
  const [custom, setCustom] = useState<CustomRule[]>([]);
  const [draft, setDraft] = useState({ name: "", pattern: "" });
  const [error, setError] = useState<string | null>(null);
  const [sample, setSample] = useState("API_KEY=sk-example-secret-value");
  const [test, setTest] = useState<{ masked: string; labels: string[] } | null>(null);
  const refresh = useCallback(() => { api.customRules().then(setCustom).catch(() => {}); }, []);
  useEffect(refresh, [refresh]);
  useEffect(() => {
    let live = true;
    api.testDetection(sample).then((t) => live && setTest(t)).catch(() => live && setTest(null));
    return () => { live = false; };
  }, [sample, custom, settings.sensitiveOverrides]);
  const isOn = (id: string, fallback: boolean) => settings.sensitiveOverrides.find((o) => o[0] === id)?.[1] ?? fallback;
  const add = async () => {
    try {
      await api.saveCustomRule(null, draft.name, draft.pattern, true);
      setDraft({ name: "", pattern: "" });
      setError(null);
      refresh();
    } catch (e) { setError(message(e)); }
  };
  return (
    <>
      <Line title="Hold back things that look secret" hint="Items that match are never saved until you review them. This is a best-effort safety net: it can't recognise every secret, and it is sometimes wrong.">
        <Toggle label="Hold back things that look secret" checked={settings.protectSensitive} onChange={(on) => on ? void patch({ protectSensitive: true }) : confirmation.ask({ title: "Turn off secret protection?", body: "Passwords, keys and card numbers you copy will then be saved like any other clip, still encrypted.", action: "Turn off", run: () => patch({ protectSensitive: false }) })} />
      </Line>
      {settings.protectSensitive && (
        <>
          <div className="grid gap-x-8 border-t border-line px-5 py-2 md:grid-cols-2">
            {rules.map((r) => (
              <label key={r.id} className="flex items-center justify-between gap-3 py-2">
                <span><span className="block font-semibold">{r.label}</span><span className="block text-[12.5px] text-ink-2">{r.description}</span></span>
                <Toggle label={r.label} checked={isOn(r.id, r.onByDefault)} onChange={(on) => void patch({ sensitiveOverrides: [...settings.sensitiveOverrides.filter((o) => o[0] !== r.id), [r.id, on]] })} />
              </label>
            ))}
          </div>
          <Line stack title="Your own patterns" hint="Regular expressions, for example EMP-\d{5}">
            {custom.map((r) => (
              <div key={r.id} className="flex w-full items-center gap-3">
                <span className="w-40 truncate font-semibold">{r.name}</span><code className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-ink-2">{r.pattern}</code>
                <Toggle label={r.name} checked={r.enabled} onChange={(on) => void attempt(() => api.saveCustomRule(r.id, r.name, r.pattern, on)).then(refresh)} />
                <IconButton label={`Delete ${r.name}`} onClick={() => void attempt(() => api.deleteCustomRule(r.id)).then(refresh)}><Trash2 size={15} /></IconButton>
              </div>
            ))}
            <form className="flex w-full flex-wrap gap-2" onSubmit={(e) => { e.preventDefault(); void add(); }}>
              <Input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} aria-label="Pattern name" placeholder="Name" className="w-40" maxLength={60} />
              <Input value={draft.pattern} onChange={(e) => setDraft({ ...draft, pattern: e.target.value })} aria-label="Pattern" placeholder="Pattern" className="min-w-48 flex-1 font-mono" spellCheck={false} maxLength={500} />
              <Button type="submit" disabled={!draft.name.trim() || !draft.pattern.trim()}>Add</Button>
            </form>
            {error && <p role="alert" className="w-full text-[13px] text-coral">{error}</p>}
          </Line>
          <Line stack title="Try it" hint="This text isn't saved.">
            <Input value={sample} onChange={(e) => setSample(e.target.value)} aria-label="Text to test" className="font-mono" spellCheck={false} />
            {test && <p className="w-full text-[13px]">{test.labels.length ? <><span className="font-semibold">{test.labels.join(", ")}</span> <code className="ml-1 font-mono text-ink-2">{test.masked}</code></> : <span className="text-ink-2">Nothing found. This would be saved as it is.</span>}</p>}
          </Line>
        </>
      )}
    </>
  );
}

type VaultDialog = "protect" | "rotate" | "backup" | "restore" | null;

function VaultDialogs({ which, onClose }: { which: VaultDialog; onClose: () => void }) {
  const status = useApp((s) => s.status)!;
  const usesPass = status.protection === "passphrase";
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [again, setAgain] = useState("");
  const [to, setTo] = useState<Protection>("passphrase");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { toast, changed, refreshStatus } = useApp.getState();
  const run = async (f: () => Promise<string | null>) => {
    if ((which === "backup" || (which === "protect" && to === "passphrase")) && next !== again) return setError("The two passphrases don't match.");
    setBusy(true);
    setError(null);
    try {
      const done = await f();
      if (done) { toast(done); onClose(); }
    } catch (e) { setError(message(e)); } finally { setBusy(false); }
  };
  const go = {
    protect: () => run(async () => { await api.changeProtection(to, usesPass ? current : undefined, to === "passphrase" ? next : undefined); await refreshStatus(); return "Vault protection changed"; }),
    rotate: () => run(async () => { await api.rotateKey(usesPass ? current : undefined); return "Vault re-encrypted with a new key"; }),
    backup: () => run(async () => { const size = await api.createBackup(next); return size === null ? null : `Backup saved (${bytes(size)})`; }),
    restore: () => run(async () => { const r = await api.restoreBackup(current); if (!r) return null; changed(); return `${plural(r.added, "clip")} restored${r.alreadyPresent ? `, ${r.alreadyPresent} already here` : ""}`; }),
  };
  if (!which) return null;
  const copy = {
    protect: ["Change how the vault opens", "Save"], rotate: ["Re-encrypt with a new key", "Re-encrypt"],
    backup: ["Create an encrypted backup", busy ? "Saving…" : "Choose where to save"], restore: ["Restore a backup", busy ? "Restoring…" : "Choose backup"],
  }[which] as [string, string];
  return (
    <Modal open onClose={onClose} title={copy[0]}
      footer={<><Button onClick={onClose}>Cancel</Button><Button tone="primary" disabled={busy} onClick={() => void go[which]()}>{copy[1]}</Button></>}>
      <div className="space-y-4">
        {which === "protect" && <Select label="Protection" className="w-full" value={to} onChange={setTo} options={[{ value: "passphrase", label: usesPass ? "New passphrase" : "Passphrase" }, ...(usesPass ? [{ value: "keychain" as const, label: `Unlock with this computer (${status.keyStore})` }] : [])]} />}
        {which === "rotate" && <p className="text-ink-2">The whole vault is rewritten with a new random key. If it's interrupted, the vault still opens. Existing backups aren't affected.</p>}
        {which === "backup" && <p className="text-ink-2">The backup holds all your clips, tags and collections, encrypted with this passphrase. Without the passphrase it can't be opened.</p>}
        {which === "restore" && <p className="text-ink-2">Clips from the backup are added to this vault. Anything already here is kept and not duplicated.</p>}
        {(which === "protect" || which === "rotate") && usesPass && <Passphrase label="Current passphrase" value={current} onChange={setCurrent} autoFocus />}
        {which === "restore" && <Passphrase label="Backup passphrase" value={current} onChange={setCurrent} autoFocus />}
        {(which === "backup" || (which === "protect" && to === "passphrase")) && <><Passphrase label={which === "backup" ? "Backup passphrase" : "New passphrase"} value={next} onChange={setNext} hint="At least 10 characters" /><Passphrase label="Repeat it" value={again} onChange={setAgain} /></>}
        {error && <p role="alert" className="text-coral">{error}</p>}
      </div>
    </Modal>
  );
}

function Diagnostics() {
  const on = useApp((s) => s.settings!.diagnostics);
  const patch = useApp((s) => s.patchSettings);
  const [text, setText] = useState<string | null>(null);
  return (
    <>
      <Line title="Keep an event history" hint="Timings and event names, in memory only, until you quit. Never clip content, app names or file paths."><Toggle label="Keep an event history" checked={on} onChange={(diagnostics) => void patch({ diagnostics })} /></Line>
      <Line title="Diagnostics report" hint="For bug reports. ClipMorph has no telemetry and sends nothing by itself."><Button onClick={() => void attempt(async () => setText(await api.diagnostics()))}>Show report</Button></Line>
      <Modal open={text !== null} onClose={() => setText(null)} title="Diagnostics report" description="This is everything it contains." footer={<Button onClick={() => text && void copyValue(text, "Report")}><Copy size={14} />Copy report</Button>}>
        <pre className="overflow-auto rounded-xl border border-line bg-card p-3 font-mono text-[12px] selectable">{text}</pre>
      </Modal>
    </>
  );
}

const AUTO_LOCK = [["0", "Never"], ["5", "After 5 minutes"], ["15", "After 15 minutes"], ["60", "After 1 hour"]].map(([value, label]) => ({ value: value!, label: label! }));

export default function Privacy() {
  const status = useApp((s) => s.status)!;
  const settings = useApp((s) => s.settings)!;
  const caps = useApp((s) => s.boot?.capabilities);
  const { set, patchSettings, changed, load } = useApp.getState();
  const [dialog, setDialog] = useState<VaultDialog>(null);
  const session = status.protection === "session";
  const clear = (keep: boolean) => confirmation.ask({
    title: keep ? "Clear everything except pinned and favourites?" : "Clear all history?",
    body: "Clips, images, recognised text and search entries are deleted from the vault, and its file is compacted. This can't be undone. Backups you made aren't changed.",
    action: "Clear history",
    run: async () => { set({ activeId: null }); await attempt(async () => { const n = await api.clearHistory(keep); useApp.getState().toast(`${plural(n, "clip")} deleted`); }); changed(); },
  });
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-[860px] space-y-7 px-7 py-7">
        <PageHeader title="Privacy" note="Your clips are encrypted on this computer. There is no account, no sync and no telemetry." />
        <Panel title="Capture">
          <Line title="Save what I copy automatically" hint={caps?.monitoring.detail}>
            <Toggle label="Save what I copy automatically" checked={settings.monitoring} disabled={!settings.monitoring && (caps?.monitoring.level === "manualOnly" || caps?.monitoring.level === "unavailable")} onChange={(on) => (on ? set({ consentOpen: true }) : void patchSettings({ monitoring: false }))} />
          </Line>
          {settings.monitoring && <Line title="Pause for now" hint="Stops listening to the clipboard until you resume or restart."><Toggle label="Pause for now" checked={status.monitor === "paused"} disabled={settings.privateMode} onChange={(on) => void attempt(() => api.setPaused(on))} /></Line>}
          <Line title="Private Mode" hint="Nothing is saved, including captures you start yourself and recent searches."><Toggle label="Private Mode" checked={settings.privateMode} onChange={(on) => void attempt(() => api.setPrivateMode(on))} /></Line>
          <Line title="Remember which app it came from" hint={caps?.sourceApp.detail}><Toggle label="Remember which app it came from" checked={settings.trackSource} disabled={caps?.sourceApp.level === "unavailable"} onChange={(trackSource) => void patchSettings({ trackSource })} /></Line>
          <Exclusions />
        </Panel>
        <Panel title="Secrets"><SensitiveRules /></Panel>
        <Panel title="Vault">
          <Line title={session ? "This session only" : status.protection === "passphrase" ? "Opens with your passphrase" : "Opens with this computer"} hint={session ? "Nothing is on disk. Everything is gone when you quit. To keep clips, make a backup, restart, and restore it into a saved vault." : status.protection === "passphrase" ? "SQLCipher (AES-256) with a random key, wrapped by an Argon2id-derived key." : `SQLCipher (AES-256) with a random key kept in ${status.keyStore}.`}>
            {!session && <><Button onClick={() => void attempt(() => api.lock())}><Lock size={14} />Lock now</Button><Button onClick={() => setDialog("protect")}><KeyRound size={14} />Change…</Button></>}
          </Line>
          {!session && <Line title="Lock when idle" hint={status.protection === "keychain" ? "Hides your clips and stops capturing. Anyone using your account can unlock it again." : "Stops capturing and asks for your passphrase."}><Select label="Lock when idle" className="w-44" value={String(settings.autoLockMinutes)} onChange={(v) => void patchSettings({ autoLockMinutes: Number(v) })} options={AUTO_LOCK} /></Line>}
          {!session && <Line title="Encryption key" hint="Replace the key if you think it may have been exposed."><Button onClick={() => setDialog("rotate")}><RotateCw size={14} />Re-encrypt…</Button></Line>}
          <Line title="Encrypted backup" hint="One file you can keep anywhere."><Button onClick={() => setDialog("backup")}><Download size={14} />Back up…</Button><Button onClick={() => setDialog("restore")}><Upload size={14} />Restore…</Button></Line>
        </Panel>
        <Panel title="How long clips are kept"><RetentionLines /></Panel>
        <Panel title="Clean up" note="Deleted data is overwritten inside the vault file. SSDs and system snapshots may still hold older encrypted copies, so this isn't forensic erasure.">
          <Line title="Clear history"><Button tone="danger" onClick={() => clear(true)}>Keep pinned and favourites</Button><Button tone="danger" onClick={() => clear(false)}>Clear everything</Button></Line>
          <Line title="Translation history" hint="Saved translations stay until you delete them. Clearing clips doesn't remove them."><Button tone="danger" onClick={() => clearTranslations(() => {})}>Delete all…</Button></Line>
          <Line title="Recent searches"><Button onClick={() => void attempt(() => api.clearRecentSearches(), "Recent searches cleared")}>Clear</Button></Line>
          <Line title="Erase the vault" hint="Deletes the vault, its key and all settings, and starts over."><Button tone="danger" onClick={() => confirmation.ask({ title: "Erase the vault?", body: "Every clip, collection and setting is deleted and the key is destroyed. This can't be undone.", action: "Erase vault", run: () => attempt(() => api.eraseVault()).then(load) })}>Erase…</Button></Line>
        </Panel>
        <Panel title="Diagnostics"><Diagnostics /></Panel>
      </div>
      <VaultDialogs key={dialog} which={dialog} onClose={() => setDialog(null)} />
    </div>
  );
}
