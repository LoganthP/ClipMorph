import * as Menu from "@radix-ui/react-dropdown-menu";
import * as Popover from "@radix-ui/react-popover";
import { Check, FolderInput, Plus, Tag as TagIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { moveClips, tagClips } from "../lib/actions";
import { api } from "../lib/ipc";
import type { Collection, Tag } from "../lib/types";
import { useApp } from "../store";
import { Button, Input } from "./ui";

export function useCollections(): Collection[] {
  const revision = useApp((s) => s.revision);
  const [list, setList] = useState<Collection[]>([]);
  useEffect(() => {
    api.collections().then(setList).catch(() => setList([]));
  }, [revision]);
  return list;
}

export function useTags(): Tag[] {
  const revision = useApp((s) => s.revision);
  const [list, setList] = useState<Tag[]>([]);
  useEffect(() => {
    api.tags().then(setList).catch(() => setList([]));
  }, [revision]);
  return list;
}

export function MoveMenu({ ids, current, children }: { ids: number[]; current?: number | null; children?: ReactNode }) {
  const collections = useCollections().filter((c) => !c.smart);
  const go = useApp((s) => s.go);
  return (
    <Menu.Root>
      <Menu.Trigger asChild>{children ?? <Button small><FolderInput size={14} />Move</Button>}</Menu.Trigger>
      <Menu.Portal>
        <Menu.Content sideOffset={6} collisionPadding={8} className="z-[70] max-h-72 min-w-52 overflow-y-auto rounded-xl border border-line bg-card p-1 shadow-up">
          {collections.map((c) => (
            <Menu.Item key={c.id} onSelect={() => void moveClips(ids, c.id, c.name)}
              className="flex h-8 items-center gap-2 rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft">
              <span className="size-2.5 rounded-[3px]" style={{ background: c.color }} />
              <span className="flex-1 truncate">{c.name}</span>
              {current === c.id && <Check size={14} />}
            </Menu.Item>
          ))}
          {collections.length === 0 && <p className="px-2.5 py-1.5 text-[13px] text-ink-2">No collections yet.</p>}
          <Menu.Separator className="my-1 h-px bg-line" />
          {(current != null || ids.length > 1) && (
            <Menu.Item onSelect={() => void moveClips(ids, null, "")} className="flex h-8 items-center rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft">Remove from collection</Menu.Item>
          )}
          <Menu.Item onSelect={() => go("collections")} className="flex h-8 items-center rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft">Manage collections…</Menu.Item>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function TagEditor({ ids, current = [], children }: { ids: number[]; current?: string[]; children?: ReactNode }) {
  const tags = useTags();
  const [name, setName] = useState("");
  const has = (t: string) => current.some((c) => c.toLowerCase() === t.toLowerCase());
  const add = async () => {
    if (!name.trim()) return;
    await tagClips(ids, name.trim(), true);
    setName("");
  };
  return (
    <Popover.Root>
      <Popover.Trigger asChild>{children ?? <Button small><TagIcon size={14} />Tag</Button>}</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content sideOffset={6} collisionPadding={8} className="z-[70] w-60 rounded-xl border border-line bg-card p-2 shadow-up">
          <form className="flex gap-1.5" onSubmit={(e) => { e.preventDefault(); void add(); }}>
            <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="New or existing tag" aria-label="Tag name" maxLength={60} className="h-8" />
            <Button small tone="primary" type="submit" aria-label="Add tag" className="h-8" disabled={!name.trim()}><Plus size={15} /></Button>
          </form>
          <div className="mt-1.5 max-h-48 overflow-y-auto">
            {tags.filter((t) => t.name.toLowerCase().includes(name.toLowerCase())).map((t) => (
              <button key={t.id} type="button" onClick={() => void tagClips(ids, t.name, !has(t.name))} aria-pressed={has(t.name)}
                className="flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-[13.5px] hover:bg-accent-soft">
                <span className="size-2.5 rounded-full" style={{ background: t.color }} />
                <span className="flex-1 truncate">{t.name}</span>
                {has(t.name) && <Check size={14} />}
              </button>
            ))}
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
