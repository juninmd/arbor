"""Drives the real arbor window inside Xvfb with xdotool and photographs it."""
import json, os, shutil, subprocess, tempfile, time
from pathlib import Path

HOME = Path("/home/demo")
SCALE = 1.5
W, H = 1200, 760


def sh(*cmd, env=None, check=True):
    return subprocess.run([str(c) for c in cmd], env=env, check=check, capture_output=True, text=True).stdout.strip()


class Shot:
    """One screenshot: fresh settings, one window, a few keys, one picture."""

    def __init__(self, binary, lang, out, display):
        self.binary, self.lang, self.out, self.display = binary, lang, Path(out), display
        self.env = dict(os.environ, DISPLAY=display)

    def t(self, en, pt):
        return pt if self.lang == "pt" else en

    def open(self, *left, right=None, active=0, grid=(), settings=None, files=None, size=(W, H), focus=0):
        """`left` and `right` are the tabs of each pane; `files` are extra files in arbor's config folder."""
        self.tmp = Path(tempfile.mkdtemp(prefix="arbor-shot-"))
        conf = self.tmp / "config/arbor"
        conf.mkdir(parents=True)
        shutil.copy(HOME / ".config/user-dirs.dirs", self.tmp / "config")
        opts = {"lang": self.lang, "restore_session": "true", "theme": "explorer-escuro"} | (settings or {})
        (conf / "settings").write_text("".join(f"{k}={v}\n" for k, v in opts.items()))
        if left:
            pane = lambda tabs, at: {"active": at, "tabs": [{"path": str(p), "grid": p in grid} for p in tabs]}
            session = {"dual": right is not None, "active": focus, "panes": [pane(left, active), pane(right or [left[0]], 0)]}
            (conf / "session.json").write_text(json.dumps(session))
        for name, text in (files or {}).items():
            (conf / name).parent.mkdir(exist_ok=True)
            (conf / name).write_text(text)
        env = {
            "PATH": os.environ["PATH"],
            "HOME": str(HOME), "USER": "demo", "LANG": "C.UTF-8", "DISPLAY": self.display, "SDL_AUDIODRIVER": "dummy",
            "XDG_CONFIG_HOME": str(self.tmp / "config"), "XDG_CACHE_HOME": str(self.tmp / "cache"), "XDG_RUNTIME_DIR": str(self.tmp),
            "WINIT_X11_SCALE_FACTOR": str(SCALE), "ARBOR_NO_GLASS": "1", "ARBOR_NO_UPDATE": "1", "ARBOR_NO_ANIM": "1", "ARBOR_MULTI": "1",
        }
        self.app = subprocess.Popen([self.binary], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.win = sh("xdotool", "search", "--sync", "--onlyvisible", "--pid", self.app.pid, env=self.env).split()[0]
        sh("xdotool", "windowsize", "--sync", self.win, int(size[0] * SCALE), int(size[1] * SCALE), env=self.env, check=False)
        self.move(size[0] - 30, size[1] - 12)
        self.wait(1.6)
        return self

    def wait(self, seconds):
        time.sleep(seconds)
        return self

    def key(self, *keys, pause=0.35):
        sh("xdotool", "windowfocus", "--sync", self.win, env=self.env)
        for k in keys:
            sh("xdotool", "key", k, env=self.env)
            time.sleep(pause)
        return self

    def type(self, text, pause=0.6):
        sh("xdotool", "windowfocus", "--sync", self.win, env=self.env)
        sh("xdotool", "type", "--delay", "45", text, env=self.env)
        return self.wait(pause)

    def move(self, x, y):
        sh("xdotool", "mousemove", "--window", self.win, int(x * SCALE), int(y * SCALE), env=self.env)
        return self.wait(0.45)

    def click(self, x, y, button=1, mods=(), pause=0.5):
        sh("xdotool", "windowfocus", "--sync", self.win, env=self.env)
        self.move(x, y)
        for m in mods:
            sh("xdotool", "keydown", m, env=self.env)
        sh("xdotool", "click", button, env=self.env)
        for m in mods:
            sh("xdotool", "keyup", m, env=self.env)
        return self.wait(pause)

    def drag(self, start, end, release=True):
        self.move(*start)
        sh("xdotool", "mousedown", 1, env=self.env)
        for i in range(1, 9):
            self.move(*(a + (b - a) * i / 8 for a, b in zip(start, end)))
        if release:
            sh("xdotool", "mouseup", 1, env=self.env)
        return self.wait(0.4)

    def command(self, en, pt):
        """Runs a command by its name in the palette."""
        return self.key("ctrl+shift+p").type(self.t(en, pt)).key("Return", pause=0.8)

    def save(self, name, width=1600):
        self.wait(0.4)
        png = self.tmp / "shot.png"
        sh("import", "-window", self.win, png, env=self.env)
        self.out.mkdir(parents=True, exist_ok=True)
        sh("convert", png, "-resize", f"{width}x", "-quality", "88", "-define", "webp:method=6", self.out / f"{name}.webp")
        self.app.kill(), self.app.wait()
        # After the kill, so an unfinished drag drops nothing. The server may still be closing the window: try again.
        if subprocess.run(["xdotool", "mouseup", "1"], env=self.env, capture_output=True).returncode:
            sh("xdotool", "mouseup", 1, env=self.wait(0.5).env)
        shutil.rmtree(self.tmp, ignore_errors=True)
