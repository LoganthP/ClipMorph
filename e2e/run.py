"""End-to-end test of the real desktop app on Linux/X11.

Drives the actual window through WebKitWebDriver while a separate process (xclip) plays the part of
"another app" copying things. Needs an X display, a D-Bus session with an unlocked Secret Service,
xclip, wmctrl, tesseract, Pillow and webkit2gtk-driver. With strace installed it also
proves that the app never contacts another computer.

    python3 e2e/run.py path/to/ClipMorph [--shots DIR]
"""
import base64, io, json, os, shutil, signal, subprocess, sys, tempfile, time, urllib.request
from pathlib import Path

APP = str(Path(sys.argv[1]).resolve())
SHOTS = Path(sys.argv[sys.argv.index("--shots") + 1]) if "--shots" in sys.argv else None
HOME = Path(tempfile.mkdtemp(prefix="clipmorph-e2e-"))
PORT = 4478
passed: list[str] = []


def http(method, path, body=None):
    req = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", method=method,
                                 data=None if body is None else json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.load(r)["value"]
    except urllib.error.HTTPError as e:
        raise RuntimeError(e.read().decode()[:600]) from None


class Window:
    def __init__(self):
        caps = {"alwaysMatch": {"webkitgtk:browserOptions": {"binary": APP, "args": []}}}
        self.id = http("POST", "/session", {"capabilities": caps})["sessionId"]

    def js(self, code, *args):
        return http("POST", f"/session/{self.id}/execute/sync", {"script": code, "args": list(args)})

    def quit(self):
        http("DELETE", f"/session/{self.id}")

    def text(self):
        return self.js("return document.body.innerText")

    def wait(self, what, seconds=12):
        end = time.time() + seconds
        while time.time() < end:
            if (what() if callable(what) else what in self.text()):
                return
            time.sleep(0.1)
        if SHOTS:
            self.shot("failure")
        raise AssertionError(f"timed out waiting for {what!r}\n--- page ---\n{self.text()[:1500]}")

    def click(self, name, role=None, within="body"):
        """Clicks by accessible name, the way a person or screen reader would find it."""
        press = lambda: self.js("""
          const [name, role, within] = arguments;
          const label = e => (e.getAttribute('aria-label') || e.innerText || '').trim();
          const all = [...(document.querySelector(within)?.querySelectorAll('button,[role=menuitem],[role=option],[role=switch],[role=radio],[role=menuitemcheckbox],a') ?? [])]
            .filter(e => e.offsetParent !== null && !e.disabled && (!role || e.getAttribute('role') === role));
          const e = all.find(e => label(e) === name) || all.find(e => label(e).startsWith(name));
          if (!e) return false;
          e.scrollIntoView({block: 'center'});
          const o = {bubbles: true, cancelable: true, button: 0, pointerType: 'mouse', isPrimary: true};
          e.dispatchEvent(new PointerEvent('pointerdown', o)); e.dispatchEvent(new PointerEvent('pointerup', o)); e.click();
          return true;""", name, role, within)
        end = time.time() + 6
        while not (found := press()) and time.time() < end:
            time.sleep(0.1)
        assert found, f"no control called {name!r}\n" + " | ".join(self.js("return [...document.querySelectorAll('button,[role=menuitem],[role=option]')].filter(e => e.offsetParent).map(e => (e.getAttribute('aria-label') || e.innerText || '?').trim())"))
        time.sleep(0.25)

    def type(self, label, value):
        ok = self.js("""
          const e = [...document.querySelectorAll('input,textarea')].find(e => e.offsetParent !== null &&
            (e.getAttribute('aria-label') === arguments[0] || document.querySelector(`label[for="${e.id}"]`)?.innerText === arguments[0]));
          if (!e) return false;
          const proto = e.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
          Object.getOwnPropertyDescriptor(proto, 'value').set.call(e, arguments[1]);
          e.dispatchEvent(new Event('input', {bubbles: true})); e.focus(); return true;""", label, value)
        assert ok, f"no field called {label!r}"
        time.sleep(0.35)

    def key(self, key, ctrl=False, shift=False, target="document.activeElement"):
        self.js(f"({target} || document.body).dispatchEvent(new KeyboardEvent('keydown', {{key: arguments[0], ctrlKey: arguments[1], shiftKey: arguments[2], bubbles: true, cancelable: true}}))", key, ctrl, shift)
        time.sleep(0.3)

    def shot(self, name):
        if SHOTS:
            time.sleep(0.45)
            SHOTS.mkdir(parents=True, exist_ok=True)
            (SHOTS / f"{name}.png").write_bytes(base64.b64decode(http("GET", f"/session/{self.id}/screenshot")))


def copy(text=None, *, png=None, html=None):
    """Another application copying something."""
    kind = ["-t", "image/png"] if png else ["-t", "text/html"] if html else []
    data = png or (html or text).encode()
    subprocess.run(["xclip", "-selection", "clipboard", "-i", *kind], input=data, check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.45)


def paste():
    return subprocess.run(["xclip", "-selection", "clipboard", "-o"], capture_output=True, timeout=5).stdout.decode()


def step(name):
    passed.append(name)
    print(f"ok   {name}", flush=True)


def picture():
    from PIL import Image, ImageDraw, ImageFont
    im = Image.new("RGB", (1100, 640), "#F7F5EF")
    d = ImageDraw.Draw(im)
    font = lambda s: ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", s)
    d.rectangle((0, 0, 1100, 190), fill="#2F4B7C")
    d.rectangle((60, 260, 520, 580), fill="#F2A541")
    d.rectangle((580, 260, 1040, 580), fill="#D45D79")
    d.text((60, 62), "Harbour festival budget", font=font(54), fill="#F7F5EF")
    d.text((92, 300), "Lighting", font=font(40), fill="#1c2d26")
    d.text((612, 300), "Stage crew", font=font(40), fill="#1c2d26")
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


def main():
    env = {**os.environ, "HOME": str(HOME), "TAURI_WEBVIEW_AUTOMATION": "true"}
    for v in ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"):
        env.pop(v, None)
    # strace follows the driver into the app and every web view process it starts.
    trace = HOME.parent / f"{HOME.name}.connect"
    tracer = ["strace", "-f", "-qq", "-e", "trace=connect,sendto", "-e", "signal=none", "-o", str(trace)] if shutil.which("strace") else []
    driver = subprocess.Popen([*tracer, "WebKitWebDriver", f"--port={PORT}"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              start_new_session=True)
    time.sleep(1)
    try:
        run()
    finally:
        os.killpg(driver.pid, signal.SIGTERM)  # strace and the driver it started
        driver.wait(timeout=10)
        subprocess.run(["pkill", "-f", APP])
        shutil.rmtree(HOME, ignore_errors=True)
    if tracer:
        inet = [l for l in trace.read_text().splitlines() if "sa_family=AF_INET" in l]
        outside = [l for l in inet if '"127.' not in l and '"::1"' not in l]
        trace.unlink()
        assert not outside, "network use:\n" + "\n".join(outside[:5])
        step("no connection to any other computer during the whole run (system-call trace)")
    print(f"\n{len(passed)} end-to-end checks passed")


def vault_files():
    return [p for p in HOME.rglob("*") if p.is_file() and ("vault" in p.name)]


def run():
    copy("copied before ClipMorph ever started")
    w = Window()
    w.wait("Welcome to ClipMorph")
    w.click("Get started")
    w.wait("Choose how your vault opens")
    assert not vault_files(), "no vault may exist before the user creates one"
    w.shot("onboarding")
    w.click("Create vault")
    w.wait("What should ClipMorph save?")
    copy("copied during setup")
    w.click("Open ClipMorph")
    w.wait("Your vault is empty")
    assert "Not monitoring" in w.text()
    step("first run: nothing captured, monitoring off")
    w.shot("empty")

    copy("Train to Mysuru leaves at 08:15, platform 2")
    time.sleep(1)
    assert "Your vault is empty" in w.text()
    w.click("Capture clipboard")
    w.wait("Train to Mysuru leaves at 08:15, platform 2")
    step("manual capture saves the clipboard")

    w.click("Turn on monitoring…")
    w.wait("Save what you copy automatically?")
    w.click("Turn on monitoring")
    w.wait(lambda: "Clips are saved only" not in w.text())
    copy("Book the harbour hall for the spring festival. Ask Priya about the lighting quote before Friday.")
    w.wait("Book the harbour hall")
    step("automatic capture after explicit consent")

    copy("export async function loadPalette(id: string): Promise<Palette> {\n  const response = await fetch(`/api/palettes/${id}`);\n  if (!response.ok) throw new Error(\"Palette not found\");\n  return response.json();\n}")
    copy(".banner {\n  color: #24372F;\n  background: rgb(233, 143, 114);\n  border-color: hsl(172, 36%, 57%);\n}")
    copy("https://github.com/tauri-apps/tauri/releases")
    copy("#69B8AE")
    copy("SELECT venue, SUM(amount) AS total FROM costs WHERE year = 2026 GROUP BY venue ORDER BY total DESC;")
    copy("git switch -c feature/clip-search\ngit push -u origin feature/clip-search")
    copy(html="<h2>Volunteer rota</h2><p>Doors open at <b>17:30</b>. See the <a href='https://example.com/rota'>full rota</a>.</p><script>document.title='pwned'</script>")
    copy(png=picture())
    w.wait("1100 × 640")
    w.click("Clips")
    w.wait("clips")
    step("text, code, CSS, link, colour, SQL and image all captured")

    copy("STRIPE_KEY=sk_live_51HxQ2eLkdIwHu7ixT")
    w.wait("1 to review")
    assert "51HxQ2eL" not in w.text()
    w.click("1 to review")
    w.wait("This looks like a secret")
    w.shot("secret-review")
    w.click("Save masked copy")
    w.wait(lambda: "to review" not in w.text())
    w.type("Search clips", "STRIPE_KEY")
    w.wait("***************")
    w.type("Search clips", "51HxQ2eL")
    w.wait("Nothing matches")
    step("secret held back, reviewed, saved only masked")

    w.type("Search clips", "palette")
    w.wait("loadPalette")
    w.type("Search clips", "festivl")
    w.wait("spelled similarly")
    w.wait("Book the harbour hall")
    w.type("Search clips", "type:code venue")
    w.wait("SELECT venue")
    step("search: words, typos and operators")
    w.type("Search clips", "stage crew")
    w.wait("1100 × 640", 40)
    step("image found by the text inside it (OCR)")
    w.click("Image: Image")
    w.wait("Text in this image")
    w.wait("Harbour festival")
    w.shot("image-details")

    w.type("Search clips", "")
    w.click("Code: export async")
    w.wait("TypeScript")
    w.shot("clips")
    w.click("Copy", within="aside")
    time.sleep(0.6)
    assert "loadPalette" in paste(), paste()
    step("copying back puts the original on the system clipboard")

    w.type("Search clips", "rota")
    time.sleep(0.5)
    assert w.js("return document.title") == "ClipMorph", "clipboard HTML ran a script"
    step("clipboard HTML can't run scripts")
    w.type("Search clips", "")

    for name in ("Colours", "Collections", "Translate", "Privacy"):
        w.click(name)
        w.wait(lambda: w.js("return document.querySelector('main h1')?.innerText") == name)
        if name == "Colours":
            w.type("Search colours", "#6ABAB0")
            w.wait("Difference")
            w.wait("#69B8AE")
            step("similar colours found perceptually")
            w.type("Search colours", "")
        if name == "Collections":
            w.click("New smart collection")
            w.wait("Include clips that match")
            w.type("Name", "Code to keep")
            w.click("Create")
            w.wait("Type is code")
            step("smart collection fills itself")
        w.shot(name.lower())
    step("every workspace opens")

    w.click("Settings")
    w.wait("Appearance")
    w.click("Dark", "radio")
    w.wait(lambda: w.js("return document.documentElement.dataset.theme") == "dark")
    w.shot("settings-dark")
    w.click("ClipMorph, go to Overview")
    w.wait("Recent")
    w.shot("overview-dark")
    w.click("Clips")
    w.key("k", ctrl=True)
    w.wait("Go to Privacy")
    w.type("Search clips and commands", "festival")
    w.wait("Clips")
    w.shot("palette-dark")
    w.key("Escape")
    step("theme change and command palette")

    w.click("Status: Monitoring")
    w.click("Pause monitoring")
    w.wait(lambda: w.js("return !!document.querySelector('[aria-label^=\"Status: Paused\"]')"))
    copy("copied while paused")
    time.sleep(1)
    w.type("Search clips", "copied while paused")
    w.wait("Nothing matches")
    w.click("Status: Paused")
    w.click("Resume monitoring")
    w.wait(lambda: w.js("return !!document.querySelector('[aria-label^=\"Status: Monitoring\"]')"))
    w.type("Search clips", "")
    w.click("Status: Monitoring")
    w.click("Private Mode")
    w.wait(lambda: w.js("return !!document.querySelector('[aria-label^=\"Status: Private\"]')"))
    copy("copied in private")
    time.sleep(1)
    w.type("Search clips", "copied in private")
    w.wait("Nothing matches")
    w.click("Status: Private")
    w.click("Private Mode")
    step("pause and Private Mode stop capture")

    w.click("Status:")
    w.click("Lock vault")
    w.wait("Your vault is locked")
    assert "harbour" not in w.text().lower()
    w.shot("locked")
    copy("copied while locked")
    w.click("Unlock")
    w.wait("Recent")
    assert "copied while locked" not in w.text()
    step("locking hides everything and stops capture")

    for needle in (b"harbour", b"loadPalette", b"sk_live_51"):
        for f in HOME.rglob("*"):
            if f.is_file() and needle.lower() in f.read_bytes().lower():
                raise AssertionError(f"{needle!r} found in plaintext in {f}")
    step("no clip text in any file the app wrote (vault, WAL, web view caches)")
    w.quit()
    time.sleep(1.5)

    w = Window()
    w.wait("Recent")
    assert w.js("return document.documentElement.dataset.theme") == "dark"
    w.click("Clips")
    w.wait("Volunteer rota" if "Volunteer rota" in w.text() else "loadPalette")
    step("history and settings survive a restart")

    w.click("Settings")
    w.wait("Keep running in the tray")
    w.click("Keep running in the tray", "switch")
    time.sleep(1)
    close_window()
    time.sleep(1.5)
    assert processes() and not visible(), "with tray consent the window hides and the app stays"
    subprocess.run([APP], timeout=15, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    assert visible(), "a second launch must bring the running window back"
    step("stays in the tray only after separate consent; second launch reopens it")

    w.click("Keep running in the tray", "switch")
    time.sleep(1)
    close_window()
    end = time.time() + 8
    while time.time() < end and processes():
        time.sleep(0.2)
    assert not processes(), f"processes left after closing the window: {processes()}"
    step("closing the window without tray consent ends every process")


def close_window():
    subprocess.run(["wmctrl", "-c", "ClipMorph"], check=True)


def visible():
    return "ClipMorph" in subprocess.run(["wmctrl", "-l"], capture_output=True, text=True).stdout


def processes():
    pids = subprocess.run(["pgrep", "-f", APP], capture_output=True, text=True).stdout.split()
    state = lambda p: Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()[0] if Path(f"/proc/{p}").exists() else "Z"
    own = {str(os.getpid()), str(os.getppid())}
    return [p for p in pids if p not in own and "run.py" not in Path(f"/proc/{p}/cmdline").read_text() and state(p) != "Z"]


if __name__ == "__main__":
    main()
