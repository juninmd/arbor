"""Every picture of the README, taken from the real app. Run through run.sh.

usage: shots.py <arbor binary> <en|pt> <output folder> <display> [part/parts | name...]
"""
import sys

import shots_browse, shots_tools  # noqa: F401  (they fill SHOTS)
from catalog import SHOTS, Demo
from driver import Shot

THEMES = "arbor aurora meia-noite grafite oceano por-do-sol vidro aurora-canto canto hueco-mundo dracula explorer-escuro finder-escuro adwaita-escuro claro claro-canto explorer-claro finder-claro adwaita-claro".split()


def theme(name):
    def take(s, d):
        s.open(d.docs, d.trip, right=[d.trip], grid=(d.trip,), settings={"theme": name}).wait(2)

    return take


for name in THEMES:
    SHOTS[f"theme-{name}"] = theme(name)

if __name__ == "__main__":
    binary, lang, out, display, *want = sys.argv[1:]
    names = list(SHOTS)
    if want and "/" in want[0]:
        part, parts = map(int, want[0].split("/"))
        names = names[part::parts]
    elif want:
        names = want
    failed = []
    for name in names:
        s = Shot(binary, lang, out, display)
        try:
            SHOTS[name](s, Demo(s))
            s.save(name, width=1000 if name.startswith("theme-") else 1600)
        except Exception as e:  # keep shooting; report every failure at the end
            failed.append(f"{name}: {e}")
            s.app.kill()
    sys.exit("\n".join(failed) or 0)
