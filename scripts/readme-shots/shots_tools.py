"""Pictures of what arbor does with files: search, two panes, preview and settings."""

from catalog import CTRL, DUAL, row, shot
from driver import HOME


# --- finding things


@shot
def filter_fuzzy(s, d):
    s.open(d.down).key("ctrl+f").type("au")


@shot
def filter_wildcard(s, d):
    s.open(d.down).key("ctrl+f").type("*.jpg;*.log")


@shot
def select_mask(s, d):
    s.open(d.down).key("KP_Add", pause=0.8).key("ctrl+a").type("*.jpg;*.pdf").key("Return")


@shot
def search_folder(s, d):
    s.open(HOME).key("ctrl+shift+f", pause=0.8).type("*.pdf").key("Return").wait(1.5)


@shot
def search_content(s, d):
    s.open(d.work).key("ctrl+shift+g", pause=0.8).type("aurora").key("Return").wait(1.5)


@shot
def search_computer(s, d):
    s.open(d.docs, settings={"name_index": "true"}).wait(1).key("ctrl+alt+f", pause=0.8).type("aurora").key("Return").wait(1.5)


@shot
def flat_view(s, d):
    s.open(d.work).key("ctrl+b").wait(1.5)


@shot
def duplicates(s, d):
    s.open(HOME).command("Find duplicate", "Procurar arquivos duplicados").wait(7)


@shot
def basket(s, d):
    s.open(d.docs, d.trip, d.music)
    for name in (s.t("budget.xlsx", "orcamento.xlsx"), s.t("travel-guide.pdf", "guia-de-viagem.pdf")):
        s.click(*row(d.docs, name), mods=CTRL)
    s.command("Add to the shelf", "Pôr na cesta").key("ctrl+Tab", pause=1).click(420, 172).click(420, 274, mods=CTRL)
    s.command("Add to the shelf", "Pôr na cesta").key("ctrl+Tab", pause=1).click(420, 172).command("Add to the shelf", "Pôr na cesta")
    s.command("Open shelf", "Abrir cesta").wait(5)


# --- two panes


@shot
def compare(s, d):
    s.open(d.trip, right=[d.backup]).wait(1).key("shift+F2").wait(1)


@shot
def sync(s, d):
    s.open(d.trip, right=[d.backup]).wait(1).command("Sync with the other", "Sincronizar com o outro").wait(1)


@shot
def sync_nav(s, d):
    s.open(d.pics, right=[d.backup.parent]).wait(0.5).command("Synchronized", "sincronizada").click(*row(d.pics, d.trip.name, top=DUAL)).key("Return").wait(1.5)


@shot
def drag(s, d):
    s.open(d.trip, right=[d.docs]).click(420, DUAL).click(420, DUAL + 34, mods=CTRL).click(420, DUAL + 68, mods=CTRL).drag((420, DUAL + 34), (900, DUAL + 34), release=False)


@shot
def layouts(s, d):
    layouts = {f"layouts/{n}.json": "{}" for n in s.t(("Work", "Photos", "Music"), ("Trabalho", "Fotos", "Música"))}
    s.open(d.docs, d.app, right=[d.trip], grid=(d.trip,), files=layouts).wait(1.5).command("Open saved layout", "Abrir layout salvo").wait(0.5)


# --- preview


def preview(s, folder, name, wait=1.8, **kw):
    return s.open(folder, **kw).click(*row(folder, name)).key("space").wait(wait)


@shot
def preview_photo(s, d):
    preview(s, d.trip, "aurora-lofoten.jpg", 2.5)


@shot
def preview_markdown(s, d):
    preview(s, d.docs, s.t("notes.md", "notas.md"))


@shot
def preview_code(s, d):
    preview(s, d.app / "src", "main.rs")


@shot
def preview_pdf(s, d):
    preview(s, d.docs, s.t("travel-guide.pdf", "guia-de-viagem.pdf"), 2.5)


@shot
def preview_sheet(s, d):
    preview(s, d.docs, s.t("budget.xlsx", "orcamento.xlsx"))


@shot
def preview_archive(s, d):
    preview(s, d.down, s.t("trip-photos.zip", "fotos-viagem.zip"))


@shot
def preview_video(s, d):
    preview(s, d.videos, s.t("timelapse.mp4", "timelapse-aurora.mp4"), 2.5).key("p").wait(3)


@shot
def preview_audio(s, d):
    preview(s, d.music, sorted(p.name for p in d.music.iterdir())[0], 2.5).key("p").wait(3)


@shot
def mini_player(s, d):
    s.open(d.music, d.trip).click(420, 172).key("shift+space").wait(3)


@shot
def preview_font(s, d):
    preview(s, d.work / "data", "Sora-SemiBold.ttf")


@shot
def preview_database(s, d):
    preview(s, d.work / "data", "sky.db")


@shot
def diff(s, d):
    s.open(d.app).click(*row(d.app, "config-new.toml")).click(*row(d.app, "config-old.toml"), mods=CTRL).key("space").wait(1.5)


# --- settings and themes


@shot
def settings(s, d):
    s.open(d.docs).key("ctrl+comma", pause=1.2)


@shot
def shortcuts(s, d):
    s.open(d.docs).key("ctrl+comma", pause=1.2).key("Left", pause=0.8)


@shot
def language(s, d):
    s.open(d.trip, d.docs, grid=(d.trip,), settings={"lang": "ja"}).wait(2).key("ctrl+comma", pause=1.2)


@shot
def trash(s, d):
    s.open(d.down).click(*row(d.down, "cache.tmp")).click(*row(d.down, "setup.log"), mods=CTRL)
    s.key("Delete", pause=1.2).click(80, 690).wait(1.5)
