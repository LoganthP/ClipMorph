import * as Menu from "@radix-ui/react-context-menu";
import clsx from "clsx";
import { Check, ClipboardCopy, EyeOff, Heart, Pin, ShieldAlert, ShieldCheck } from "lucide-react";
import { motion } from "motion/react";
import { memo, type ReactNode } from "react";
import { copyClip, removeClips, setFlag } from "../lib/actions";
import { bytes, fullDate, KIND_LABEL, languageLabel, timeAgo } from "../lib/format";
import { timing } from "../lib/motion";
import type { ClipSummary } from "../lib/types";
import { useApp } from "../store";
import { KIND_ICON, Preview } from "./Preview";
import { IconButton } from "./ui";

const item = "flex h-8 items-center justify-between gap-6 rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft";

export function ClipMenu({ clip, children }: { clip: ClipSummary; children: ReactNode }) {
  const go = useApp((s) => s.go);
  const set = useApp((s) => s.set);
  return (
    <Menu.Root>
      <Menu.Trigger asChild>{children}</Menu.Trigger>
      <Menu.Portal>
        <Menu.Content className="z-[70] min-w-52 rounded-xl border border-line bg-card p-1 shadow-up">
          <Menu.Item className={item} onSelect={() => void copyClip(clip)}>Copy</Menu.Item>
          {clip.hasHtml && <Menu.Item className={item} onSelect={() => void copyClip(clip, "plainText")}>Copy without formatting</Menu.Item>}
          <Menu.Item className={item} onSelect={() => void setFlag([clip.id], "pinned", !clip.pinned)}>{clip.pinned ? "Unpin" : "Pin"}</Menu.Item>
          <Menu.Item className={item} onSelect={() => void setFlag([clip.id], "favourite", !clip.favourite)}>{clip.favourite ? "Remove from favourites" : "Add to favourites"}</Menu.Item>
          {clip.kind !== "image" && clip.kind !== "color" && (
            <Menu.Item className={item} onSelect={() => { set({ translateText: clip.preview, activeId: clip.id }); go("translate"); }}>Translate…</Menu.Item>
          )}
          <Menu.Separator className="my-1 h-px bg-line" />
          <Menu.Item className={clsx(item, "text-coral")} onSelect={() => removeClips([clip.id])}>Delete…</Menu.Item>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}

const SENSITIVITY = {
  masked: { icon: ShieldCheck, text: "Saved with secrets masked" },
  approved: { icon: ShieldAlert, text: "Contains something that looked like a secret; you chose to keep it" },
  flagged: { icon: EyeOff, text: "This image shows something that looks like a secret" },
};

export const ClipRow = memo(function ClipRow({ clip, active, selected, selecting, onOpen, onToggle, compact, fresh }: {
  clip: ClipSummary; active?: boolean; selected?: boolean; selecting?: boolean; compact?: boolean; fresh?: boolean;
  onOpen: (e: React.MouseEvent) => void; onToggle?: () => void;
}) {
  const Icon = KIND_ICON[clip.kind];
  const flag = clip.sensitivity === "safe" ? null : SENSITIVITY[clip.sensitivity];
  return (
    <ClipMenu clip={clip}>
      <motion.div initial={fresh ? { opacity: 0, y: -8 } : false} animate={{ opacity: 1, y: 0 }} transition={timing.insert}
        className={clsx("group relative flex items-start gap-3 rounded-xl border bg-card pr-2.5 pl-3 shadow-slip transition-[border-color,background] duration-120",
          compact ? "py-2" : "py-3", selected ? "border-accent-fill bg-accent-soft" : active ? "border-accent-fill" : "border-line hover:border-ink-3/60")}>
        {/* The whole slip is one target; buttons sit above it. */}
        <button type="button" onClick={onOpen} onDoubleClick={() => void copyClip(clip)} tabIndex={-1}
          aria-label={`${KIND_LABEL[clip.kind]}: ${clip.title}`} className="absolute inset-0 rounded-xl" />
        {onToggle ? (
          <button type="button" role="checkbox" aria-checked={!!selected} aria-label={`Select ${clip.title}`} onClick={onToggle} tabIndex={-1}
            className={clsx("relative mt-0.5 grid size-6 shrink-0 place-items-center rounded-md border",
              selected ? "border-accent-fill bg-accent-fill text-on-fill" : clsx("border-transparent text-ink-3 hover:border-ink-3", selecting && "border-line"))}>
            {selected ? <Check size={14} strokeWidth={3} /> : selecting ? null : <Icon size={15} />}
          </button>
        ) : <Icon size={15} className="mt-1 shrink-0 text-ink-3" aria-hidden="true" />}
        <div className="pointer-events-none relative min-w-0 flex-1">
          <Preview clip={clip} compact={compact} />
          <div className={clsx("flex flex-wrap items-center gap-x-2.5 gap-y-1 text-[12px] text-ink-3", compact ? "mt-0.5" : "mt-1.5")}>
            {clip.kind === "code" && clip.language && <span className="font-mono text-ink-2">{languageLabel(clip.language)}</span>}
            <time dateTime={new Date(clip.capturedAt).toISOString()} title={fullDate(clip.capturedAt)} className="tnum">{timeAgo(clip.capturedAt)}</time>
            {clip.sourceApp && <span>{clip.sourceApp}</span>}
            {!compact && clip.byteLength > 2048 && <span className="tnum">{bytes(clip.byteLength)}</span>}
            {clip.copyCount > 1 && <span className="tnum">copied {clip.copyCount} times</span>}
            {clip.ocrState === "queued" && <span>reading text…</span>}
            {flag && <span title={flag.text} className="inline-flex items-center gap-1 text-coral"><flag.icon size={12} />{clip.sensitivity === "masked" ? "Masked" : "Sensitive"}</span>}
            {clip.tags.map((t) => (
              <span key={t.name} className="inline-flex items-center gap-1 text-ink-2"><span className="size-2 rounded-full" style={{ background: t.color }} />{t.name}</span>
            ))}
          </div>
        </div>
        <div className="relative flex shrink-0 items-center">
          <div className={clsx("flex", !clip.pinned && "opacity-0 group-focus-within:opacity-100 group-hover:opacity-100")}>
            <IconButton label={clip.pinned ? "Unpin" : "Pin"} active={clip.pinned} tabIndex={-1} onClick={() => void setFlag([clip.id], "pinned", !clip.pinned)}><Pin size={15} fill={clip.pinned ? "currentColor" : "none"} /></IconButton>
          </div>
          <div className={clsx("flex", !clip.favourite && "opacity-0 group-focus-within:opacity-100 group-hover:opacity-100")}>
            <IconButton label={clip.favourite ? "Remove from favourites" : "Add to favourites"} active={clip.favourite} tabIndex={-1} onClick={() => void setFlag([clip.id], "favourite", !clip.favourite)}><Heart size={15} fill={clip.favourite ? "currentColor" : "none"} /></IconButton>
          </div>
          <IconButton label="Copy" tabIndex={-1} onClick={() => void copyClip(clip)}><ClipboardCopy size={16} /></IconButton>
        </div>
      </motion.div>
    </ClipMenu>
  );
});
