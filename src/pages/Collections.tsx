import * as Menu from "@radix-ui/react-dropdown-menu";
import { ArrowDown, ArrowUp, Folder, FolderPlus, GripVertical, MoreHorizontal, Pencil, Plus, Trash2, WandSparkles, X } from "lucide-react";
import { Reorder } from "motion/react";
import { useState } from "react";
import { useCollections, useTags } from "../components/Organise";
import { Button, Checkbox, Empty, Field, IconButton, Input, Modal, PageHeader, Select } from "../components/ui";
import { confirmation } from "../lib/actions";
import { KIND_LABEL, plural } from "../lib/format";
import { api } from "../lib/ipc";
import { timing } from "../lib/motion";
import type { Collection, CollectionInput, Rule, Tag } from "../lib/types";
import { attempt, message, useApp } from "../store";

const COLORS = ["#69B8AE", "#E98F72", "#AFC6B2", "#D9B45B", "#8FA8D8", "#C58FB5", "#7D9A6A", "#24372F"];

const FIELDS = {
  type: { label: "Type", ops: [["is", "is"], ["isNot", "is not"]] },
  text: { label: "Text", ops: [["contains", "contains"], ["notContains", "doesn't contain"]] },
  tag: { label: "Tag", ops: [["is", "is"], ["isNot", "is not"]] },
  app: { label: "Copied from", ops: [["is", "is"]] },
  language: { label: "Code language", ops: [["is", "is"]] },
  age: { label: "Copied in the last", ops: [["newerThanDays", "days"]] },
  status: { label: "Marked", ops: [["is", "as"]] },
} as const;
type FieldName = keyof typeof FIELDS;
const opts = (list: readonly (readonly [string, string])[]) => list.map(([value, label]) => ({ value, label }));
const FIELD_OPTIONS = Object.entries(FIELDS).map(([value, f]) => ({ value: value as FieldName, label: f.label }));
const defaultValue = (f: FieldName) => (f === "type" ? "code" : f === "status" ? "pinned" : f === "age" ? "7" : "");

export function describeRule(r: Rule): string {
  const f = FIELDS[r.field as FieldName];
  if (!f) return r.value;
  if (r.field === "age") return `Copied in the last ${r.value} days`;
  const value = r.field === "type" ? (KIND_LABEL[r.value as keyof typeof KIND_LABEL] ?? r.value).toLowerCase() : r.value;
  return `${f.label} ${f.ops.find((o) => o[0] === r.op)?.[1] ?? r.op} ${value}`;
}

function Swatches({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  return (
    <div role="radiogroup" aria-label="Colour" className="flex gap-2">
      {COLORS.map((c) => (
        <button key={c} type="button" role="radio" aria-checked={value === c} aria-label={c} onClick={() => onChange(c)} style={{ background: c }}
          className={`size-7 rounded-lg ring-offset-2 ring-offset-sheet ${value === c ? "ring-2 ring-ink" : "ring-1 ring-ink/15"}`} />
      ))}
    </div>
  );
}

function RuleRow({ rule, onChange, onRemove }: { rule: Rule; onChange: (r: Rule) => void; onRemove?: () => void }) {
  const field = rule.field as FieldName;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Select label="Rule field" className="w-40" value={field} options={FIELD_OPTIONS} onChange={(f) => onChange({ field: f, op: FIELDS[f].ops[0][0], value: defaultValue(f) })} />
      {FIELDS[field].ops.length > 1 && <Select label="Rule condition" className="w-36" value={rule.op} options={opts(FIELDS[field].ops)} onChange={(op) => onChange({ ...rule, op })} />}
      {field === "type" ? <Select label="Rule value" className="min-w-32 flex-1" value={rule.value} onChange={(value) => onChange({ ...rule, value })} options={opts(Object.entries(KIND_LABEL))} />
        : field === "status" ? <Select label="Rule value" className="min-w-32 flex-1" value={rule.value} onChange={(value) => onChange({ ...rule, value })} options={[{ value: "pinned", label: "Pinned" }, { value: "favourite", label: "Favourite" }]} />
          : <Input aria-label="Rule value" className="min-w-32 flex-1" value={rule.value} type={field === "age" ? "number" : "text"} min={1} max={3650} onChange={(e) => onChange({ ...rule, value: e.target.value })} />}
      {field === "age" && <span className="text-ink-2">days</span>}
      {onRemove && <IconButton label="Remove rule" onClick={onRemove}><X size={15} /></IconButton>}
    </div>
  );
}

function CollectionForm({ initial, id, onClose }: { initial: CollectionInput; id: number | null; onClose: () => void }) {
  const [form, setForm] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const save = async () => {
    try {
      await api.saveCollection(id, form);
      useApp.getState().changed();
      onClose();
    } catch (e) {
      setError(message(e));
    }
  };
  return (
    <form onSubmit={(e) => { e.preventDefault(); void save(); }} className="space-y-4">
      <Field label="Name" error={error}>{(f) => <Input id={f} value={form.name} maxLength={60} autoFocus onChange={(e) => { setForm({ ...form, name: e.target.value }); setError(null); }} />}</Field>
      <div><div className="mb-1.5 text-[13px] font-semibold">Colour</div><Swatches value={form.color} onChange={(color) => setForm({ ...form, color })} /></div>
      {form.smart && (
        <div className="space-y-2.5">
          <div className="flex items-center gap-2 text-[13px] font-semibold">
            Include clips that match
            <Select label="Match" value={form.matchAll ? "all" : "any"} onChange={(v) => setForm({ ...form, matchAll: v === "all" })} options={[{ value: "all", label: "every rule" }, { value: "any", label: "any rule" }]} />
          </div>
          {form.rules.map((r, i) => (
            <RuleRow key={i} rule={r} onChange={(next) => setForm({ ...form, rules: form.rules.map((x, k) => (k === i ? next : x)) })}
              onRemove={form.rules.length > 1 ? () => setForm({ ...form, rules: form.rules.filter((_, k) => k !== i) }) : undefined} />
          ))}
          <Button small tone="ghost" onClick={() => setForm({ ...form, rules: [...form.rules, { field: "text", op: "contains", value: "" }] })}><Plus size={14} />Add rule</Button>
        </div>
      )}
      <div className="flex justify-end gap-2 pt-1"><Button onClick={onClose}>Cancel</Button><Button tone="primary" type="submit" disabled={!form.name.trim()}>{id === null ? "Create" : "Save"}</Button></div>
    </form>
  );
}

function TagForm({ tag, onClose }: { tag: Tag; onClose: () => void }) {
  const [name, setName] = useState(tag.name);
  const [color, setColor] = useState(tag.color);
  const [error, setError] = useState<string | null>(null);
  const save = async () => {
    try {
      await api.updateTag(tag.id, name, color);
      useApp.getState().changed();
      onClose();
    } catch (e) {
      setError(message(e));
    }
  };
  return (
    <form onSubmit={(e) => { e.preventDefault(); void save(); }} className="space-y-4">
      <Field label="Name" error={error}>{(f) => <Input id={f} value={name} maxLength={60} autoFocus onChange={(e) => setName(e.target.value)} />}</Field>
      <div><div className="mb-1.5 text-[13px] font-semibold">Colour</div><Swatches value={color} onChange={setColor} /></div>
      <div className="flex justify-end gap-2"><Button onClick={onClose}>Cancel</Button><Button tone="primary" type="submit" disabled={!name.trim()}>Save</Button></div>
    </form>
  );
}

const menuItem = "flex h-8 items-center gap-2.5 rounded-md px-2.5 text-[13.5px] outline-none data-[highlighted]:bg-accent-soft data-[disabled]:opacity-40";

export default function Collections() {
  const saved = useCollections();
  const tags = useTags();
  const { browse, changed } = useApp.getState();
  const [draft, setDraft] = useState<{ from: Collection[]; order: Collection[] } | null>(null);
  const [editing, setEditing] = useState<{ id: number | null; input: CollectionInput } | null>(null);
  const [tag, setTag] = useState<Tag | null>(null);
  const [marked, setMarked] = useState<Set<number>>(new Set());
  // While dragging, show the local order; fresh data from the vault replaces it.
  const list = draft && draft.from === saved ? draft.order : saved;

  const commit = (order: Collection[]) => {
    setDraft({ from: saved, order });
    void attempt(() => api.reorderCollections(order.map((c) => c.id))).then(changed);
  };
  const shift = (i: number, by: number) => {
    const next = [...list];
    const [c] = next.splice(i, 1);
    if (c) next.splice(i + by, 0, c);
    commit(next);
  };
  const create = (smart: boolean) => setEditing({ id: null, input: { name: "", color: COLORS[list.length % COLORS.length]!, smart, matchAll: true, rules: smart ? [{ field: "type", op: "is", value: "code" }] : [] } });
  const remove = (c: Collection) => confirmation.ask({
    title: `Delete “${c.name}”?`, body: "The clips in it stay in your history.", action: "Delete collection",
    run: () => attempt(() => api.deleteCollection(c.id)).then(changed),
  });

  const picked = list.filter((c) => marked.has(c.id));
  const mark = (id: number) => { const next = new Set(marked); if (!next.delete(id)) next.add(id); setMarked(next); };
  const removeMany = (which: Collection[], everything: boolean) => confirmation.ask({
    title: everything ? "Delete all collections?" : `Delete ${plural(which.length, "collection")}?`,
    body: `${which.slice(0, 5).map((c) => `“${c.name}”`).join(", ")}${which.length > 5 ? ` and ${which.length - 5} more` : ""}. The clips in them stay in your history.`,
    action: everything ? "Delete all collections" : `Delete ${plural(which.length, "collection")}`,
    run: async () => {
      let n = 0;
      const ok = await attempt(async () => { for (const c of which) { await api.deleteCollection(c.id); n++; } });
      if (ok) useApp.getState().toast(`${plural(n, "collection")} deleted`);
      setMarked(new Set());
      changed();
    },
  });

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-[980px] px-7 py-7">
        <PageHeader title="Collections" note="Clips in a collection are kept when old history is cleaned up.">
          {list.length > 0 && <Button tone="danger" onClick={() => removeMany(list, true)}><Trash2 size={14} />Delete all…</Button>}
          <Button onClick={() => create(true)}><WandSparkles size={15} />New smart collection</Button>
          <Button tone="primary" onClick={() => create(false)}><FolderPlus size={15} />New collection</Button>
        </PageHeader>
        {list.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-line"><Empty icon={<Folder size={24} />} title="No collections yet"><p>Group clips by project or topic. A smart collection fills itself from rules you choose.</p></Empty></div>
        ) : (
          <>
          <div className="mb-2 flex min-h-9 items-center gap-3 pl-3">
            <Checkbox label="Select every collection" checked={picked.length === list.length ? true : picked.length ? "mixed" : false} onChange={() => setMarked(picked.length === list.length ? new Set() : new Set(list.map((c) => c.id)))} />
            <span className="text-[13px] text-ink-2 tnum" aria-live="polite">{picked.length ? `${picked.length} selected` : plural(list.length, "collection")}</span>
            {picked.length > 0 && <><Button small tone="danger" onClick={() => removeMany(picked, false)}><Trash2 size={13} />Delete selected</Button><Button small tone="ghost" onClick={() => setMarked(new Set())}>Clear</Button></>}
          </div>
          <Reorder.Group axis="y" values={list} onReorder={(order) => setDraft({ from: saved, order })} className="space-y-2">
            {list.map((c, i) => (
              <Reorder.Item key={c.id} value={c} transition={timing.insert} onDragEnd={() => commit(list)}
                className={`flex items-center gap-3 rounded-xl border py-2.5 pr-2.5 pl-3 shadow-slip ${marked.has(c.id) ? "border-accent-fill bg-accent-soft" : "border-line bg-card"}`}>
                <Checkbox label={`Select ${c.name}`} checked={marked.has(c.id)} onChange={() => mark(c.id)} />
                <GripVertical size={16} className="shrink-0 cursor-grab text-ink-3" aria-hidden="true" />
                <span className="grid size-9 shrink-0 place-items-center rounded-lg text-white" style={{ background: c.color }}>{c.smart ? <WandSparkles size={16} color="#14211b" /> : <Folder size={16} color={c.color === "#24372F" ? "#fff" : "#14211b"} />}</span>
                <button type="button" onClick={() => browse({ collectionId: c.id })} className="min-w-0 flex-1 text-left hover:text-accent">
                  <span className="block truncate font-semibold">{c.name}</span>
                  <span className="block truncate text-[13px] text-ink-2">{plural(c.count, "clip")}{c.smart && `. ${c.rules.map(describeRule).join(c.matchAll ? " and " : " or ")}`}</span>
                </button>
                <IconButton label={`Edit or rename ${c.name}`} onClick={() => setEditing({ id: c.id, input: c })}><Pencil size={15} /></IconButton>
                <IconButton label={`Delete ${c.name}`} onClick={() => remove(c)}><Trash2 size={15} /></IconButton>
                <Menu.Root>
                  <Menu.Trigger aria-label={`More for ${c.name}`} className="grid size-8 place-items-center rounded-lg text-ink-3 hover:bg-well hover:text-ink"><MoreHorizontal size={17} /></Menu.Trigger>
                  <Menu.Portal>
                    <Menu.Content align="end" sideOffset={4} className="z-[70] min-w-40 rounded-xl border border-line bg-card p-1 shadow-up">
                      <Menu.Item className={menuItem} onSelect={() => setEditing({ id: c.id, input: c })}><Pencil size={14} />Edit…</Menu.Item>
                      <Menu.Item className={menuItem} disabled={i === 0} onSelect={() => shift(i, -1)}><ArrowUp size={14} />Move up</Menu.Item>
                      <Menu.Item className={menuItem} disabled={i === list.length - 1} onSelect={() => shift(i, 1)}><ArrowDown size={14} />Move down</Menu.Item>
                      <Menu.Item className={`${menuItem} text-coral`} onSelect={() => remove(c)}><Trash2 size={14} />Delete…</Menu.Item>
                    </Menu.Content>
                  </Menu.Portal>
                </Menu.Root>
              </Reorder.Item>
            ))}
          </Reorder.Group>
          </>
        )}

        <h2 className="mt-10 mb-1 text-[17px] font-semibold">Tags</h2>
        {tags.length === 0 ? <p className="text-ink-2">Add tags from a clip's details, or select several clips at once.</p> : (
          <div className="mt-2 flex flex-wrap gap-2">
            {tags.map((t) => (
              <div key={t.id} className="flex items-center rounded-full border border-line bg-card pr-1 shadow-slip">
                <button type="button" onClick={() => browse({ tags: [t.name] })} className="flex h-9 items-center gap-2 pl-3 font-semibold hover:text-accent"><span className="size-2.5 rounded-full" style={{ background: t.color }} />{t.name}<span className="font-normal text-ink-3 tnum">{t.count}</span></button>
                <IconButton label={`Edit tag ${t.name}`} className="size-7 rounded-full" onClick={() => setTag(t)}><Pencil size={13} /></IconButton>
                <IconButton label={`Delete tag ${t.name}`} className="size-7 rounded-full" onClick={() => confirmation.ask({ title: `Delete the tag “${t.name}”?`, body: "Clips keep their content and lose only this tag.", action: "Delete tag", run: () => attempt(() => api.deleteTag(t.id)).then(changed) })}><X size={14} /></IconButton>
              </div>
            ))}
          </div>
        )}
      </div>
      <Modal open={!!editing} onClose={() => setEditing(null)} title={editing?.id == null ? (editing?.input.smart ? "New smart collection" : "New collection") : "Edit collection"}>
        {editing && <CollectionForm key={editing.id ?? "new"} id={editing.id} initial={editing.input} onClose={() => setEditing(null)} />}
      </Modal>
      <Modal open={!!tag} onClose={() => setTag(null)} title="Edit tag">{tag && <TagForm key={tag.id} tag={tag} onClose={() => setTag(null)} />}</Modal>
    </div>
  );
}
