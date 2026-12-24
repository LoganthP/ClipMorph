import * as RDialog from "@radix-ui/react-dialog";
import * as RSelect from "@radix-ui/react-select";
import * as RSwitch from "@radix-ui/react-switch";
import * as RTooltip from "@radix-ui/react-tooltip";
import clsx from "clsx";
import { Check, ChevronDown, Minus, X } from "lucide-react";
import { AnimatePresence, motion, type HTMLMotionProps } from "motion/react";
import { useId, useState, type ComponentProps, type ReactNode } from "react";
import { pressable, timing } from "../lib/motion";

type Tone = "primary" | "coral" | "plain" | "ghost" | "danger";
const TONES: Record<Tone, string> = {
  primary: "bg-accent-fill text-on-fill hover:brightness-105 shadow-slip",
  coral: "bg-coral-fill text-on-fill hover:brightness-105 shadow-slip",
  plain: "bg-card text-ink border border-line hover:border-ink-3 shadow-slip",
  ghost: "text-ink-2 hover:bg-well hover:text-ink",
  danger: "bg-card text-coral border border-coral/40 hover:bg-coral-soft",
};

export function Button({ tone = "plain", small, className, children, ...rest }: HTMLMotionProps<"button"> & { tone?: Tone; small?: boolean }) {
  return (
    <motion.button type="button" {...pressable} {...rest}
      className={clsx("inline-flex shrink-0 items-center justify-center gap-1.5 rounded-[9px] font-semibold whitespace-nowrap transition-[background,border,filter] duration-120 disabled:pointer-events-none disabled:opacity-45",
        small ? "h-7 px-2.5 text-[12.5px]" : "h-9 px-3.5 text-[13.5px]", TONES[tone], className)}>
      {children}
    </motion.button>
  );
}

export function Tip({ label, children, side = "bottom" }: { label: string; children: ReactNode; side?: "top" | "bottom" | "left" | "right" }) {
  return (
    <RTooltip.Root>
      <RTooltip.Trigger asChild>{children}</RTooltip.Trigger>
      <RTooltip.Portal>
        <RTooltip.Content side={side} sideOffset={6} collisionPadding={8} className="z-[90] max-w-64 rounded-md bg-bar px-2 py-1 text-xs font-medium text-bar-ink shadow-up">
          {label}
        </RTooltip.Content>
      </RTooltip.Portal>
    </RTooltip.Root>
  );
}

export function IconButton({ label, active, className, children, side, ...rest }: HTMLMotionProps<"button"> & { label: string; active?: boolean; side?: "top" | "bottom" | "left" | "right" }) {
  return (
    <Tip label={label} side={side}>
      <motion.button type="button" aria-label={label} aria-pressed={active} {...pressable} {...rest}
        className={clsx("inline-grid size-8 shrink-0 place-items-center rounded-lg transition-colors duration-120 disabled:pointer-events-none disabled:opacity-40",
          active ? "bg-accent-soft text-accent" : "text-ink-3 hover:bg-well hover:text-ink", className)}>
        {children}
      </motion.button>
    </Tip>
  );
}

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <RSwitch.Root checked={checked} onCheckedChange={onChange} aria-label={label} disabled={disabled}
      className="relative h-6 w-10.5 shrink-0 rounded-full bg-well shadow-press transition-colors duration-160 data-[state=checked]:bg-accent-fill disabled:opacity-45">
      <RSwitch.Thumb className="block size-4.5 translate-x-[3px] rounded-full bg-ink-3 shadow-slip transition-[translate,background] duration-160 data-[state=checked]:translate-x-[21px] data-[state=checked]:bg-[#fffefa]" />
    </RSwitch.Root>
  );
}

export function Checkbox({ checked, onChange, label }: { checked: boolean | "mixed"; onChange: () => void; label: string }) {
  return (
    <button type="button" role="checkbox" aria-checked={checked} aria-label={label} onClick={onChange}
      className={clsx("mt-0.5 grid size-5.5 shrink-0 place-items-center rounded-md border transition-colors duration-120", checked ? "border-accent-fill bg-accent-fill text-on-fill" : "border-line bg-card hover:border-ink-3")}>
      {checked === "mixed" ? <Minus size={13} strokeWidth={3} /> : checked && <Check size={13} strokeWidth={3} />}
    </button>
  );
}

export interface Option<V extends string> { value: V; label: string }

export function Select<V extends string>({ value, onChange, options, label, className, disabled }: {
  value: V; onChange: (v: V) => void; options: readonly Option<V>[]; label: string; className?: string; disabled?: boolean;
}) {
  return (
    <RSelect.Root value={value} onValueChange={(v) => onChange(v as V)} disabled={disabled}>
      <RSelect.Trigger aria-label={label}
        className={clsx("inline-flex h-9 items-center justify-between gap-2 rounded-[9px] border border-line bg-card px-3 text-[13.5px] font-medium shadow-slip hover:border-ink-3 disabled:opacity-45", className)}>
        <span className="truncate"><RSelect.Value /></span>
        <RSelect.Icon><ChevronDown size={14} className="text-ink-3" /></RSelect.Icon>
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content position="popper" sideOffset={4} className="z-[80] max-h-72 min-w-(--radix-select-trigger-width) overflow-hidden rounded-xl border border-line bg-card p-1 shadow-up">
          <RSelect.Viewport>
            {options.map((o) => (
              <RSelect.Item key={o.value} value={o.value}
                className="flex h-8 items-center justify-between gap-4 rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft data-[highlighted]:text-ink">
                <RSelect.ItemText>{o.label}</RSelect.ItemText>
                <RSelect.ItemIndicator><Check size={14} /></RSelect.ItemIndicator>
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  );
}

export const inputClass = "h-9 w-full rounded-[9px] border border-line bg-card px-3 text-[13.5px] shadow-press selectable placeholder:text-ink-3 focus-visible:outline-2 focus-visible:outline-offset-0 focus-visible:outline-accent-fill";

export function Input({ className, ...rest }: ComponentProps<"input">) {
  return <input {...rest} className={clsx(inputClass, className)} />;
}

export function Field({ label, hint, error, children }: { label: string; hint?: string; error?: string | null; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-[13px] font-semibold">{label}</label>
      {children(id)}
      {error ? <p role="alert" className="text-[12.5px] text-coral">{error}</p> : hint && <p className="text-[12.5px] text-ink-2">{hint}</p>}
    </div>
  );
}

export function Passphrase({ label, value, onChange, hint, error, autoFocus }: {
  label: string; value: string; onChange: (v: string) => void; hint?: string; error?: string | null; autoFocus?: boolean;
}) {
  const [shown, setShown] = useState(false);
  return (
    <Field label={label} hint={hint} error={error}>
      {(id) => (
        <div className="relative">
          <Input id={id} type={shown ? "text" : "password"} value={value} onChange={(e) => onChange(e.target.value)} autoFocus={autoFocus}
            autoComplete="off" spellCheck={false} className="pr-16" />
          <button type="button" onClick={() => setShown(!shown)} aria-pressed={shown}
            className="absolute inset-y-1 right-1 rounded-md px-2 text-[12.5px] font-semibold text-ink-2 hover:bg-well">
            {shown ? "Hide" : "Show"}
          </button>
        </div>
      )}
    </Field>
  );
}

export function Modal({ open, onClose, title, description, children, footer, wide }: {
  open: boolean; onClose: () => void; title: string; description?: ReactNode; children?: ReactNode; footer?: ReactNode; wide?: boolean;
}) {
  return (
    <RDialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <AnimatePresence>
        {open && (
          <RDialog.Portal forceMount>
            <RDialog.Overlay asChild forceMount>
              <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={timing.modal}
                className="fixed inset-0 z-50 bg-[#0e1713]/50" />
            </RDialog.Overlay>
            <div className="pointer-events-none fixed inset-0 z-50 grid place-items-center p-4">
              <RDialog.Content asChild forceMount tabIndex={-1}
                // Start on the dialog itself, not on its close button.
                onOpenAutoFocus={(e) => { e.preventDefault(); (e.currentTarget as HTMLElement | null)?.focus(); }}
                {...(description ? {} : { "aria-describedby": undefined })}>
                <motion.div initial={{ opacity: 0, y: 10, scale: 0.985 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 6, scale: 0.99 }} transition={timing.modal}
                  className={clsx("pointer-events-auto outline-none flex max-h-[calc(100vh-2rem)] w-full flex-col rounded-2xl border border-line bg-sheet shadow-up", wide ? "max-w-3xl" : "max-w-lg")}>
                  <div className="flex items-start gap-3 px-5 pt-5">
                    <div className="min-w-0 flex-1">
                      <RDialog.Title className="text-lg leading-snug font-semibold">{title}</RDialog.Title>
                      {description && <RDialog.Description asChild><div className="mt-1 text-ink-2">{description}</div></RDialog.Description>}
                    </div>
                    <RDialog.Close asChild>
                      <button type="button" aria-label="Close" className="-mt-1 -mr-1 grid size-8 place-items-center rounded-lg text-ink-3 hover:bg-well hover:text-ink"><X size={17} /></button>
                    </RDialog.Close>
                  </div>
                  {children && <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">{children}</div>}
                  {footer && <div className="flex flex-wrap justify-end gap-2 px-5 pt-1 pb-5">{footer}</div>}
                </motion.div>
              </RDialog.Content>
            </div>
          </RDialog.Portal>
        )}
      </AnimatePresence>
    </RDialog.Root>
  );
}

export function Confirm({ open, onClose, title, body, action, onConfirm, danger = true }: {
  open: boolean; onClose: () => void; title: string; body: ReactNode; action: string; onConfirm: () => unknown; danger?: boolean;
}) {
  const [busy, setBusy] = useState(false);
  const go = async () => {
    setBusy(true);
    try {
      await onConfirm();
    } finally {
      setBusy(false);
      onClose();
    }
  };
  return (
    <Modal open={open} onClose={onClose} title={title} description={body}
      footer={<>
        <Button onClick={onClose}>Cancel</Button>
        <Button tone={danger ? "coral" : "primary"} onClick={() => void go()} disabled={busy}>{action}</Button>
      </>} />
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="rounded-[5px] border border-line bg-card px-1.5 py-px font-mono text-[11px] text-ink-2 shadow-[0_1px_0_var(--line)]">{children}</kbd>;
}

export function Empty({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-md flex-col items-center gap-2 px-6 py-12 text-center">
      <div className="relative mb-3 grid h-20 w-16 place-items-center rounded-xl border border-line bg-card text-ink-3 shadow-slip before:absolute before:-top-2 before:h-4 before:w-8 before:rounded-md before:bg-coral-fill">
        {icon}
      </div>
      <h2 className="text-lg font-semibold">{title}</h2>
      <div className="text-ink-2">{children}</div>
    </div>
  );
}

export function Segmented<V extends string>({ value, onChange, options, label }: { value: V; onChange: (v: V) => void; options: readonly Option<V>[]; label: string }) {
  const id = useId();
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex max-w-full rounded-[10px] bg-well p-1 shadow-press">
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={value === o.value} onClick={() => onChange(o.value)}
          className={clsx("relative h-7 flex-1 rounded-[7px] px-2.5 text-[13px] font-semibold whitespace-nowrap", value === o.value ? "text-ink" : "text-ink-2 hover:text-ink")}>
          {value === o.value && <motion.span layoutId={id} transition={timing.press} className="absolute inset-0 rounded-[7px] bg-card shadow-slip" />}
          <span className="relative">{o.label}</span>
        </button>
      ))}
    </div>
  );
}

export function PageHeader({ title, children, note }: { title: string; note?: ReactNode; children?: ReactNode }) {
  return (
    <header className="mb-5 flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
      <div>
        <h1 className="text-[26px] leading-tight font-semibold">{title}</h1>
        {note && <p className="mt-1 max-w-2xl text-ink-2">{note}</p>}
      </div>
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </header>
  );
}

/** A labelled line in Privacy and Settings. */
export function Line({ title, hint, children, stack }: { title: string; hint?: ReactNode; children?: ReactNode; stack?: boolean }) {
  return (
    <div className={clsx("flex gap-x-6 gap-y-2 border-t border-line px-5 py-3.5 first:border-t-0", stack ? "flex-col" : "flex-wrap items-center justify-between")}>
      <div className="min-w-52 flex-1">
        <div className="font-semibold">{title}</div>
        {hint && <div className="mt-0.5 text-[13px] text-ink-2">{hint}</div>}
      </div>
      {children && <div className={clsx("flex items-center gap-2", stack && "flex-wrap")}>{children}</div>}
    </div>
  );
}

export function Panel({ title, id, note, children }: { title?: string; id?: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section id={id} aria-label={title} className="scroll-mt-4">
      {title && <h2 className="mb-2 text-[17px] font-semibold">{title}</h2>}
      {note && <p className="mb-2.5 max-w-2xl text-[13px] text-ink-2">{note}</p>}
      <div className="rounded-2xl border border-line bg-card shadow-slip">{children}</div>
    </section>
  );
}
