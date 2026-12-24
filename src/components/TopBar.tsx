import * as Menu from "@radix-ui/react-dropdown-menu";
import clsx from "clsx";
import { ChevronDown, ClipboardPlus, EyeOff, Lock, Pause, PencilLine, Play, Search, Settings2, ShieldAlert } from "lucide-react";
import { motion } from "motion/react";
import { mod } from "../lib/format";
import { api } from "../lib/ipc";
import { pressable, timing } from "../lib/motion";
import type { MonitorState } from "../lib/types";
import { attempt, PAGES, useApp, type PageName } from "../store";
import { Logo } from "./Logo";
import { Tip } from "./ui";

export const PAGE_LABEL: Record<PageName, string> = {
  overview: "Overview", clips: "Clips", collections: "Collections", colours: "Colours", translate: "Translate", privacy: "Privacy", settings: "Settings",
};

export const MONITOR_LABEL: Record<MonitorState, string> = {
  off: "Not monitoring", active: "Monitoring", paused: "Paused", private: "Private Mode", unavailable: "Can't monitor",
};

const item = "flex h-8 items-center gap-2.5 rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft data-[disabled]:opacity-45";

function MonitorPill() {
  const status = useApp((s) => s.status);
  const set = useApp((s) => s.set);
  const patch = useApp((s) => s.patchSettings);
  const go = useApp((s) => s.go);
  if (!status) return null;
  const m = status.monitor;
  return (
    <Menu.Root>
      <Menu.Trigger aria-label={`Status: ${MONITOR_LABEL[m]}. Open controls`}
        className="flex h-8 items-center gap-2 rounded-full bg-bar-2 pr-2 pl-3 text-[12.5px] font-semibold text-bar-ink hover:brightness-115">
        <span className={clsx("size-2 rounded-full", m === "active" ? "bg-accent-fill" : m === "off" ? "bg-bar-ink-2/60" : "bg-coral-fill")} />
        <span className="hidden whitespace-nowrap lg:inline">{MONITOR_LABEL[m]}</span>
        <ChevronDown size={13} />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Content align="end" sideOffset={8} className="z-[70] min-w-56 rounded-xl border border-line bg-card p-1 shadow-up">
          {m === "off" || m === "unavailable" ? (
            <Menu.Item className={item} onSelect={() => set({ consentOpen: true })}><Play size={15} />Turn on monitoring…</Menu.Item>
          ) : (
            <>
              <Menu.Item className={item} disabled={m === "private"} onSelect={() => void attempt(() => api.setPaused(m !== "paused"))}>
                {m === "paused" ? <Play size={15} /> : <Pause size={15} />}{m === "paused" ? "Resume monitoring" : "Pause monitoring"}
              </Menu.Item>
              <Menu.Item className={item} onSelect={() => void patch({ monitoring: false })}><span className="grid size-[15px] place-items-center"><span className="size-2.5 rounded-[2px] bg-current" /></span>Turn off monitoring</Menu.Item>
            </>
          )}
          <Menu.CheckboxItem checked={status.privateMode} onCheckedChange={(on) => void attempt(() => api.setPrivateMode(on))} className={item}>
            <EyeOff size={15} /><span className="flex-1">Private Mode</span><Menu.ItemIndicator className="text-accent">On</Menu.ItemIndicator>
          </Menu.CheckboxItem>
          <Menu.Separator className="my-1 h-px bg-line" />
          <Menu.Item className={item} disabled={status.protection === "session"} onSelect={() => void attempt(() => api.lock())}><Lock size={15} />Lock vault</Menu.Item>
          <Menu.Item className={item} onSelect={() => go("privacy")}><ShieldAlert size={15} />Privacy Center</Menu.Item>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function TopBar() {
  const page = useApp((s) => s.page);
  const go = useApp((s) => s.go);
  const set = useApp((s) => s.set);
  const reviews = useApp((s) => s.reviews.length);
  const capture = useApp((s) => s.capture);
  return (
    <header className="on-bar flex h-13 shrink-0 items-end gap-2 bg-bar pr-3 pl-3.5 text-bar-ink">
      <button type="button" onClick={() => go("overview")} aria-label="ClipMorph, go to Overview" className="mr-3 flex h-full items-center gap-2">
        <Logo size={29} />
        <span className="hidden font-display text-[17px] font-bold tracking-tight xl:inline">ClipMorph</span>
      </button>
      <nav aria-label="Workspace" className="flex min-w-0 items-end">
        {PAGES.map((p) => (
          <button key={p} type="button" onClick={() => go(p)} aria-current={page === p ? "page" : undefined}
            className={clsx("relative h-9.5 rounded-t-[10px] px-3 text-[13.5px] font-semibold whitespace-nowrap transition-colors duration-120", page === p ? "text-ink" : "text-bar-ink-2 hover:text-bar-ink")}>
            {page === p && <motion.span layoutId="tab" transition={timing.page} className="tab-shape absolute inset-0 rounded-t-[10px] bg-sheet"><span className="absolute top-0 left-1/2 h-[3px] w-6 -translate-x-1/2 rounded-b-md bg-coral-fill" /></motion.span>}
            <span className="relative">{PAGE_LABEL[p]}</span>
          </button>
        ))}
      </nav>
      <div className="mb-2 ml-auto flex items-center gap-1.5">
        {reviews > 0 && (
          <motion.button type="button" initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} transition={timing.toast} onClick={() => set({ reviewing: true })}
            className="flex h-8 items-center gap-1.5 rounded-full bg-coral-fill px-3 text-[12.5px] font-bold whitespace-nowrap text-on-fill">
            <ShieldAlert size={14} />{reviews} to review
          </motion.button>
        )}
        <button type="button" onClick={() => set({ paletteOpen: true })} aria-label="Search and commands"
          className="flex h-8 items-center gap-2 rounded-full bg-bar-2 px-3 text-[12.5px] text-bar-ink-2 hover:text-bar-ink">
          <Search size={14} /><span className="hidden pr-6 md:inline">Search</span><kbd className="hidden font-mono text-[11px] whitespace-nowrap md:inline">{mod} K</kbd>
        </button>
        <MonitorPill />
        <Tip label={`Write or paste a clip (${mod} N)`}>
          <motion.button type="button" {...pressable} aria-label="Quick capture" onClick={() => set({ quickCaptureOpen: true })} className="grid size-8 place-items-center rounded-full bg-bar-2 text-bar-ink hover:brightness-115"><PencilLine size={15} /></motion.button>
        </Tip>
        <Tip label={`Save what's on the clipboard now (${mod} Shift V)`}>
          <motion.button type="button" {...pressable} aria-label="Capture clipboard" onClick={() => void capture()}
            className="flex h-8 items-center gap-1.5 rounded-full bg-coral-fill px-3 text-[12.5px] font-bold text-on-fill hover:brightness-105">
            <ClipboardPlus size={15} /><span className="hidden lg:inline">Capture</span>
          </motion.button>
        </Tip>
        <Tip label="Settings">
          <button type="button" aria-label="Settings" aria-current={page === "settings" ? "page" : undefined} onClick={() => go("settings")}
            className={clsx("grid size-8 place-items-center rounded-full", page === "settings" ? "bg-sheet text-ink" : "text-bar-ink-2 hover:bg-bar-2 hover:text-bar-ink")}><Settings2 size={16} /></button>
        </Tip>
      </div>
    </header>
  );
}
