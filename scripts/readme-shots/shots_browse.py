"""Pictures of the window: places, views, menus and the address bar."""
from pathlib import Path

from catalog import EDGE, row, shot
from driver import HOME


# --- window, places and views


@shot
def hero(s, d):
    s.open(d.docs, d.app, d.music, right=[d.trip, d.pics], grid=(d.trip,)).wait(2.5)


@shot
def explorer(s, d):
    s.open(d.down, d.docs, d.app, d.trip).click(*row(d.down, s.t("trip-photos.zip", "fotos-viagem.zip")))


@shot
def this_pc(s, d):
    s.open(Path("arbor:computer")).wait(1)


@shot
def home(s, d):
    recent = [d.docs / s.t("roadmap.pptx", "planos.pptx"), d.app / "src/main.rs", d.trip / "aurora-lofoten.jpg", d.docs / s.t("budget.xlsx", "orcamento.xlsx")]
    files = {"pins": f"{d.app}\n{d.trip}\n", "recent": "".join(f"{p}\n" for p in recent)}
    s.open(d.docs, files=files).click(80, 181).wait(1.5)


@shot
def sidebar(s, d):
    files = {"pins": f"{d.app}\n{d.trip}\n{d.docs}\n", "searches": f"PDF\t*.pdf\t{HOME}\n{s.t('Large photos', 'Fotos grandes')}\t*.jpg\t{d.pics}\n"}
    s.open(d.app, files=files, settings={"sidebar_width": "300", "sidebar_collapsed": "places"})


@shot
def vertical_tabs(s, d):
    s.open(d.trip, d.docs, d.app, d.music, d.down, grid=(d.trip,), settings={"vertical_tabs": "true"}).wait(2)


@shot
def thumbnails(s, d):
    s.open(d.trip, d.docs, d.app, grid=(d.trip,)).wait(2.5)


@shot
def view_tiles(s, d):
    s.open(d.down).key("ctrl+equal", "ctrl+equal").wait(1.5)


@shot
def view_content(s, d):
    s.open(d.down).key("ctrl+minus").wait(1.5)


@shot
def view_large(s, d):
    s.open(d.trip, grid=(d.trip,)).key("ctrl+equal", "ctrl+equal").wait(2.5)


@shot
def view_menu(s, d):
    s.open(d.trip, grid=(d.trip,)).wait(2).click(s.t(385, 455), 108)


@shot
def columns(s, d):
    s.open(d.trip, files={"columns": "kind 60 1\nsize 80 1\nmodified 130 1\ncreated 130 1\ndims 100 1\n"}).wait(1).click(860, 143, button=3)


@shot
def groups(s, d):
    s.open(d.down).command("Group by type", "Agrupar por tipo").key("Home", pause=0.8).click(*EDGE, button=4)


@shot
def nested(s, d):
    s.open(d.app).click(*row(d.app, "src")).key("Right", pause=0.8).key("Down", "Right", pause=0.8)


@shot
def details_pane(s, d):
    s.open(d.trip).key("alt+p").click(420, 172).wait(2)


@shot
def folder_sizes(s, d):
    s.open(HOME, settings={"folder_sizes": "true"}).key("ctrl+2").wait(1.5)


@shot
def disk_map(s, d):
    s.open(HOME).command("Disk usage map", "Mapa de uso de disco").wait(1.5)


@shot
def git(s, d):
    s.open(d.app).wait(1.5)


@shot
def color_filters(s, d):
    rules = "*.log;*.tmp = cinza\n*.jpg = verde\n*.pdf = #ff6b6b\n*.zip;*.7z;*.gz = laranja\n*.iso = roxo\n"
    s.open(d.down, files={"colors": rules}).move(*EDGE)


@shot
def archive(s, d):
    s.open(d.down).click(*row(d.down, s.t("trip-photos.zip", "fotos-viagem.zip"))).key("Return").wait(1.2).key("Return").wait(1.2).key("ctrl+g").wait(2.5)


# --- menus, palette and address bar


@shot
def context_menu(s, d):
    s.open(d.docs, d.app).click(420, row(d.docs, s.t("report-q3.docx", "relatorio-3t.docx"))[1], button=3).move(500, 330)


@shot
def new_menu(s, d):
    s.open(d.docs).click(52, 108)


@shot
def tab_menu(s, d):
    s.open(d.docs, d.app, d.trip, active=1).click(360, 23, button=3)


@shot
def theme_menu(s, d):
    s.open(d.trip, grid=(d.trip,)).wait(2).command("Theme", "Tema")


@shot
def palette(s, d):
    s.open(d.docs, d.app).key("ctrl+shift+p").type(s.t("group", "agrupar"))


@shot
def jump(s, d):
    visits = [d.app, d.trip, d.docs, d.music, d.work / "landing"]
    s.open(*visits)
    for _ in visits:
        s.key("ctrl+Tab", pause=0.5)
    s.key("ctrl+k", pause=0.8)


@shot
def address(s, d):
    s.open(d.docs, d.app).key("ctrl+l", pause=0.8).key("ctrl+a").type(f"{HOME}/" + s.t("P", "I"))


@shot
def properties(s, d):
    s.open(d.trip).click(420, 172).key("alt+Return").wait(1.5)


@shot
def rename(s, d):
    s.open(d.docs).click(*row(d.docs, s.t("budget.xlsx", "orcamento.xlsx"))).key("F2")
