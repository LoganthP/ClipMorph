import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { App } from "../App";
import { EMPTY_QUERY, useApp } from "../store";
import { boot, called, clip, emit, engine, handlers, pack, settings, status } from "./engine";

vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("./engine")).invoke }));
vi.mock("@tauri-apps/api/event", async () => ({ listen: (await import("./engine")).listen }));

const initial = useApp.getState();
beforeEach(() => {
  localStorage.clear();
  useApp.setState({ ...initial, query: EMPTY_QUERY, selected: new Set(), toasts: [], reviews: [] }, true);
});

async function start(page?: string) {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("navigation", { name: "Workspace" });
  if (page) await user.click(within(screen.getByRole("navigation", { name: "Workspace" })).getByRole("button", { name: page }));
  if (page) await screen.findByRole("heading", { level: 1, name: page });
  return user;
}
const fail = (code: string, message: string) => () => { throw { code, message }; };

describe("first run", () => {
  it("creates a vault, then asks about capture with monitoring off", async () => {
    const state = engine([], boot({ status: status({ vault: "uninitialised", protection: null }), settings: settings({ onboarded: false }) }));
    handlers.key_store_check = () => null;
    handlers.create_vault = () => { state.status = status(); return null; };
    const user = userEvent.setup();
    const view = render(<App />);
    expect(await screen.findByRole("heading", { name: "Welcome to ClipMorph" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Get started" }));
    // The welcome is for the first run only, even if setup is interrupted here.
    view.unmount();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Create vault" }));
    expect(screen.queryByRole("button", { name: "Get started" })).toBeNull();
    expect(called("create_vault")).toEqual([{ protection: "keychain", passphrase: undefined }]);
    expect(await screen.findByRole("switch", { name: "Save what I copy automatically" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Open ClipMorph" }));
    expect(await screen.findByText("Your vault is empty")).toBeInTheDocument();
    expect(called("update_settings")[0]).toMatchObject({ settings: { onboarded: true, monitoring: false, trackSource: false } });
  });

  it("explains a missing credential store and offers a passphrase instead", async () => {
    engine([], boot({ status: status({ vault: "uninitialised", protection: null }) }));
    handlers.key_store_check = fail("key-store", "The system credential store isn't available.");
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Get started" }));
    expect(await screen.findByText(/isn't available/)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /Unlock with this computer/ })).toBeDisabled();
    await user.type(screen.getByLabelText("Passphrase"), "long enough one");
    await user.type(screen.getByLabelText("Repeat it"), "different");
    await user.click(screen.getByRole("button", { name: "Create vault" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("don't match");
    expect(called("create_vault")).toEqual([]);
  });
});

describe("vault", () => {
  it("shows why unlocking failed and clears everything on lock", async () => {
    const state = engine([clip(1, { preview: "very private note" })]);
    const user = await start();
    expect(await screen.findByText("very private note")).toBeInTheDocument();
    state.status = status({ vault: "locked", protection: "passphrase" });
    act(() => emit({ type: "statusChanged" }));
    expect(await screen.findByText("Your vault is locked")).toBeInTheDocument();
    expect(screen.queryByText("very private note")).toBeNull();
    handlers.unlock = fail("wrong-passphrase", "That passphrase isn't right. Nothing was changed.");
    await user.type(screen.getByLabelText("Passphrase"), "nope nope nope");
    await user.click(screen.getByRole("button", { name: "Unlock" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("isn't right");
  });
});

describe("monitoring consent", () => {
  it("never turns on without the dialog", async () => {
    engine();
    const user = await start();
    await user.click(await screen.findByRole("button", { name: /Turn on monitoring/ }));
    const dialog = await screen.findByRole("dialog", { name: /Save what you copy automatically/ });
    expect(called("update_settings")).toEqual([]);
    await user.click(within(dialog).getByRole("button", { name: "Turn on monitoring" }));
    await waitFor(() => expect(called("update_settings")[0]).toMatchObject({ settings: { monitoring: true, continueInTray: false } }));
  });

  it("is honest when the system can't do it", async () => {
    const b = boot();
    b.capabilities.monitoring = { level: "manualOnly", detail: "Wayland doesn't let apps watch the clipboard." };
    engine([], b);
    const user = await start();
    await user.click(await screen.findByRole("button", { name: /Turn on monitoring/ }));
    const dialog = await screen.findByRole("dialog", { name: "Monitoring isn't available here" });
    expect(within(dialog).queryByRole("button", { name: "Turn on monitoring" })).toBeNull();
    expect(within(dialog).getByText(/Wayland/)).toBeInTheDocument();
  });

  it("keeps the old setting when the system refuses the change", async () => {
    engine();
    handlers.update_settings = fail("invalid", "The system didn't allow changing Launch at login.");
    const user = await start();
    await user.click(screen.getByRole("button", { name: "Settings" }));
    const toggle = await screen.findByRole("switch", { name: "Open when I sign in" });
    await user.click(toggle);
    expect(await screen.findByText(/didn't allow/)).toBeInTheDocument();
    expect(toggle).not.toBeChecked();
  });
});

describe("clips", () => {
  const many = Array.from({ length: 300 }, (_, i) => clip(i + 1, { preview: `note number ${i + 1}`, title: `note number ${i + 1}` }));

  it("renders only what is visible and loads pages on demand", async () => {
    engine(many);
    await start("Clips");
    expect(await screen.findByText("note number 1")).toBeInTheDocument();
    expect(document.querySelectorAll("[data-index]").length).toBeLessThan(40);
    expect(screen.getByText("300")).toBeInTheDocument();
    expect(called("search").every((a) => (a.query as { limit: number }).limit === 60)).toBe(true);
  });

  it("searches the engine, and explains empty results", async () => {
    engine(many);
    const user = await start("Clips");
    await user.type(screen.getByRole("textbox", { name: "Search clips" }), "number 250");
    expect(await screen.findByText("note number 250")).toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Search clips" }), "zzz");
    expect(await screen.findByText("Nothing matches")).toBeInTheDocument();
  });

  it("supports the keyboard: move, copy, pin, select, delete with confirmation", async () => {
    engine(many.slice(0, 5));
    const user = await start("Clips");
    await screen.findByText("note number 1");
    const list = screen.getByRole("group", { name: /Clip list/ });
    act(() => list.focus());
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "Enter" });
    await waitFor(() => expect(called("copy_clip")).toEqual([{ id: 2, how: "original" }]));
    fireEvent.keyDown(list, { key: "p" });
    await waitFor(() => expect(called("set_flag")).toEqual([{ ids: [2], flag: "pinned", on: true }]));
    fireEvent.keyDown(list, { key: "a", ctrlKey: true });
    expect(await screen.findByRole("toolbar", { name: "Selected clips" })).toHaveTextContent("5 clips");
    fireEvent.keyDown(list, { key: "Delete" });
    const dialog = await screen.findByRole("dialog", { name: "Delete 5 clips?" });
    expect(called("delete_clips")).toEqual([]);
    await user.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(called("delete_clips")).toEqual([{ ids: [1, 2, 3, 4, 5] }]));
  });

  it("shows engine errors in the list", async () => {
    engine(many);
    handlers.search = fail("database", "The vault database reported a problem (code 11).");
    await start("Clips");
    expect(await screen.findByText("Clips couldn't be loaded")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("code 11");
  });
});

describe("held-back secrets", () => {
  it("are reviewed masked, with a second step before keeping the original", async () => {
    engine();
    const review = { id: "r1", masked: "API_KEY=sk-***************", findings: [{ rule: "api-key", label: "API key" }], sourceApp: null, expiresInSeconds: 600 };
    handlers.reviews = () => [review];
    handlers.resolve_review = () => ({ outcome: "saved", id: 9, kind: "text" });
    const user = await start();
    act(() => emit({ type: "captured", outcome: { outcome: "blocked", review } }));
    await user.click(await screen.findByRole("button", { name: "1 to review" }));
    const dialog = await screen.findByRole("dialog", { name: /looks like a secret/ });
    expect(within(dialog).getByText("API_KEY=sk-***************")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /Keep original/ }));
    expect(called("resolve_review")).toEqual([]);
    await user.click(within(dialog).getByRole("button", { name: "No" }));
    await user.click(within(dialog).getByRole("button", { name: "Save masked copy" }));
    await waitFor(() => expect(called("resolve_review")).toEqual([{ id: "r1", choice: { action: "saveMasked", keep: [] } }]));
    await waitFor(() => expect(screen.queryByRole("button", { name: "1 to review" })).toBeNull());
  });
});

describe("deleting in bulk", () => {
  it("deletes everything from Overview, keeping pinned clips unless told otherwise", async () => {
    engine([clip(1), clip(2)]);
    handlers.clear_history = () => 2;
    const user = await start();
    await user.click(await screen.findByRole("button", { name: "Delete all…" }));
    const dialog = await screen.findByRole("dialog");
    expect(called("clear_history")).toEqual([]);
    await user.click(within(dialog).getByRole("switch", { name: "Keep pinned and favourites" }));
    await user.click(within(dialog).getByRole("button", { name: "Delete every clip" }));
    await waitFor(() => expect(called("clear_history")).toEqual([{ keepPinned: false }]));
  });

  it("deletes only what a search shows, and spares pinned clips", async () => {
    engine([clip(1, { preview: "harbour one" }), clip(2, { preview: "harbour two", pinned: true }), clip(3, { preview: "something else" })]);
    const user = await start("Clips");
    await user.type(screen.getByRole("textbox", { name: "Search clips" }), "harbour");
    await waitFor(() => expect(screen.getByRole("button", { name: "Delete these…" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Delete these…" }));
    await user.click(await screen.findByRole("button", { name: "Delete 1 clip" }));
    await waitFor(() => expect(called("delete_clips")).toEqual([{ ids: [1] }]));
    expect(called("clear_history")).toEqual([]);
  });

  it("deletes chosen collections, or all of them", async () => {
    engine();
    let list = ["Work", "Home", "Trips"].map((name, i) => ({ id: i + 1, name, color: "#69B8AE", smart: false, matchAll: true, rules: [], count: 0 }));
    handlers.collections = () => list;
    handlers.delete_collection = (a) => { list = list.filter((c) => c.id !== a.id); return null; };
    const user = await start("Collections");
    await user.click(await screen.findByRole("checkbox", { name: "Select Work" }));
    await user.click(screen.getByRole("checkbox", { name: "Select Trips" }));
    await user.click(screen.getByRole("button", { name: "Delete selected" }));
    await user.click(await screen.findByRole("button", { name: "Delete 2 collections" }));
    await waitFor(() => expect(called("delete_collection")).toEqual([{ id: 1 }, { id: 3 }]));
    await user.click(await screen.findByRole("button", { name: "Edit or rename Home" }));
    expect(await screen.findByRole("textbox", { name: "Name" })).toHaveValue("Home");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.click(await screen.findByRole("button", { name: "Delete all…" }));
    await user.click(await screen.findByRole("button", { name: "Delete all collections" }));
    expect(await screen.findByText("No collections yet")).toBeInTheDocument();
  });
});

describe("translation history", () => {
  const saved = (id: number, source: string, result: string) => ({ id, source, result, from: "en", to: "hi", createdAt: Date.now() - id * 1000 });
  it("copies, reopens, and deletes one, several or all", async () => {
    engine();
    let list = [saved(1, "good morning", "सुप्रभात"), saved(2, "thank you", "धन्यवाद"), saved(3, "water", "पानी"), saved(4, "tree", "पेड़")];
    handlers.translations = () => ({ items: list, total: list.length });
    handlers.delete_translations = (a) => { list = list.filter((t) => !(a.ids as number[]).includes(t.id)); return 1; };
    handlers.clear_translations = () => { const n = list.length; list = []; return n; };
    handlers.copy_value = () => null;
    const user = await start("Translate");
    await screen.findByText("धन्यवाद");
    await user.click(screen.getAllByRole("button", { name: "Copy translation" })[1]!);
    expect(called("copy_value")).toEqual([{ text: "धन्यवाद" }]);
    await user.click(screen.getAllByRole("button", { name: "Open again" })[0]!);
    expect(screen.getByRole("textbox", { name: "Text to translate" })).toHaveValue("good morning");
    await user.click(screen.getAllByRole("button", { name: "Delete translation" })[0]!);
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Delete translation" }));
    await waitFor(() => expect(called("delete_translations")).toEqual([{ ids: [1] }]));
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Open again" })).toHaveLength(3));
    await user.click(screen.getByRole("checkbox", { name: "Select “thank you”" }));
    await user.click(screen.getByRole("checkbox", { name: "Select “water”" }));
    await user.click(screen.getByRole("button", { name: "Delete selected" }));
    await user.click(await screen.findByRole("button", { name: "Delete 2" }));
    await waitFor(() => expect(called("delete_translations")).toHaveLength(2));
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Open again" })).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Delete all…" }));
    await user.click(await screen.findByRole("button", { name: "Delete all translations" }));
    expect(await screen.findByText(/Your translations are saved here/)).toBeInTheDocument();
  });

  it("has no accessibility violations", async () => {
    engine();
    handlers.translations = () => ({ items: [saved(1, "good morning", "सुप्रभात")], total: 1 });
    await start("Translate");
    await screen.findByText("सुप्रभात");
    expect((await axe(document.body, { rules: { region: { enabled: false } } })).violations).toEqual([]);
  });
});

describe("sorting", () => {
  it("never shows an empty sort box after a search sorted by newest is cleared", async () => {
    engine([clip(1)]);
    const user = await start("Clips");
    await user.type(screen.getByRole("textbox", { name: "Search clips" }), "hall");
    await user.click(screen.getByRole("combobox", { name: "Sort by" }));
    await user.click(await screen.findByRole("option", { name: "Newest first" }));
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(screen.getByRole("combobox", { name: "Sort by" })).toHaveTextContent("Recent");
  });
});

describe("translation", () => {
  it("works out of the box: detects, asks once for the download, then translates offline", async () => {
    engine();
    const packs = [pack("en", "hi"), pack("hi", "en"), pack("es", "en")];
    handlers.language_packs = () => packs;
    handlers.download_pack = (a) => { packs.find((p) => p.from === a.from && p.to === a.to)!.installed = true; return null; };
    const posted: { text: string; packs: { key: string }[] }[] = [];
    vi.stubGlobal("Worker", class {
      onmessage: ((e: unknown) => void) | null = null;
      terminate() {}
      postMessage(m: { id: number; text: string; packs: { key: string }[] }) { posted.push(m); queueMicrotask(() => this.onmessage?.({ data: { id: m.id, result: "नमस्ते" } })); }
    });
    const user = await start("Translate");
    await user.type(await screen.findByRole("textbox", { name: "Text to translate" }), "El tren sale a las ocho de la mañana");
    await user.click(screen.getByRole("combobox", { name: "To" }));
    await user.click(await screen.findByRole("option", { name: "Hindi" }));
    // Spanish to Hindi goes by way of English, so it needs two packs.
    expect(await screen.findByText(/one-time 29 MB download/)).toBeInTheDocument();
    expect(called("download_pack")).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Download and translate" }));
    expect(await screen.findByText("नमस्ते")).toBeInTheDocument();
    expect(called("download_pack")).toEqual([{ from: "es", to: "en" }, { from: "en", to: "hi" }]);
    expect(posted[0]!.packs.map((p) => p.key)).toEqual(["es-en", "en-hi"]);
    expect(called("prepare_translation")).toEqual([]);
    expect(screen.getByText("Works offline.")).toBeInTheDocument();
    vi.unstubAllGlobals();
  });

  it("explains a failed download and lets you try again", async () => {
    engine();
    handlers.download_pack = fail("translation", "The language pack couldn't be downloaded. Check your internet connection and try again.");
    const user = await start("Translate");
    await user.type(await screen.findByRole("textbox", { name: "Text to translate" }), "Hello, how are you doing today my friend?");
    await user.click(screen.getByRole("combobox", { name: "To" }));
    await user.click(await screen.findByRole("option", { name: "Tamil" }));
    await user.click(await screen.findByRole("button", { name: "Download and translate" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("internet connection");
    expect(screen.getByRole("button", { name: "Download and translate" })).toBeEnabled();
  });

  it("shows exactly what will be sent and sends only after approval", async () => {
    engine([], boot({ settings: settings({ translationProvider: "libretranslate" }) }));
    handlers.prepare_translation = (a) => ({ ticket: "t1", provider: "LibreTranslate", host: "localhost:5000", onThisComputer: true, characters: 5, text: a.text, source: a.source, target: a.target });
    handlers.send_translation = () => "hola";
    const user = await start("Translate");
    await user.type(await screen.findByRole("textbox", { name: "Text to translate" }), "hello");
    await user.click(screen.getByRole("button", { name: "Review and translate" }));
    const dialog = await screen.findByRole("dialog", { name: /translator on your computer/ });
    expect(within(dialog).getByText("hello")).toBeInTheDocument();
    expect(called("send_translation")).toEqual([]);
    await user.click(within(dialog).getByRole("button", { name: "Send and translate" }));
    expect(await screen.findByText("hola")).toBeInTheDocument();
    expect(called("send_translation")).toEqual([{ ticket: "t1" }]);
  });
});

describe("navigation and commands", () => {
  it("opens the palette with Ctrl+K and runs a command", async () => {
    engine([clip(1)]);
    const user = await start();
    await user.keyboard("{Control>}k{/Control}");
    await user.type(await screen.findByRole("combobox"), "privacy");
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("heading", { level: 1, name: "Privacy" })).toBeInTheDocument();
    await user.keyboard("{Control>}1{/Control}");
    expect(await screen.findByRole("heading", { level: 1, name: "Overview" })).toBeInTheDocument();
  });

  it("applies the theme and remembers only the look outside the vault", async () => {
    engine();
    const user = await start();
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("radio", { name: "Dark" }));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
    expect(Object.keys(JSON.parse(localStorage.getItem("clipmorph-appearance")!) as object).sort()).toEqual(["accent", "reduceMotion", "theme"]);
  });
});

describe("accessibility", () => {
  for (const page of ["Overview", "Clips", "Collections", "Colours", "Translate", "Privacy"])
    it(`${page} has no axe violations`, async () => {
      engine([clip(1), clip(2, { kind: "code", language: "rust", preview: "fn main() {}" }), clip(3, { kind: "color", colors: ["#69B8AE"], preview: "#69B8AE" })]);
      handlers.colors = () => [{ hex: "#69B8AE", rgb: "rgb(105, 184, 174)", hsl: "hsl(172, 36%, 57%)", name: "teal", clips: 1, fromImages: false, distance: null }];
      handlers.collections = () => [{ id: 1, name: "Work", color: "#69B8AE", smart: false, matchAll: true, rules: [], count: 2 }];
      await start(page);
      await waitFor(() => expect(document.querySelector("main .skeleton")).toBeNull());
      // Contrast needs real rendering; it is covered by theme.test.ts.
      const result = await axe(document.body, { rules: { "color-contrast": { enabled: false }, region: { enabled: false } } });
      expect(result.violations.map((v) => `${v.id}: ${v.nodes[0]?.html}`)).toEqual([]);
    });
});
