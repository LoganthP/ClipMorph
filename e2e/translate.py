"""Real translation in the real app: downloads a language pack, then translates with it.

    python3 e2e/translate.py target/debug/ClipMorph [--shots DIR]

Same requirements as run.py, plus internet access for the one-time download.
"""
import os, signal, subprocess, time
import run as e2e

env = {**os.environ, "HOME": str(e2e.HOME), "TAURI_WEBVIEW_AUTOMATION": "true"}
driver = subprocess.Popen(["WebKitWebDriver", f"--port={e2e.PORT}"], env=env, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL, start_new_session=True)
time.sleep(1)


def output(w):
    return w.js("return document.querySelector('span[lang]')?.innerText ?? ''")


def pick(w, label, option):
    w.js("""const e = document.querySelector(`button[aria-label="${arguments[0]}"]`); e.focus();
            e.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true}));""", label)
    time.sleep(0.4)
    w.js("""const e = [...document.querySelectorAll('[role=option]')].find(e => e.innerText.trim() === arguments[0]);
            e.focus(); e.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true}));""", option)
    time.sleep(0.4)


try:
    w = e2e.Window()
    w.wait("Welcome to ClipMorph")
    w.click("Get started")
    w.wait("Choose how your vault opens")
    w.click("Create vault")
    w.wait("What should ClipMorph save?")
    w.click("Open ClipMorph")
    w.click("Translate")
    w.wait("Your text never leaves it")
    w.type("Text to translate", "Please book the hall for the spring festival.\n\nThe meeting starts at five.")
    pick(w, "To", "Hindi")
    w.wait("one-time")
    e2e.step("asks before downloading a language")
    w.shot("translate-download")
    w.click("Download and translate")
    w.wait(lambda: output(w), 90)
    hindi = output(w)
    print("    ", hindi.replace("\n", " / "))
    assert sum("\u0900" <= c <= "\u097f" for c in hindi) > 30 and "\n\n" in hindi
    e2e.step("English to Hindi, layout kept")
    w.shot("translate")
    folder = next(e2e.HOME.rglob("en-hi"))
    assert {p.name for p in folder.iterdir()} == {"lex", "model", "vocab"}
    started = time.time()
    w.type("Text to translate", "The train to Mysuru is late.")
    w.click("Translate", within="main")
    w.wait(lambda: "मैसूर" in output(w) or "ट्रेन" in output(w))
    print(f"     {output(w)}  ({time.time() - started:.1f} s)")
    e2e.step("second translation needs no download")
    w.type("Text to translate", "¿Dónde está la estación de tren?")
    w.wait("Detected: Spanish")
    pick(w, "To", "English")
    w.click("Download and translate")
    w.wait(lambda: "station" in output(w).lower(), 90)
    print("    ", output(w))
    e2e.step("detects Spanish and translates it to English")
    w.click("Settings")
    w.wait("English to Hindi")
    w.js("document.getElementById('translation').scrollIntoView()")
    w.shot("translation-settings")
    w.click("Remove English to Hindi")
    w.wait(lambda: "English to Hindi" not in w.text())
    assert not folder.exists()
    e2e.step("removing a language deletes its files")
    w.quit()
finally:
    os.killpg(driver.pid, signal.SIGTERM)
print(f"\n{len(e2e.passed)} translation checks passed")
