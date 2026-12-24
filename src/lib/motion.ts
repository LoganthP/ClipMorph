import type { Transition } from "motion/react";

const ease = [0.22, 0.8, 0.3, 1] as const;
const t = (ms: number): Transition => ({ duration: ms / 1000, ease });

/** One place for every duration, matching the motion specification. */
export const timing = {
  page: t(190),
  drawer: t(220),
  palette: t(170),
  insert: t(160),
  toast: t(180),
  press: t(120),
  modal: t(180),
};
export const pressable = { whileTap: { scale: 0.97 }, transition: timing.press };
