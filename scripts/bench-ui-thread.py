#!/usr/bin/env python3
"""CPU da thread da interface por evento (mouse, setas, rolagem) no app real, com e sem seleção.

uso: scripts/bench-ui-thread.py <binário do arbor> <pasta grande>
Precisa de Linux, Xvfb, xdotool e python-xlib. Usa configuração e cache temporários.
"""
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from Xlib import XK, X, display
from Xlib.ext import xtest

binary, folder = (str(Path(a).resolve()) for a in sys.argv[1:3])
DISP = os.environ.get("BENCH_DISPLAY", ":97")
TICKS = os.sysconf("SC_CLK_TCK")

xvfb = subprocess.Popen(["Xvfb", DISP, "-screen", "0", "1320x840x24"], stderr=subprocess.DEVNULL)
app = None
try:
    time.sleep(1)
    with tempfile.TemporaryDirectory() as tmp:
        dirs = {k: tmp for k in ("XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR")}
        env = os.environ | dirs | {"DISPLAY": DISP, "ARBOR_NO_UPDATE": "1", "ARBOR_NO_ANIM": "1", "ARBOR_MULTI": "1"}
        env.pop("WAYLAND_DISPLAY", None)
        app = subprocess.Popen([binary, folder], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        find = ["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid)]
        win = subprocess.run(find, env=env, capture_output=True, text=True, timeout=30, check=True).stdout.split()[0]
        time.sleep(3)
        subprocess.run(["xdotool", "windowmove", win, "0", "0", "windowfocus", "--sync", win], env=env, check=True)
        d = display.Display(DISP)

        def send(*events, pause=0.016):
            for kind, detail, x, y in events:
                xtest.fake_input(d, kind, detail, x=x, y=y)
            d.sync()
            time.sleep(pause)

        def key(name, pause):
            code = d.keysym_to_keycode(XK.string_to_keysym(name))
            send((X.KeyPress, code, 0, 0), (X.KeyRelease, code, 0, 0), pause=pause)

        def hover(i):
            send((X.MotionNotify, 0, 600, 200 + (i * 34) % 560))

        def wheel(_):
            send((X.ButtonPress, 5, 0, 0), (X.ButtonRelease, 5, 0, 0))

        def ui_cpu():
            fields = Path(f"/proc/{app.pid}/task/{app.pid}/stat").read_text().rsplit(")", 1)[1].split()
            return (int(fields[11]) + int(fields[12])) / TICKS

        def measure(name, step, n):
            time.sleep(0.5)
            before = ui_cpu()
            for i in range(n):
                step(i)
            time.sleep(0.3)
            print(f"{name:32} {(ui_cpu() - before) * 1000 / n:5.1f} ms/evento", flush=True)

        measure("mouse, nada selecionado", hover, 120)
        send((X.MotionNotify, 0, 600, 300), pause=0.2)
        send((X.ButtonPress, 1, 0, 0), pause=0.1)
        send((X.ButtonRelease, 1, 0, 0), pause=0.5)
        measure("mouse, 1 selecionado", hover, 120)
        measure("setas", lambda _: key("Down", 0.033), 60)
        measure("rolagem, 1 selecionado", wheel, 120)
        subprocess.run(["xdotool", "key", "ctrl+a"], env=env, check=True)
        time.sleep(1.5)
        measure("mouse, tudo selecionado", hover, 60)
finally:
    if app:
        app.kill()
        app.wait()
    xvfb.kill()
