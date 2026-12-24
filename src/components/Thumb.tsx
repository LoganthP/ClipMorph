import clsx from "clsx";
import { ImageOff } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/ipc";

/** Shows an encrypted image through a short-lived blob URL; nothing is written to disk. */
export function Thumb({ id, full, alt, className }: { id: number; full?: boolean; alt: string; className?: string }) {
  const [state, setState] = useState<{ id: number; url: string | null; failed: boolean }>({ id, url: null, failed: false });
  useEffect(() => {
    let url: string | null = null;
    let live = true;
    (full ? api.fullImage(id) : api.thumbnail(id))
      .then((data) => {
        if (!live) return;
        url = URL.createObjectURL(new Blob([data], { type: "image/png" }));
        setState({ id, url, failed: false });
      })
      .catch(() => live && setState({ id, url: null, failed: true }));
    return () => {
      live = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [id, full]);

  if (state.failed)
    return <div className={clsx("grid place-items-center bg-well text-ink-3", className)} title="This image can't be shown."><ImageOff size={18} /></div>;
  if (!state.url || state.id !== id) return <div className={clsx("skeleton", className)} />;
  return <img src={state.url} alt={alt} draggable={false} className={clsx("checker object-contain", className)} />;
}
