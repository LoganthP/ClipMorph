import { X } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Input, Kbd, Line, PageHeader, Panel, Passphrase, Segmented, Select, Toggle } from "../components/ui";
import { Logo } from "../components/Logo";
import { bytes } from "../lib/format";
import { api } from "../lib/ipc";
import { languageName } from "../lib/translator";
import { LANGUAGES } from "../lib/languages";
import { SHORTCUTS } from "../lib/useShortcuts";
import type { LanguagePack, PerformanceStats, Settings, SupportLevel } from "../lib/types";
import { attempt, useApp } from "../store";
import { RetentionLines } from "./Retention";

const SECTIONS = [["general", "General"], ["appearance", "Appearance"], ["clipboard", "Clipboard"], ["images", "Images and text"], ["translation", "Translation"], ["notifications", "Notifications"], ["storage", "Storage"], ["shortcuts", "Shortcuts"], ["about", "About"]] as const;
const ACCENTS = [["teal", "#69B8AE"], ["coral", "#E98F72"], ["sage", "#AFC6B2"], ["forest", "#5E8575"]] as const;
export const LEVEL: Record<SupportLevel, string> = { supported: "Supported", limited: "Supported, with limits", manualOnly: "Manual capture only", unavailable: "Not available" };

type BooleanKey = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

function Switch({ k, title, hint, disabled }: { k: BooleanKey; title: string; hint?: string; disabled?: boolean }) {
  const value = useApp((s) => s.settings![k]);
  const patch = useApp((s) => s.patchSettings);
  return <Line title={title} hint={hint}><Toggle label={title} checked={value} disabled={disabled} onChange={(on) => void patch({ [k]: on })} /></Line>;
}

/** Turns a key press into the accelerator format the OS registration expects. */
export function toAccelerator(e: Pick<KeyboardEvent, "ctrlKey" | "metaKey" | "altKey" | "shiftKey" | "code">): string | null {
  const key = /^Key[A-Z]$/.test(e.code) ? e.code.slice(3) : /^Digit\d$/.test(e.code) ? e.code.slice(5) : /^(F\d{1,2}|Space|Insert)$/.test(e.code) ? e.code : null;
  const mods = [e.ctrlKey && "Control", e.metaKey && "Super", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
  return key && (e.ctrlKey || e.metaKey || e.altKey) ? [...mods, key].join("+") : null;
}

function GlobalShortcut() {
  const value = useApp((s) => s.settings!.globalShortcut);
  const patch = useApp((s) => s.patchSettings);
  const [recording, setRecording] = useState(false);
  return (
    <Line title="Open from anywhere" hint="A system-wide shortcut that brings ClipMorph forward. Off until you choose one.">
      <button type="button" onClick={() => setRecording(true)} onBlur={() => setRecording(false)}
        onKeyDown={(e) => {
          if (!recording) return;
          e.preventDefault();
          e.stopPropagation();
          if (e.key === "Escape") return setRecording(false);
          const next = toAccelerator(e.nativeEvent);
          if (next) { setRecording(false); void patch({ globalShortcut: next }); }
        }}
        className="h-9 min-w-44 rounded-[9px] border border-line bg-card px-3 font-mono text-[12.5px] shadow-press">{recording ? "Press the keys…" : value || "Not set"}</button>
      {value && <Button small tone="ghost" onClick={() => void patch({ globalShortcut: "" })}>Remove</Button>}
    </Line>
  );
}

const BUILT_IN_TARGETS: [string, string][] = ["en", "ar", "bn", "zh", "cs", "da", "nl", "fi", "fr", "de", "el", "gu", "he", "hi", "hu", "id", "it", "ja", "kn", "ko", "ml", "mr", "nb", "fa", "pl", "pt", "ro", "ru", "es", "sv", "ta", "te", "th", "tr", "uk", "ur", "vi"].map((c) => [c, languageName(c)]);

function InstalledLanguages() {
  const [packs, setPacks] = useState<LanguagePack[]>([]);
  const refresh = () => { api.languagePacks().then(setPacks).catch(() => {}); };
  useEffect(refresh, []);
  const here = packs.filter((p) => p.installed);
  return (
    <Line stack title="Downloaded languages" hint={here.length ? "Kept on this computer. Remove any you no longer use." : "None yet. Each one is downloaded the first time you use it, about 15 to 50 MB."}>
      {here.map((p) => (
        <span key={p.from + p.to} className="inline-flex h-8 items-center gap-1 rounded-full border border-line bg-sheet pr-1 pl-3 text-[13px] font-semibold">
          {languageName(p.from)} to {languageName(p.to)}<span className="font-normal text-ink-3 tnum">{bytes(p.installedBytes)}</span>
          <button type="button" aria-label={`Remove ${languageName(p.from)} to ${languageName(p.to)}`} onClick={() => void attempt(() => api.removePack(p.from, p.to)).then(refresh)} className="grid size-6 place-items-center rounded-full text-ink-3 hover:bg-well"><X size={13} /></button>
        </span>
      ))}
    </Line>
  );
}

function Translation() {
  const s = useApp((x) => x.settings)!;
  const { patchSettings, toast } = useApp.getState();
  const [url, setUrl] = useState(s.translationUrl);
  const [key, setKey] = useState("");
  const [hasKey, setHasKey] = useState(false);
  useEffect(() => { api.hasTranslationKey().then(setHasKey).catch(() => {}); }, []);
  const saveKey = async (k?: string) => {
    if (await attempt(() => api.setTranslationKey(k), k ? "Key saved" : "Key removed")) { setKey(""); setHasKey(!!k); }
  };
  return (
    <>
      <Line title="Translator" hint={s.translationProvider === "builtin" ? "Works on this computer. No account, key or server needed, and your text is never sent." : s.translationProvider === "none" ? undefined : "For people who run their own server or have a DeepL account."}>
        <Select label="Translator" className="w-64" value={s.translationProvider} onChange={(translationProvider) => void patchSettings({ translationProvider })}
          options={[{ value: "builtin", label: "Built in (offline)" }, { value: "libretranslate", label: "My LibreTranslate server" }, ...(s.localOnly && s.translationProvider !== "deepl" ? [] : [{ value: "deepl" as const, label: "DeepL (online, needs a key)" }]), { value: "none", label: "Off" }]} />
      </Line>
      <Line title="Never send text online" hint="Blocks translation services that aren't on this computer. Turn it off to choose DeepL.">
        <Toggle label="Never send text online" checked={s.localOnly} onChange={(localOnly) => {
          const conflict = localOnly && !["none", "builtin"].includes(s.translationProvider) && !/^https?:\/\/(localhost|127\.|\[::1\])/.test(s.translationProvider === "deepl" ? "" : s.translationUrl);
          void patchSettings(conflict ? { localOnly, translationProvider: "builtin" } : { localOnly });
          if (conflict) toast("Switched to the built-in translator", "info");
        }} />
      </Line>
      {s.translationProvider !== "none" && <Switch k="keepTranslations" title="Save translation history" hint="Finished translations are kept in your encrypted vault until you delete them. Private Mode and anything that looks secret are left out." />}
      {s.translationProvider === "builtin" && <InstalledLanguages />}
      {s.translationProvider === "libretranslate" && (
        <Line stack title="Server address" hint={s.localOnly ? "“Never send text online” is on, so this must be on this computer." : "Servers on other computers must use https."}>
          <form className="flex w-full gap-2" onSubmit={(e) => { e.preventDefault(); void patchSettings({ translationUrl: url.trim() }).then((ok) => ok && toast("Address saved")); }}>
            <Input value={url} onChange={(e) => setUrl(e.target.value)} aria-label="Server address" className="font-mono" spellCheck={false} /><Button type="submit" disabled={url.trim() === s.translationUrl}>Save</Button>
          </form>
        </Line>
      )}
      {(s.translationProvider === "libretranslate" || s.translationProvider === "deepl") && (
          <Line stack title="API key" hint={`${s.translationProvider === "deepl" ? "Required. " : "Only if your server asks for one. "}Kept in your system's credential store, not in the vault or a file.`}>
            {hasKey ? <><span className="text-ink-2">A key is saved.</span><Button small onClick={() => void saveKey()}>Remove</Button></> : (
              <form className="flex w-full items-end gap-2" onSubmit={(e) => { e.preventDefault(); void saveKey(key); }}><div className="flex-1"><Passphrase label="Key" value={key} onChange={setKey} /></div><Button type="submit" disabled={!key.trim()}>Save</Button></form>
            )}
          </Line>
      )}
      {s.translationProvider !== "none" && <Line title="Translate into"><Select label="Translate into" className="w-44" value={s.translationTarget} onChange={(translationTarget) => void patchSettings({ translationTarget })} options={(s.translationProvider === "builtin" ? BUILT_IN_TARGETS : LANGUAGES).map(([value, label]) => ({ value, label }))} /></Line>}
    </>
  );
}

function About() {
  const boot = useApp((s) => s.boot);
  const [stats, setStats] = useState<PerformanceStats | null>(null);
  useEffect(() => { api.performanceStats(false).then(setStats).catch(() => {}); }, []);
  if (!boot) return null;
  const { capabilities: c, ocr } = boot;
  const rows: [string, string, string][] = [
    ["Automatic capture", LEVEL[c.monitoring.level], c.monitoring.detail],
    ["Source app", LEVEL[c.sourceApp.level], c.sourceApp.detail],
    ["Private items", LEVEL[c.concealedHint.level], c.concealedHint.detail],
    ["Text in images", ocr.available ? ocr.engine ?? "Available" : "Not available", ocr.detail],
  ];
  return (
    <>
      <div className="flex items-center gap-4 p-5"><span className="rounded-2xl bg-bar p-2"><Logo size={52} /></span><div><div className="font-display text-xl font-semibold">ClipMorph {boot.version}</div><div className="text-ink-2">Your clipboard, evolved. Open source under the MIT License.</div></div></div>
      {rows.map(([title, value, detail]) => <Line key={title} title={title} hint={detail}><span className="font-semibold">{value}</span></Line>)}
      {stats && <Line title="This run" hint="Memory is ClipMorph's own process. The system's web view uses more on top."><span className="text-right text-[13px] tnum">Ready in {stats.startupMs} ms<br />{bytes(stats.memoryBytes)} memory<br />{bytes(stats.storageBytes)} vault</span></Line>}
    </>
  );
}

export default function SettingsPage() {
  const s = useApp((x) => x.settings)!;
  const ocr = useApp((x) => x.boot?.ocr);
  const caps = useApp((x) => x.boot?.capabilities);
  const { patchSettings: patch, go } = useApp.getState();
  const tray = caps?.os === "linux" ? " On GNOME, tray icons need the AppIndicator extension." : "";
  return (
    <div className="flex h-full justify-center overflow-y-auto" id="settings-scroll">
      <nav aria-label="Settings sections" className="sticky top-0 hidden w-44 shrink-0 self-start py-24 pl-7 lg:block">
        {SECTIONS.map(([id, label]) => <button key={id} type="button" onClick={() => document.getElementById(id)?.scrollIntoView({ block: "start", behavior: s.reduceMotion ? "auto" : "smooth" })} className="block h-8 w-full rounded-lg px-2.5 text-left font-semibold text-ink-2 hover:bg-well hover:text-ink">{label}</button>)}
      </nav>
      <div className="h-fit w-full max-w-[760px] space-y-7 px-7 py-7">
        <PageHeader title="Settings"><Button onClick={() => go("privacy")}>Privacy and security…</Button></PageHeader>
        <Panel title="General" id="general">
          <Switch k="continueInTray" title="Keep running in the tray" hint={`When monitoring is on, closing the window leaves ClipMorph in the tray, always visible there. When monitoring is off, closing it quits.${tray}`} />
          <Switch k="launchAtLogin" title="Open when I sign in" hint="Starts in the tray if that's allowed above and monitoring is on. Otherwise the window opens." />
          <GlobalShortcut />
        </Panel>
        <Panel title="Appearance" id="appearance">
          <Line title="Theme"><Segmented label="Theme" value={s.theme} onChange={(theme) => void patch({ theme })} options={[{ value: "light", label: "Light" }, { value: "dark", label: "Dark" }, { value: "system", label: "System" }]} /></Line>
          <Line title="Accent colour"><div role="radiogroup" aria-label="Accent colour" className="flex gap-2.5">{ACCENTS.map(([name, hex]) => <button key={name} type="button" role="radio" aria-checked={s.accent === name} aria-label={name} onClick={() => void patch({ accent: name })} style={{ background: hex }} className={`size-8 rounded-full ring-offset-2 ring-offset-card ${s.accent === name ? "ring-2 ring-ink" : "ring-1 ring-ink/15"}`} />)}</div></Line>
          <Line title="List density"><Segmented label="List density" value={s.density} onChange={(density) => void patch({ density })} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></Line>
          <Switch k="reduceMotion" title="Reduce motion" hint="Your system's setting is always respected too." />
        </Panel>
        <Panel title="Clipboard" id="clipboard">
          <Switch k="captureRichText" title="Keep formatting" hint="Saves a cleaned copy of formatted text. Scripts, styles and remote images are removed." />
          <Switch k="captureImages" title="Capture images automatically" />
          <Line title="Largest text to save"><Select label="Largest text to save" className="w-32" value={String(s.maxTextKb)} onChange={(v) => void patch({ maxTextKb: Number(v) })} options={[["256", "256 KB"], ["1024", "1 MB"], ["4096", "4 MB"], ["16384", "16 MB"]].map(([value, label]) => ({ value: value!, label: label! }))} /></Line>
          <Line title="Largest image to save"><Select label="Largest image to save" className="w-32" value={String(s.maxImageMegapixels)} onChange={(v) => void patch({ maxImageMegapixels: Number(v) })} options={["10", "20", "40", "100"].map((value) => ({ value, label: `${value} MP` }))} /></Line>
        </Panel>
        <Panel title="Images and text" id="images">
          <Line title={ocr?.available ? `Reading text with ${ocr.engine}` : "Reading text in images isn't available"} hint={ocr?.detail}><Button small onClick={() => void attempt(async () => { const next = await api.ocrStatus(); useApp.setState((x) => ({ boot: x.boot && { ...x.boot, ocr: next } })); })}>Check again</Button></Line>
          <Switch k="ocrAutomatic" title="Read text in new images" hint="Makes images searchable by the words in them. Anything that looks secret is masked in the search index." disabled={!ocr?.available} />
          {ocr?.available && <Line title="Language of the text"><Select label="Language of the text" className="w-36" value={ocr.languages.includes(s.ocrLanguage) ? s.ocrLanguage : ocr.languages[0] ?? "eng"} onChange={(ocrLanguage) => void patch({ ocrLanguage })} options={ocr.languages.map((l) => ({ value: l, label: l }))} /></Line>}
        </Panel>
        <Panel title="Translation" id="translation"><Translation /></Panel>
        <Panel title="Notifications" id="notifications">
          <Switch k="notifySensitive" title="When something is held back" hint="Tells you a possible secret wasn't saved." />
          <Switch k="notifyCaptured" title="When a clip is saved automatically" />
          <Switch k="notifySystem" title="Also use system notifications" hint="For held-back items while ClipMorph is in the background. They never show the content." />
        </Panel>
        <Panel title="Storage" id="storage"><RetentionLines /></Panel>
        <Panel title="Shortcuts" id="shortcuts"><dl className="grid grid-cols-[auto_1fr] items-center gap-x-6 gap-y-2 p-5">{SHORTCUTS.map(([keys, what]) => <div key={what} className="contents"><dt><Kbd>{keys}</Kbd></dt><dd>{what}</dd></div>)}</dl></Panel>
        <Panel title="About" id="about"><About /></Panel>
      </div>
    </div>
  );
}
