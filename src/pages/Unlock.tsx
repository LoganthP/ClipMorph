import { useState } from "react";
import { Logo } from "../components/Logo";
import { Button, Confirm, Passphrase } from "../components/ui";
import { api } from "../lib/ipc";
import { attempt, message, useApp } from "../store";

export function Unlock() {
  const status = useApp((s) => s.status);
  const bootError = useApp((s) => s.boot?.unlockError);
  const load = useApp((s) => s.load);
  const [pass, setPass] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [erasing, setErasing] = useState(false);
  const needsPass = status?.protection === "passphrase";
  const shown = error ?? bootError?.message ?? null;

  const unlock = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.unlock(needsPass ? pass : undefined);
      setPass("");
      await load();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <main className="grid h-full place-items-center overflow-y-auto bg-bar p-6">
      <form onSubmit={(e) => { e.preventDefault(); void unlock(); }} className="relative w-full max-w-sm rounded-2xl bg-sheet p-6 pt-9 shadow-up">
        <div className="absolute -top-9 left-6 rounded-2xl bg-bar p-1.5"><Logo size={56} /></div>
        <h1 className="text-xl font-semibold">Your vault is locked</h1>
        <p className="mt-1 mb-4 text-ink-2">{needsPass ? "Enter your passphrase to see your clips." : `The key is kept in ${status?.keyStore ?? "your system's credential store"}.`} Nothing is captured while it's locked.</p>
        {needsPass ? <Passphrase label="Passphrase" value={pass} onChange={setPass} error={shown} autoFocus /> : shown && <p role="alert" className="text-coral">{shown}</p>}
        <Button type="submit" tone="primary" className="mt-4 w-full" disabled={busy || (needsPass && !pass)}>{busy ? "Unlocking…" : "Unlock"}</Button>
        <button type="button" onClick={() => setErasing(true)} className="mt-4 text-[13px] text-ink-2 underline underline-offset-3 hover:text-ink">Can't open this vault?</button>
      </form>
      <Confirm open={erasing} onClose={() => setErasing(false)} title="Erase this vault and start again?" action="Erase vault"
        body="Without its key or passphrase a vault can't be recovered, by you or anyone else. Erasing deletes every clip in it. You can then restore a backup into a new vault."
        onConfirm={() => attempt(() => api.eraseVault()).then(load)} />
    </main>
  );
}
