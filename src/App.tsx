import * as Tooltip from "@radix-ui/react-tooltip";
import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { lazy, Suspense, useEffect, useRef } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { ConfirmHost, DeleteClips, MonitoringConsent, QuickCapture, ReviewDialog } from "./components/Dialogs";
import { Toasts } from "./components/Toasts";
import { TopBar } from "./components/TopBar";
import { Button } from "./components/ui";
import { Logo } from "./components/Logo";
import { api, onEngineEvent } from "./lib/ipc";
import { timing } from "./lib/motion";
import { useAppearance } from "./lib/useAppearance";
import { useShortcuts } from "./lib/useShortcuts";
import { Overview } from "./pages/Overview";
import { Clips } from "./pages/Clips";
import { Onboarding } from "./pages/Onboarding";
import { Unlock } from "./pages/Unlock";
import { attempt, useApp, type PageName } from "./store";

const Collections = lazy(() => import("./pages/Collections"));
const Colours = lazy(() => import("./pages/Colours"));
const Translate = lazy(() => import("./pages/Translate"));
const Privacy = lazy(() => import("./pages/Privacy"));
const SettingsPage = lazy(() => import("./pages/Settings"));

const VIEW: Record<PageName, React.ComponentType> = {
  overview: Overview, clips: Clips, collections: Collections, colours: Colours, translate: Translate, privacy: Privacy, settings: SettingsPage,
};

/** Locks after a period without any input, if the user asked for that. */
function useAutoLock() {
  const minutes = useApp((s) => s.settings?.autoLockMinutes ?? 0);
  const enabled = useApp((s) => s.status?.vault === "unlocked" && s.status.protection !== "session");
  const last = useRef(0);
  useEffect(() => {
    if (!minutes || !enabled) return;
    const touch = () => { last.current = Date.now(); };
    touch();
    const events = ["pointermove", "pointerdown", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, touch, { passive: true }));
    const timer = setInterval(() => {
      if (Date.now() - last.current > minutes * 60_000) void attempt(() => api.lock());
    }, 10_000);
    return () => {
      clearInterval(timer);
      events.forEach((e) => window.removeEventListener(e, touch));
    };
  }, [minutes, enabled]);
}

function Workspace() {
  const page = useApp((s) => s.page);
  const View = VIEW[page];
  useShortcuts();
  useAutoLock();
  return (
    <div className="flex h-full flex-col">
      <TopBar />
      <main className="relative min-h-0 flex-1 overflow-hidden rounded-t-2xl bg-sheet">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={page} className="h-full" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, transition: { duration: 0.08 } }} transition={timing.page}>
            <Suspense fallback={<div className="p-7"><div className="skeleton h-9 w-56" /></div>}><View /></Suspense>
          </motion.div>
        </AnimatePresence>
      </main>
      <CommandPalette />
      <QuickCapture />
      <DeleteClips />
      <MonitoringConsent />
      <ReviewDialog />
      <ConfirmHost />
    </div>
  );
}

function Splash({ error, retry }: { error: string | null; retry: () => void }) {
  return (
    <div className="grid h-full place-items-center bg-bar text-bar-ink">
      <div className="flex max-w-sm flex-col items-center gap-4 text-center">
        <Logo size={72} />
        {error && <><p role="alert">{error}</p><Button tone="coral" onClick={retry}>Try again</Button></>}
      </div>
    </div>
  );
}

export function App() {
  const status = useApp((s) => s.status);
  const settings = useApp((s) => s.settings);
  const bootError = useApp((s) => s.bootError);
  const load = useApp((s) => s.load);
  useAppearance();
  useEffect(() => {
    // Strict cleanup matters: a second listener would announce every capture twice.
    const stop = onEngineEvent((e) => useApp.getState().onEvent(e));
    void load().then(() => api.performanceStats(true)).catch(() => {});
    return () => { void stop.then((f) => f()); };
  }, [load]);

  let view;
  if (!status || !settings) view = <Splash error={bootError} retry={() => void load()} />;
  else if (status.vault === "uninitialised" || (status.vault === "unlocked" && !settings.onboarded)) view = <Onboarding />;
  else if (status.vault === "locked") view = <Unlock />;
  else view = <Workspace />;
  return (
    <MotionConfig reducedMotion={settings?.reduceMotion ? "always" : "user"}>
      <Tooltip.Provider delayDuration={450}>
        {view}
        <Toasts />
      </Tooltip.Provider>
    </MotionConfig>
  );
}
