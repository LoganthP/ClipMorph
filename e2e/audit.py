"""Presses every control in the real app and checks what each one did.

While it runs, every call from the interface to the engine is recorded. The audit fails if a call is
rejected unexpectedly, or if any of the engine's commands is never reached from the interface.

    python3 e2e/audit.py path/to/ClipMorph [--shots DIR]

Same requirements as run.py, plus xdotool for the native file dialogs and the global shortcut, a
running window manager, and internet access for one language download.
"""
import json, os, re, signal, subprocess, threading, time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import run as e2e
from run import copy, paste, step

ROOT = Path(__file__).parent.parent
COMMANDS = set(re.findall(r'^\s+"([a-z_]+)",', (ROOT / "src-tauri/build.rs").read_text(), re.M))
DIALOG = "[role=dialog],[role=alertdialog]"
opened, calls, translations = e2e.HOME / "opened.txt", [], []

# "The browser": records the link that ClipMorph asks the system to open.
tools = e2e.HOME / "bin"
tools.mkdir()
(tools / "xdg-open").write_text(f'#!/bin/sh\necho "$1" >> {opened}\n')
(tools / "xdg-open").chmod(0o755)


class Server(BaseHTTPRequestHandler):
    """Stands in for a LibreTranslate server on this computer."""
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        translations.append(body)
        out = json.dumps({"translatedText": "Bonjour " + body["q"]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)

    def log_message(self, *_):
        pass


server = HTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()


class Audited(e2e.Window):
    def __init__(self):
        super().__init__()
        self.js("""
          window.__calls = []; const real = window.fetch;
          window.fetch = async (...a) => {
            const url = String(a[0]?.url ?? a[0]);
            const r = await real(...a);
            const m = url.match(/^ipc:\\/\\/localhost\\/(.+)$/);
            if (m) window.__calls.push([decodeURIComponent(m[1]), r.headers.get('Tauri-Response') ?? String(r.status)]);
            return r;
          };
          window.addEventListener('error', e => window.__calls.push(['script-error', e.message]));
          window.addEventListener('unhandledrejection', e => window.__calls.push(['script-error', String(e.reason?.message ?? e.reason)]));""")

    def drain(self):
        new = self.js("return window.__calls.splice(0)")
        calls.extend(map(tuple, new))
        return new

    def ask(self, command, args=None):
        """Reads the engine's own state, to compare with what the screen says."""
        value = e2e.http("POST", f"/session/{self.id}/execute/async", {
            "script": "const f = arguments[2]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(v => f({v}), e => f({e}))",
            "args": [command, args or {}]})
        assert "v" in value, value
        return value["v"]

    def pick(self, label, option):
        self.js("""const e = [...document.querySelectorAll('button[role=combobox]')].find(e => e.offsetParent && e.getAttribute('aria-label') === arguments[0]);
                   e.focus(); e.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true}));""", label)
        time.sleep(0.35)
        found = self.js("""const e = [...document.querySelectorAll('[role=option]')].find(e => e.innerText.trim() === arguments[0]);
                   if (!e) return false; e.focus(); e.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true})); return true;""", option)
        assert found, f"{label} has no option {option!r}"
        time.sleep(0.35)

    def shows(self, label):
        return self.js("return [...document.querySelectorAll('button[role=combobox]')].find(e => e.getAttribute('aria-label') === arguments[0])?.innerText.trim()", label)

    def page(self, name):
        self.click(name, within="header")
        self.wait(lambda: self.js("return document.querySelector('main h1')?.innerText.trim()") == name)
        time.sleep(0.3)

    def submit(self, label):
        self.js("""[...document.querySelectorAll('input')].find(e => e.offsetParent && e.getAttribute('aria-label') === arguments[0]).form.requestSubmit()""", label)
        time.sleep(0.4)

    def passphrase(self, label, value):
        self.type(label, value)


def file_dialog(path, title):
    """Types a path into the system's own file dialog."""
    for _ in range(40):
        ids = subprocess.run(["xdotool", "search", "--name", title], capture_output=True, text=True).stdout.split()
        if ids:
            break
        time.sleep(0.2)
    assert ids, f"the {title!r} dialog never opened"
    subprocess.run(["xdotool", "windowactivate", "--sync", ids[-1]])
    time.sleep(0.4)
    subprocess.run(["xdotool", "key", "ctrl+a"])
    # The first "/" opens the path box, which takes a moment to accept the rest.
    subprocess.run(["xdotool", "type", "/"])
    time.sleep(0.6)
    subprocess.run(["xdotool", "type", "--delay", "12", str(path)[1:]])
    time.sleep(0.5)
    # The dialog completes names as you type, so the first Return may only accept a suggestion.
    for _ in range(3):
        subprocess.run(["xdotool", "key", "Return"])
        time.sleep(0.8)
        if not subprocess.run(["xdotool", "search", "--onlyvisible", "--name", title], capture_output=True, text=True).stdout.split():
            break


def names(w):
    """Controls with no accessible name can't be found by a screen reader, or explained by anyone."""
    return w.js("""return [...document.querySelectorAll('button,a,input,textarea,[role=switch],[role=combobox]')].filter(e => e.offsetParent && e.type !== 'hidden' && e.getAttribute('aria-hidden') !== 'true')
      .filter(e => !(e.getAttribute('aria-label') || e.innerText?.trim() || e.closest('label')?.innerText?.trim() || (e.id && document.querySelector(`label[for="${e.id}"]`)))).map(e => e.outerHTML.slice(0, 120))""")


def audit():
    w = Audited()
    w.wait("Welcome to ClipMorph")
    w.shot("welcome")
    w.click("Get started")
    w.wait("Choose how your vault opens")
    for r in ("This session only", "Use a passphrase", "Unlock with this computer"):
        w.click(r, "radio")
        assert w.js("return document.querySelector('[role=radio][aria-checked=true]').innerText").startswith(r)
    w.click("Create vault")
    w.wait("What should ClipMorph save?")
    w.click("Remember which app it came from", "switch")
    w.pick("Delete old clips after", "1 year")
    w.click("Open ClipMorph")
    w.wait("Your vault is empty")
    s = w.ask("settings")
    assert s["trackSource"] and s["retentionDays"] == 365 and not s["monitoring"], s
    step("first run: Get started, every vault choice, setup answers saved")

    # Overview and the top bar
    w.click("Write a clip")
    w.type("Clip content", "Dear Asha, the hall is booked for Friday. Regards, the committee.")
    w.click("Save clip")
    w.wait("Dear Asha")
    w.click("Quick capture")
    w.wait("Write a clip")
    w.click("Cancel", within=DIALOG)
    copy("https://example.com/rota")
    w.click("Capture clipboard")
    w.wait("example.com")
    w.js("[...document.querySelectorAll('button')].filter(b => b.innerText.trim() === 'Show').at(-1).click()")
    w.wait("Open in browser")
    w.click("Open in browser")
    w.wait(opened.exists)
    assert opened.read_text().strip() == "https://example.com/rota"
    step("capture, write a clip, Show, and open a link in the browser")

    w.page("Overview")
    w.click("Turn on monitoring…")
    w.click("Not now")
    assert not w.ask("settings")["monitoring"]
    w.click("Turn on monitoring…")
    w.click("Turn on monitoring", within=DIALOG)
    w.wait(lambda: w.ask("status")["monitor"] == "active")
    code = "import csv\nfrom pathlib import Path\n\ndef total(path: Path) -> float:\n    # sum what was spent\n    with path.open() as f:\n        return sum(float(r['amount']) for r in csv.DictReader(f) if r['paid'])\n\nif __name__ == \"__main__\":\n    print(total(Path(\"costs.csv\")))\n"
    copy(code)
    copy(".a { color: #24372F; background: #E98F72; }")
    copy("#69B8AE")
    copy(html="<p>Doors open at <b>17:30</b> for volunteers.</p>")
    copy(png=e2e.picture())
    w.wait("1100 × 640")
    w.wait(lambda: w.ask("status")["ocrPending"] == 0, 40)
    w.click("Pause")
    w.wait(lambda: w.ask("status")["monitor"] == "paused")
    w.click("Resume")
    w.wait(lambda: w.ask("status")["monitor"] == "active")
    w.click("Private Mode", "switch")
    w.wait(lambda: w.ask("status")["privateMode"])
    w.click("Private Mode", "switch")
    w.wait(lambda: not w.ask("status")["privateMode"])
    step("monitoring consent, pause, resume and Private Mode")

    seen = w.ask("overview")
    total = seen["total"]
    for label, key in (("Text", "text"), ("Code", "code"), ("Images", "images"), ("Links", "urls"), ("Pinned", "pinned")):
        w.page("Overview")
        w.js("[...document.querySelectorAll('main button')].find(e => new RegExp('^[0-9]+' + arguments[0] + '$').test(e.innerText.replace(/\\s+/g, ''))).click()", label)
        w.wait(f"{seen[key]} clip" if seen[key] else "0 clips")
    w.page("Overview")
    w.click("See all")
    w.wait(f"{total} clips")
    step("every overview count and shelf opens the right clips")

    # Clips: filters, sorting, selection, keyboard
    for chip in ("Text", "Code", "Images", "Links", "Colours", "All"):
        w.click(chip, within="main")
        assert w.js("return [...document.querySelectorAll('main button[aria-pressed=true]')].map(e => e.innerText.trim())") == [chip]
    w.type("Search clips", "hall")
    w.pick("Sort by", "Newest first")
    w.click("Clear search")
    assert w.shows("Sort by") == "Recent", f"sort box shows {w.shows('Sort by')!r}"
    for option in ("Oldest first", "Most used", "Recent"):
        w.pick("Sort by", option)
        assert w.shows("Sort by") == option
    step("search box, clear, type filters and every sort order")

    w.click("Code: import csv")
    w.wait("Python")
    w.click("Pin", within="aside")
    w.wait(lambda: w.ask("overview")["pinned"] == 1)
    w.click("Add to favourites", within="aside")
    w.wait(lambda: w.js("return !!document.querySelector('aside [aria-label=\"Remove from favourites\"]')"))
    w.click("Copy", within="aside")
    time.sleep(0.6)
    assert "sum what was spent" in paste()
    w.click("Hide details")
    w.click("Show details")
    w.wait(lambda: w.js("return !!document.querySelector('aside[aria-label=\"Clip details\"] h2')"))
    w.click("Pinned", within="main")
    w.wait("1 clip")
    w.click("Pinned", within="main")
    w.click("Favourites", within="main")
    w.wait("1 clip")
    w.click("Clear filters")
    w.wait(lambda: f"{w.ask('overview')['total']} clips" in w.text())
    step("pin, favourite, copy, hide and show details, clear filters")

    w.page("Collections")
    w.click("New collection")
    w.type("Name", "Festival")
    w.click("#E98F72", "radio")
    w.click("Create")
    w.wait("Festival")
    w.click("New smart collection")
    w.type("Name", "Useful code")
    w.click("Add rule")
    w.js("document.querySelectorAll('[aria-label=\"Remove rule\"]')[1].click()")
    w.pick("Match", "any rule")
    w.click("Create")
    w.wait("Type is code")
    w.click("More for Useful code")
    w.click("Move up")
    w.wait(lambda: w.ask("collections")[0]["name"] == "Useful code")
    w.click("More for Useful code")
    w.click("Move down")
    w.wait(lambda: w.ask("collections")[0]["name"] == "Festival")
    w.click("More for Useful code")
    w.click("Edit…")
    w.type("Name", "Python")
    w.click("Save", within=DIALOG)
    w.wait("Python")
    step("collections: create, rules, reorder, edit")

    w.click("Festival", within="main")
    w.wait("Nothing matches")
    w.click("Clear filters")
    w.click("Code: import csv")
    w.click("Add to collection")
    w.click("Festival", "menuitem")
    w.wait(lambda: next(c for c in w.ask("collections") if c["name"] == "Festival")["count"] == 1)
    w.click("Add tag", within="aside")
    w.type("Tag name", "budget")
    w.submit("Tag name")
    w.wait(lambda: [t["name"] for t in w.ask("tags")] == ["budget"])
    w.key("Escape")
    w.wait(lambda: w.js("return !!document.querySelector('[aria-label=\"Remove tag budget\"]')"))
    w.click("Filters", within="main")
    w.pick("Collection", "Festival")
    w.wait("1 clip")
    w.click("budget", within="[data-radix-popper-content-wrapper]")
    w.js("""const e = document.querySelector('input[type=date]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, '2020-01-01'); e.dispatchEvent(new Event('input', {bubbles: true}))""")
    w.wait("Filters (3)")
    w.wait("1 clip")
    w.key("Escape")
    w.click("Stop filtering by Festival")
    w.click("Stop filtering by budget")
    w.click("Clear filters")
    step("move to a collection, tag, and filter by collection, tag and date")

    w.js("document.querySelector('[aria-label^=\"Clip list\"]').focus()")
    before = w.ask("overview")["total"]
    w.key("Home")
    w.key("ArrowDown")
    w.key(" ")
    w.wait("1 clip")
    w.key("Escape")
    w.key("a", ctrl=True)
    w.wait(lambda: w.js("return document.querySelector('[role=toolbar] span')?.innerText") == f"{before} clips")
    for action, field in (("Pin", "pinned"), ("Favourite", "favourite")):
        w.click(action, within="[role=toolbar]")
    w.wait(lambda: w.ask("overview")["pinned"] == before)
    w.click("Tag", within="[role=toolbar]")
    w.type("Tag name", "everything")
    w.submit("Tag name")
    w.wait(lambda: any(t["count"] == before for t in w.ask("tags")))
    w.key("Escape")
    w.click("Move", within="[role=toolbar]")
    w.click("Remove from collection")
    w.wait(lambda: next(c for c in w.ask("collections") if c["name"] == "Festival")["count"] == 0)
    w.click("Clear", within="[role=toolbar]")
    w.wait(lambda: not w.js("return !!document.querySelector('[role=toolbar]')"))
    w.key("Home", target="document.querySelector('[aria-label^=\"Clip list\"]')")
    w.key("p", target="document.querySelector('[aria-label^=\"Clip list\"]')")
    w.wait(lambda: w.ask("overview")["pinned"] == before - 1)
    w.key("Delete", target="document.querySelector('[aria-label^=\"Clip list\"]')")
    w.wait("Delete this clip?")
    w.click("Cancel", within=DIALOG)
    assert w.ask("overview")["total"] == before
    w.key("Delete", target="document.querySelector('[aria-label^=\"Clip list\"]')")
    w.wait("Delete this clip?")
    w.click("Delete", within=DIALOG)
    w.wait(lambda: w.ask("overview")["total"] == before - 1)
    step("keyboard, multi-select toolbar, delete with confirmation")

    copy(png=e2e.picture())
    w.wait(lambda: w.ask("overview")["images"] == 1)
    w.wait(lambda: w.ask("status")["ocrPending"] == 0, 40)
    w.click("Image: Image")
    w.wait("Harbour festival")
    w.click("Copy text", within="aside")
    time.sleep(0.6)
    assert "festival" in paste()
    w.js("[...document.querySelectorAll('aside button')].find(e => /^Copy #/.test(e.getAttribute('aria-label') ?? '')).click()")
    time.sleep(0.6)
    assert re.fullmatch(r"#[0-9A-F]{6}", paste())
    step("image details: copy recognised text and palette colours")

    w.click("Images", within="main")
    w.click("All", within="main")
    w.type("Search clips", "Doors")
    w.click("Formatted text: Doors") if w.js("return [...document.querySelectorAll('button')].some(e => (e.getAttribute('aria-label') ?? '').startsWith('Formatted text: Doors'))") else w.js("[...document.querySelectorAll('main [aria-label*=\"Doors open\"]')][0].click()")
    w.wait("Copy plain text")
    w.click("Copy plain text")
    time.sleep(0.6)
    assert paste().strip() == "Doors open at 17:30 for volunteers."
    w.type("Search clips", "")
    step("formatted text: copy as plain text")

    # Colours
    w.page("Colours")
    w.click("From images", "radio") if w.js("return !!document.querySelector('main [role=radio]')") else w.click("From images")
    w.wait("colours")
    w.click("Everything")
    w.type("Search colours", "#6ABAB0")
    w.wait("Difference")
    w.js("""const e = document.querySelector('input[type=range]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, 40); e.dispatchEvent(new Event('input', {bubbles: true}))""")
    w.wait("Nearly identical")
    w.type("Search colours", "")
    for kind in ("Neighbours", "Opposite", "Triad", "Shades"):
        w.click(kind)
    w.click("Copy CSS")
    time.sleep(0.6)
    assert paste().strip().startswith((":root", "--"))
    w.click("Best")
    w.wait("Passes")
    w.click("Find similar colours")
    w.wait(lambda: w.js("return document.querySelector('[aria-label=\"Search colours\"]').value").startswith("#"))
    step("colours: source, similarity, palettes, copy CSS, contrast, similar")

    # Collections clean-up and tags
    w.page("Collections")
    w.click("Edit tag everything")
    w.type("Name", "all")
    w.click("Save", within=DIALOG)
    w.wait(lambda: "all" in [t["name"] for t in w.ask("tags")])
    w.click("Delete tag all")
    w.click("Delete tag", within=DIALOG)
    w.wait(lambda: "all" not in [t["name"] for t in w.ask("tags")])
    w.click("More for Festival")
    w.click("Delete…")
    w.click("Delete collection", within=DIALOG)
    w.wait(lambda: len(w.ask("collections")) == 1)
    for name in ("One", "Two", "Three"):
        w.click("New collection")
        w.type("Name", name)
        w.click("Create")
        w.wait(name)
    w.click("Edit or rename Two")
    w.type("Name", "Second")
    w.click("Save", within=DIALOG)
    w.wait("Second")
    w.click("Delete Second")
    w.click("Delete collection", within=DIALOG)
    w.wait(lambda: len(w.ask("collections")) == 3)
    w.js("document.querySelector('[aria-label=\"Select One\"]').click()")
    time.sleep(0.2)
    w.shot("collections-select")
    w.click("Delete selected")
    w.click("Delete 1 collection", within=DIALOG)
    w.wait(lambda: len(w.ask("collections")) == 2)
    w.click("Delete all…")
    w.click("Delete all collections", within=DIALOG)
    w.wait(lambda: w.ask("collections") == [])
    step("collections: rename, delete one, delete selected, delete all")
    step("rename and delete tags, delete a collection")

    # Command palette and shortcuts
    for key, page in zip("123456", ("Overview", "Clips", "Collections", "Colours", "Translate", "Privacy")):
        w.key(key, ctrl=True)
        w.wait(lambda: w.js("return document.querySelector('header [aria-current=page]')?.innerText.trim()") == page)
    w.key(",", ctrl=True)
    w.wait("Open when I sign in")
    w.key("n", ctrl=True)
    w.wait("Type or paste anything")
    w.key("Escape")
    time.sleep(0.4)
    w.key("k", ctrl=True)
    w.type("Search clips and commands", "asha")
    w.wait("Clips")
    time.sleep(0.4)
    w.key("Enter", target="document.querySelector('[role=combobox][aria-controls=palette-list]')")
    w.wait(lambda: w.js("return document.querySelector('[aria-label=\"Search clips\"]')?.value") == "asha")
    w.key("k", ctrl=True)
    w.wait("Recent searches")
    w.type("Search clips and commands", "dark theme")
    w.wait("Use dark theme")
    w.key("Enter", target="document.querySelector('[role=combobox][aria-controls=palette-list]')")
    w.wait(lambda: w.ask("settings")["theme"] == "dark")
    w.type("Search clips", "")
    step("keyboard shortcuts and the command palette")

    # Settings: every switch, select and segment is pressed and read back from the engine
    w.page("Settings")
    for label, key in (("Keep formatting", "captureRichText"), ("Capture images automatically", "captureImages"), ("Read text in new images", "ocrAutomatic"),
                       ("When something is held back", "notifySensitive"), ("When a clip is saved automatically", "notifyCaptured"),
                       ("Also use system notifications", "notifySystem"), ("Reduce motion", "reduceMotion"), ("Save translation history", "keepTranslations"), ("Keep running in the tray", "continueInTray")):
        for _ in range(2):
            was = w.ask("settings")[key]
            w.click(label, "switch")
            w.wait(lambda: w.ask("settings")[key] != was)
    autostart = lambda: [p for p in (e2e.HOME / ".config/autostart").glob("*") if "lip" in p.name]
    w.click("Open when I sign in", "switch")
    w.wait(lambda: autostart())
    w.click("Open when I sign in", "switch")
    w.wait(lambda: not autostart())
    for label, key, values in (("Theme", "theme", ("Light", "System", "Dark", "Light")), ("List density", "density", ("Compact", "Comfortable"))):
        for v in values:
            w.click(v, within="main")
            w.wait(lambda: w.ask("settings")[key] == v.lower())
    for accent in ("coral", "sage", "forest", "teal"):
        w.click(accent, "radio")
        w.wait(lambda: w.ask("settings")["accent"] == accent)
    for label, option, key, value in (("Largest text to save", "4 MB", "maxTextKb", 4096), ("Largest image to save", "20 MP", "maxImageMegapixels", 20)):
        w.pick(label, option)
        w.wait(lambda: w.ask("settings")[key] == value)
    w.click("Check again") if "Check again" in w.text() else None
    for name in ("Appearance", "Clipboard", "Images and text", "Translation", "Notifications", "Storage", "Shortcuts", "About", "General"):
        w.click(name, within="nav[aria-label='Settings sections']")
    step("every setting changes in the engine, including launch at login")

    w.js("[...document.querySelectorAll('button')].find(e => e.innerText === 'Not set').click(); ")
    w.js("""const e = [...document.querySelectorAll('button')].find(e => e.innerText === 'Press the keys…'); e.focus();
            e.dispatchEvent(new KeyboardEvent('keydown', {key: 'j', code: 'KeyJ', ctrlKey: true, altKey: true, bubbles: true, cancelable: true}))""")
    w.wait(lambda: w.ask("settings")["globalShortcut"] == "Control+Alt+J")
    win = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^ClipMorph$"], capture_output=True, text=True).stdout.split()[-1]
    subprocess.run(["xdotool", "windowminimize", win])
    time.sleep(0.7)
    subprocess.run(["xdotool", "key", "ctrl+alt+j"])
    time.sleep(1)
    front = subprocess.run(["xdotool", "getactivewindow", "getwindowname"], capture_output=True, text=True).stdout.strip()
    assert front == "ClipMorph", f"the shortcut left {front!r} in front"
    w.click("Remove", within="#general")
    w.wait(lambda: w.ask("settings")["globalShortcut"] == "")
    step("a system-wide shortcut brings the window back")

    # Translation: own server, then the built-in translator
    w.pick("Translator", "My LibreTranslate server")
    w.type("Server address", f"http://127.0.0.1:{server.server_port}")
    w.submit("Server address")
    w.wait(lambda: str(server.server_port) in w.ask("settings")["translationUrl"])
    w.type("Key", "local-test-key")
    w.js("[...document.querySelectorAll('#translation form')].at(-1).requestSubmit()")
    w.wait("A key is saved.")
    w.page("Translate")
    w.type("Text to translate", "the hall is booked")
    w.pick("To", "French")
    w.click("Review and translate")
    w.wait("Send this to the translator on your computer?")
    assert not translations, "nothing may be sent before it is approved"
    w.click("Send and translate")
    w.wait("Bonjour the hall is booked")
    assert translations[0]["q"] == "the hall is booked" and translations[0]["api_key"] == "local-test-key"
    w.page("Settings")
    w.click("Remove", within="#translation")
    w.wait(lambda: not w.ask("has_translation_key"))
    w.pick("Translator", "Built in (offline)")
    step("own translation server: address, key, approval, result, key removal")

    w.page("Translate")
    w.type("Text to translate", "The hall is booked for Friday.")
    w.wait("Detected: English")
    w.pick("To", "Hindi")
    w.wait("one-time")
    w.click("Download and translate")
    w.click("Cancel", within="main")
    w.wait(lambda: "Download and translate" in w.text())
    assert not any(p["installed"] for p in w.ask("language_packs"))
    w.click("Download and translate")
    out = lambda: w.js("return document.querySelector('span[lang]')?.innerText ?? ''")
    w.wait(lambda: any("\u0900" <= c <= "\u097f" for c in out()), 90)
    hindi = out()
    w.click("Copy", within="main")
    time.sleep(0.6)
    assert paste() == hindi
    had = w.ask("overview")["total"]
    w.click("Save as clip")
    w.wait(lambda: w.ask("overview")["total"] == had + 1)
    kept = lambda: w.ask("translations", {"search": "", "offset": 0, "limit": 50})
    w.wait(lambda: kept()["total"] == 2)  # this one and the one from the user's own server
    assert kept()["items"][0]["result"] == hindi
    w.js("document.querySelector('[aria-label=\"Translation history\"]').scrollIntoView()")
    w.shot("translation-history")
    w.type("Search translations", "bonjour")
    w.wait(lambda: w.js("return document.querySelectorAll('[aria-label=\"Translation history\"] li').length") == 1)
    w.click("Copy translation")
    time.sleep(0.6)
    assert paste() == "Bonjour the hall is booked"
    w.click("Open again")
    w.wait(lambda: w.js("return document.querySelector('textarea').value") == "the hall is booked")
    w.click("Delete translation")
    w.click("Cancel", within=DIALOG)
    w.click("Delete translation")
    w.click("Delete translation", within=DIALOG)
    w.wait(lambda: kept()["total"] == 1)
    w.type("Search translations", "")
    w.wait("Hindi")
    w.click("Open again")
    w.click("Swap languages")
    w.wait(lambda: w.js("return document.querySelector('textarea').value") == hindi)
    w.page("Settings")
    w.click("Remove English to Hindi")
    w.wait(lambda: not any(p["installed"] for p in w.ask("language_packs")))
    w.page("Translate")
    w.js("document.querySelector('[role=checkbox][aria-label=\"Select every translation shown\"]').click()")
    w.click("Delete selected")
    w.click("Delete translation", within=DIALOG)
    w.wait(lambda: kept()["total"] == 0)
    for text in ("one", "two"):
        w.ask("save_translation", {"translation": {"source": text, "result": text, "from": "en", "to": "hi"}})
    w.page("Privacy")
    w.click("Delete all…")
    w.click("Delete all translations", within=DIALOG)
    w.wait(lambda: kept()["total"] == 0)
    step("translation history: saved, searched, copied, reopened, deleted singly, in bulk and entirely")
    step("built-in translator: cancel, download, translate, copy, save, swap, remove")

    # Privacy
    w.page("Privacy")
    w.type("App to exclude", "KeePassXC")
    w.submit("App to exclude")
    w.wait(lambda: w.ask("excluded_apps") == ["KeePassXC"])
    w.click("Stop excluding KeePassXC")
    w.wait(lambda: w.ask("excluded_apps") == [])
    rules = w.ask("bootstrap")["rules"]
    for r in rules:
        for _ in range(2):
            was = dict(w.ask("settings")["sensitiveOverrides"]).get(r["id"], r["onByDefault"])
            w.click(r["label"], "switch")
            w.wait(lambda: dict(w.ask("settings")["sensitiveOverrides"]).get(r["id"], r["onByDefault"]) != was)
    w.type("Pattern name", "Staff number")
    w.type("Pattern", "[")
    w.submit("Pattern")
    w.wait(lambda: w.js("return !!document.querySelector('main [role=alert]')"))
    w.type("Pattern", "EMP-\\d{5}")
    w.submit("Pattern")
    w.wait(lambda: len(w.ask("custom_rules")) == 1)
    w.type("Text to test", "badge EMP-12345")
    w.wait("Staff number")
    w.click("Staff number", "switch")
    w.wait(lambda: not w.ask("custom_rules")[0]["enabled"])
    w.click("Delete Staff number")
    w.wait(lambda: w.ask("custom_rules") == [])
    w.click("Hold back things that look secret", "switch")
    w.click("Cancel", within=DIALOG)
    assert w.ask("settings")["protectSensitive"]
    step(f"exclusions, all {len(rules)} secret detectors, own patterns, detection test")

    copy("STRIPE_KEY=sk_live_51HxQ2eLkdIwHu7ixT")
    w.wait("1 to review")
    w.click("1 to review")
    w.js("document.querySelector('[role=dialog] input[type=checkbox]').click()")
    w.wait("Unticked items are shown")
    w.click("Keep original…")
    w.click("No", within=DIALOG)
    w.click("Discard", within=DIALOG)
    w.wait(lambda: w.ask("reviews") == [])
    step("secret review: unmask, keep, back out, discard")

    w.click("Keep an event history", "switch")
    w.wait(lambda: w.ask("settings")["diagnostics"])
    w.click("Show report")
    w.wait("This is everything it contains.")
    w.click("Copy report")
    time.sleep(0.6)
    assert "Asha" not in paste() and "ClipMorph" in paste()
    w.key("Escape")
    time.sleep(0.4)

    backup = e2e.HOME / "saved.clipmorph-backup"
    count = w.ask("overview")["total"]
    w.click("Back up…")
    w.type("Backup passphrase", "a long backup phrase")
    w.type("Repeat it", "something else here")
    w.click("Choose where to save")
    w.wait("don't match")
    w.type("Repeat it", "a long backup phrase")
    w.click("Choose where to save")
    file_dialog(backup, "ackup")
    w.wait("Backup saved", 30)
    files = list(e2e.HOME.glob("saved*"))
    assert files and b"Asha" not in files[0].read_bytes()
    w.click("Keep pinned and favourites")
    w.click("Clear history", within=DIALOG)
    w.wait("deleted")
    w.click("Clear everything")
    w.click("Clear history", within=DIALOG)
    w.wait(lambda: w.ask("overview")["total"] == 0)
    w.click("Restore…")
    w.type("Backup passphrase", "a long backup phrase")
    w.click("Choose backup")
    file_dialog(files[0], "ackup")
    w.wait("restored", 30)
    assert w.ask("overview")["total"] == count
    step("report, encrypted backup, clear history, restore, through the system's file dialogs")

    w.click("Re-encrypt…")
    w.click("Re-encrypt", within=DIALOG)
    w.wait("re-encrypted with a new key", 30)
    w.click("Change…")
    w.type("New passphrase", "a long vault phrase")
    w.type("Repeat it", "a long vault phrase")
    w.click("Save", within=DIALOG)
    w.wait("Opens with your passphrase", 30)
    w.pick("Lock when idle", "After 5 minutes")
    w.wait(lambda: w.ask("settings")["autoLockMinutes"] == 5)
    w.js("[...document.querySelectorAll('main button')].filter(e => /recent searches|Clear$/i.test(e.innerText + (e.ariaLabel ?? ''))).at(-1).click()")
    time.sleep(0.5)
    w.click("Lock now")
    w.wait("Your vault is locked")
    w.type("Passphrase", "wrong phrase here")
    w.click("Unlock")
    w.wait(lambda: w.js("return !!document.querySelector('[role=alert]')"), 20)
    w.drain()
    w.type("Passphrase", "a long vault phrase")
    w.click("Unlock")
    w.wait("Recent", 20)
    assert w.ask("overview")["total"] == count
    step("re-encrypt, switch to a passphrase, idle lock, wrong and right passphrase")

    w.page("Clips")
    w.shot("clips-delete-all")
    w.type("Search clips", "Asha")
    w.wait("1 clip")
    w.click("Delete these…")
    w.click("Keep pinned and favourites", "switch")
    w.click("Delete 1 clip")
    w.wait(lambda: w.ask("overview")["total"] == count - 1)
    w.type("Search clips", "")
    w.page("Overview")
    w.click("Delete all…")
    w.shot("delete-all")
    w.click("Cancel", within=DIALOG)
    assert w.ask("overview")["total"] == count - 1
    pinned = w.ask("overview")["pinned"]
    w.click("Delete all…")
    w.click("Delete all others", within=DIALOG)
    w.wait(lambda: w.ask("overview")["total"] < count - 1)
    assert w.ask("overview")["pinned"] == pinned
    step("delete what a search shows, and delete all but pinned from Overview")

    # A second image is queued and cancelled before it is read
    w.page("Clips")
    w.js("""window.__stop = setInterval(() => { const b = [...document.querySelectorAll('aside button')].find(b => b.innerText.trim() === 'Cancel'); if (b) { b.click(); clearInterval(window.__stop); } }, 5)""")
    w.page("Settings")
    w.click("Read text in new images", "switch")
    w.page("Clips")
    from PIL import Image, ImageDraw
    import io
    im = Image.new("RGB", (3200, 2400), "white")
    d = ImageDraw.Draw(im)
    for y in range(60):
        d.text((40, 30 + y * 38), "Harbour festival volunteers lighting stage crew budget " * 7, fill="black", font_size=26)
    buf = io.BytesIO()
    im.save(buf, "PNG")
    copy(png=buf.getvalue())
    w.wait(lambda: w.ask("overview")["images"] >= 1 and w.js("return !!document.querySelector('main [aria-label^=\"Image: \"]')"))
    w.js("document.querySelector('main [aria-label^=\"Image: \"]').click()")
    w.wait("Not read yet.")
    w.click("Read text", within="aside")
    w.wait("Reading was cancelled.", 40)
    step("reading text in an image can be started and cancelled")

    unnamed = []
    for page in ("Overview", "Clips", "Collections", "Colours", "Translate", "Privacy", "Settings"):
        w.page(page)
        unnamed += [(page, n) for n in names(w)]
    assert not unnamed, unnamed
    step("every control on every page has a name")

    w.click("Status:")
    w.click("Lock vault")
    w.wait("Your vault is locked")
    w.click("Can't open this vault?")
    w.click("Erase vault", within=DIALOG)
    w.wait("Choose how your vault opens")
    assert "Get started" not in w.text(), "the welcome is for the first run only"
    w.click("This session only", "radio")
    w.click("Create vault")
    w.wait("What should ClipMorph save?")
    w.click("Open ClipMorph")
    w.wait("Your vault is empty")
    step("erase the vault and start again; the welcome doesn't return")
    w.drain()
    w.quit()


def main():
    env = {**os.environ, "HOME": str(e2e.HOME), "TAURI_WEBVIEW_AUTOMATION": "true", "PATH": f"{tools}:{os.environ['PATH']}"}
    for v in ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"):
        env.pop(v, None)
    driver = subprocess.Popen(["WebKitWebDriver", f"--port={e2e.PORT}"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    time.sleep(1)
    try:
        audit()
    finally:
        os.killpg(driver.pid, signal.SIGTERM)
        subprocess.run(["pkill", "-f", e2e.APP])
    ours = [(c, r) for c, r in calls if not c.startswith("plugin:")]
    reached = {c for c, _ in ours}
    failed = {}
    for c, r in ours:
        if r not in ("ok", "200"):
            failed[c] = failed.get(c, 0) + 1
    print(f"     {len(ours)} calls, {len(reached & COMMANDS)} of {len(COMMANDS)} commands reached, refused: {failed}")
    # The tray menu quits the app directly, so the interface has no button for it.
    COMMANDS.discard("quit")
    assert not (COMMANDS - reached), f"never reached from the interface: {sorted(COMMANDS - reached)}"
    # Refused on purpose above: an invalid pattern, a cancelled download, and a wrong passphrase.
    assert set(failed) <= {"save_custom_rule", "download_pack", "unlock"}, failed
    step("every engine command is reached from the interface; no unexpected refusal")
    print(f"\n{len(e2e.passed)} audit checks passed")


main()
