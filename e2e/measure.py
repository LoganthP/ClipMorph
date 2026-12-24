"""Measures the running release app: startup, idle memory, idle CPU and capture latency.

    python3 e2e/measure.py target/release/ClipMorph   (same requirements as run.py)
"""
import os, signal, subprocess, time
from pathlib import Path
import run as e2e


def tree():
    out = subprocess.check_output(["ps", "-eo", "pid,comm"]).decode().split("\n")
    return [int(l.split()[0]) for l in out if "ClipMorph" in l or ("WebKit" in l and "Driver" not in l)]


def pss(pid):
    try:
        return next(int(l.split()[1]) for l in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines() if l.startswith("Pss:"))
    except (OSError, StopIteration):
        return 0


def ticks(pids):
    return sum(sum(map(int, Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()[11:13])) for p in pids if Path(f"/proc/{p}").exists())


env = {**os.environ, "HOME": str(e2e.HOME), "TAURI_WEBVIEW_AUTOMATION": "true"}
driver = subprocess.Popen(["WebKitWebDriver", f"--port={e2e.PORT}"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
try:
    w = e2e.Window()
    w.click("Get started")
    w.wait("Choose how your vault opens")
    w.click("Create vault")
    w.wait("What should ClipMorph save?")
    w.click("Save what I copy automatically", "switch")
    w.click("Open ClipMorph")
    w.wait("Monitoring")
    lat = []
    for i in range(15):
        start = time.time()
        subprocess.run(["xclip", "-selection", "clipboard"], input=f"latency sample {i}".encode(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        w.wait(f"latency sample {i}")
        lat.append((time.time() - start) * 1000)
    print(f"copy in another app to visible in the list (100 ms polling by the test): median {sorted(lat)[7]:.0f} ms")
    w.quit()
    starts = []
    for _ in range(5):
        time.sleep(1.5)
        w = e2e.Window()
        w.wait("latency sample 14")
        w.click("Settings")
        w.wait("Ready in")
        starts.append(int(w.js("return document.body.innerText.match(/Ready in (\\d+) ms/)[1]")))
        if len(starts) < 5:
            w.quit()
    print(f"process start to interface ready, vault open: {sorted(starts)} ms")
    w.click("ClipMorph, go to Overview")
    time.sleep(8)
    pids = tree()
    a = ticks(pids)
    time.sleep(30)
    used = (ticks(pids) - a) / os.sysconf("SC_CLK_TCK") / 30 * 100
    names = {p: Path(f"/proc/{p}/comm").read_text().strip() for p in pids}
    for p in pids:
        print(f"idle memory {names[p]}: {pss(p) / 1024:.0f} MB")
    print(f"idle CPU with monitoring on, all processes, 30 s: {used:.2f}% of one core")
    w.quit()
finally:
    driver.send_signal(signal.SIGTERM)
