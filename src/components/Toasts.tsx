import clsx from "clsx";
import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { timing } from "../lib/motion";
import { useApp } from "../store";

const ICON = { ok: CircleCheck, info: Info, error: CircleAlert };

export function Toasts() {
  const toasts = useApp((s) => s.toasts);
  const dismiss = useApp((s) => s.dismiss);
  return (
    <div aria-live="polite" role="status" className="pointer-events-none fixed bottom-4 left-4 z-[95] flex w-90 max-w-[calc(100vw-2rem)] flex-col items-start gap-2">
      <AnimatePresence initial={false}>
        {toasts.map((t) => {
          const Icon = ICON[t.tone];
          return (
            <motion.div key={t.id} layout initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, x: -16 }} transition={timing.toast}
              className="pointer-events-auto flex max-w-full items-center gap-2.5 rounded-xl bg-bar py-2 pr-1.5 pl-3 text-[13.5px] text-bar-ink shadow-up">
              <Icon size={16} className={clsx("shrink-0", t.tone === "ok" ? "text-accent-fill" : "text-coral-fill")} />
              <span className="min-w-0 flex-1 break-words">{t.text}</span>
              {t.action && (
                <button type="button" onClick={() => { t.action?.run(); dismiss(t.id); }} className="rounded-md px-2 py-1 font-semibold text-coral-fill hover:bg-bar-2">{t.action.label}</button>
              )}
              <button type="button" aria-label="Dismiss" onClick={() => dismiss(t.id)} className="grid size-7 shrink-0 place-items-center rounded-md text-bar-ink-2 hover:bg-bar-2"><X size={14} /></button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
