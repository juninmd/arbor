"""Registry of the pictures and the places they are taken in."""
from pathlib import Path

from driver import HOME

SHOTS = {}
CTRL = ("ctrl",)
DUAL = 207  # first row of the list in dual pane
EDGE = (420, 700)  # empty space below the list


def shot(fn):
    SHOTS[fn.__name__.replace("_", "-")] = fn
    return fn


class Demo:
    """Paths of the demo home and the position of its items on screen."""

    def __init__(self, s):
        t = s.t
        self.docs, self.pics = HOME / t("Documents", "Documentos"), HOME / t("Pictures", "Imagens")
        self.music, self.videos = HOME / t("Music", "Músicas"), HOME / t("Videos", "Vídeos")
        self.work, self.down = HOME / t("Projects", "Projetos"), HOME / "Downloads"
        self.trip = self.pics / t("Trip 2026", "Viagem 2026")
        self.backup = Path("/media/demo/Backup") / self.trip.name
        self.app = self.work / "aurora-app"


def row(folder, name, x=420, top=172):
    """Centre of `name` in the Details list: folders first, names in order."""
    items = sorted((p for p in folder.iterdir() if not p.name.startswith(".")), key=lambda p: (p.is_file(), p.name.lower()))
    return x, top + 34 * [p.name for p in items].index(name)
