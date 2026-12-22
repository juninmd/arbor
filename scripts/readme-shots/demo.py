"""Builds the demo home (documents, photos, music, a git project...) used by the README screenshots.

usage: demo.py <en|pt> <home>    needs ffmpeg, git, pillow, numpy, python-docx, openpyxl, python-pptx, reportlab
"""
import json, os, shutil, sqlite3, subprocess, sys, tarfile, time, zipfile
from pathlib import Path

from photos import photo

LANG, HOME = sys.argv[1], Path(sys.argv[2])
PT = LANG == "pt"
NOW = time.time()


def t(en, pt):
    return pt if PT else en


DOCS, PICS, MUSIC = HOME / t("Documents", "Documentos"), HOME / t("Pictures", "Imagens"), HOME / t("Music", "Músicas")
VIDEOS, DOWN, WORK = HOME / t("Videos", "Vídeos"), HOME / "Downloads", HOME / t("Projects", "Projetos")
TRIP = PICS / t("Trip 2026", "Viagem 2026")
BACKUP = HOME.parent / "backup" / t("Trip 2026", "Viagem 2026")
SITE = WORK / "aurora-app"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text) if isinstance(text, bytes) else path.write_text(text)


def run(*cmd, cwd=None):
    subprocess.run([str(c) for c in cmd], cwd=cwd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def pictures():
    names = "aurora-lofoten mountain-dawn lake-blue desert-dunes pink-valley winter-fog green-bay golden-ridge night-camp blue-peaks north-lights canyon violet-dusk snow-pass teal-fjord harvest-hills"
    nomes = "aurora-lofoten amanhecer-serra lago-azul dunas-deserto vale-rosa neblina-inverno baia-verde serra-dourada noite-camping picos-azuis luzes-norte canion crepusculo-violeta passo-neve fiorde-verde colinas"
    TRIP.mkdir(parents=True), BACKUP.mkdir(parents=True)
    seeds = [2, 0, 1, 3, 4, 5, 6, 7, 10, 9, 18, 11, 12, 13, 14, 15]
    for i, (name, seed) in enumerate(zip(t(names, nomes).split(), seeds)):
        img = photo(seed)
        exif = img.getexif()
        exif[0x010F], exif[0x0110], exif[0x0132] = "FUJIFILM", "X-T5", f"2026:07:{i + 3:02} 18:2{i % 10}:00"
        img.save(TRIP / f"{name}.jpg", quality=92, exif=exif)
        if i % 3:
            shutil.copy2(TRIP / f"{name}.jpg", BACKUP)
    write(BACKUP / t("album-notes.txt", "notas-do-album.txt"), "Lofoten, 2026\n")
    for i, name in enumerate(t("Family", "Família") + f" {y}" for y in (2024, 2025)):
        (PICS / name).mkdir()
        photo(20 + i).save(PICS / name / "001.jpg", quality=90)
    photo(8).save(PICS / t("wallpaper.png", "papel-de-parede.png"))
    photo(4).resize((900, 720)).save(PICS / t("banner.webp", "capa.webp"))


def documents():
    import docx, openpyxl, pptx
    from openpyxl.styles import Font
    from reportlab.lib.pagesizes import A4
    from reportlab.pdfgen import canvas

    (DOCS / t("Contracts", "Contratos")).mkdir(parents=True), (DOCS / t("Reports", "Relatórios")).mkdir()
    write(DOCS / "notes.md" if not PT else DOCS / "notas.md", NOTES)
    d = docx.Document()
    d.add_heading(t("Q3 report", "Relatório do 3º trimestre"), 0)
    for _ in range(4):
        d.add_paragraph(t("Revenue grew 18% over the previous quarter, led by the new mobile app.", "A receita cresceu 18% sobre o trimestre anterior, puxada pelo novo app."))
    d.save(DOCS / t("report-q3.docx", "relatorio-3t.docx"))
    wb = openpyxl.Workbook()
    rows = [t(("Item", "Planned", "Spent", "Left"), ("Item", "Previsto", "Gasto", "Saldo"))]
    items = t("Rent Hosting Travel Design Hardware Training Marketing", "Aluguel Hospedagem Viagens Design Equipamento Cursos Marketing").split()
    rows += [(n, 1200 + 350 * i, 900 + 310 * i, 300 + 40 * i) for i, n in enumerate(items)]
    for r in rows:
        wb.active.append(r)
    for c in wb.active[1]:
        c.font = Font(bold=True)
    wb.save(DOCS / t("budget.xlsx", "orcamento.xlsx"))
    write(DOCS / t("budget.csv", "orcamento.csv"), "\n".join(",".join(map(str, r)) for r in rows) + "\n")
    p = pptx.Presentation()
    s = p.slides.add_slide(p.slide_layouts[0])
    s.shapes.title.text = t("Roadmap 2027", "Planos 2027")
    p.save(DOCS / t("roadmap.pptx", "planos.pptx"))
    names = [("Contracts/lease", "Contratos/aluguel"), ("Contracts/services", "Contratos/servicos"), ("Reports/2025", "Relatórios/2025"), ("travel-guide", "guia-de-viagem")]
    for en, pt in names:
        c = canvas.Canvas(str(DOCS / (t(en, pt) + ".pdf")), pagesize=A4)
        c.setFillColorRGB(0.1, 0.2, 0.4), c.rect(0, 640, 600, 210, fill=1, stroke=0)
        c.setFillColorRGB(1, 1, 1), c.setFont("Helvetica-Bold", 32), c.drawString(60, 730, Path(t(en, pt)).name.replace("-", " ").title())
        c.setFillColorRGB(0.25, 0.25, 0.3), c.setFont("Helvetica", 12)
        for i in range(24):
            c.drawString(60, 590 - i * 20, t("The path follows the coast and climbs to the ridge before sunset.", "A trilha segue pela costa e sobe até a crista antes do pôr do sol."))
        c.save()


def media():
    MUSIC.mkdir(), VIDEOS.mkdir()
    songs = t("Northern Lights,Slow River,Paper Planes,Midnight Train,Golden Hour", "Luzes do Norte,Rio Manso,Aviões de Papel,Trem da Meia-noite,Hora Dourada").split(",")
    for i, title in enumerate(songs):
        cover = HOME / "cover.jpg"
        photo(i + 2).resize((600, 480)).crop((60, 0, 540, 480)).save(cover)
        f = 196 * 2 ** (i / 12)
        chord = f"aevalsrc='0.25*(sin({f}*6.283*t)+sin({f * 1.25}*6.283*t)+sin({f * 1.5}*6.283*t))*(0.35+0.65*abs(sin(2.1*t)*sin(0.37*t)))':d={170 + 21 * i}"
        run("ffmpeg", "-f", "lavfi", "-i", chord, "-i", cover, "-map", "0", "-map", "1", "-c:v", "copy", "-b:a", "96k", "-id3v2_version", "3",
            "-metadata", f"title={title}", "-metadata", "artist=Aurora Trio", "-metadata", "album=Lofoten", MUSIC / f"{i + 1:02} - {title}.mp3")
        cover.unlink()
    photo(2, 1600, 900).save(HOME / "frame.png")
    pan = "zoompan=z='1+0.0008*on':d=300:s=1280x720:fps=25,format=yuv420p"
    clip = VIDEOS / t("timelapse.mp4", "timelapse-aurora.mp4")
    run("ffmpeg", "-i", HOME / "frame.png", "-f", "lavfi", "-i", "sine=220:d=12", "-vf", pan, "-c:v", "libx264", "-preset", "veryfast", "-c:a", "aac", "-shortest", clip)
    (HOME / "frame.png").unlink()


def project():
    write(SITE / "README.md", "# Aurora\n\nA tiny weather app.\n")
    write(SITE / "src/main.rs", MAIN_RS)
    write(SITE / "src/forecast.rs", "pub fn today() -> &'static str {\n    \"clear sky\"\n}\n")
    write(SITE / "src/ui/theme.rs", "pub const ACCENT: u32 = 0x4cc2ff;\n")
    write(SITE / "assets/logo.svg", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="#4cc2ff"/></svg>\n')
    write(SITE / "docs/guide.md", "# Guide\n\nRun `cargo run` and enjoy the aurora.\n")
    write(SITE / "Cargo.toml", '[package]\nname = "aurora"\nversion = "1.4.0"\nedition = "2021"\n')
    write(SITE / "config-old.toml", CONFIG)
    write(SITE / "config-new.toml", CONFIG.replace("refresh = 30", "refresh = 10").replace('theme = "light"\n', 'theme = "aurora"\nanimations = true\n').replace("retries = 1\n", ""))
    write(SITE / "package.json", json.dumps({"name": "aurora", "scripts": {"build": "vite build", "test": "vitest"}, "license": "MIT"}))
    write(SITE / "CHANGELOG.md", "# Changelog\n\n## 1.4.0\n\n- Aurora alerts\n")
    write(SITE / ".gitignore", "target\n")
    git = ("git", "-c", "user.name=Demo", "-c", "user.email=demo@example.com")
    run("git", "init", "-b", "main", cwd=SITE), run("git", "add", ".", cwd=SITE), run(*git, "commit", "-m", "feat: aurora alerts", cwd=SITE)
    run("git", "clone", "--bare", SITE, HOME.parent / "origin.git"), run("git", "remote", "add", "origin", HOME.parent / "origin.git", cwd=SITE)
    run("git", "fetch", "origin", cwd=SITE), run("git", "branch", "-u", "origin/main", cwd=SITE)
    write(SITE / "src/alerts.rs", "pub fn kp_index() -> u8 {\n    6\n}\n")
    run("git", "add", ".", cwd=SITE), run(*git, "commit", "-m", "feat: kp index", cwd=SITE)
    write(SITE / "src/main.rs", MAIN_RS + "\n// tuned for the polar night\n"), write(SITE / "README.md", "# Aurora\n\nA tiny weather app for the north.\n")
    write(SITE / "todo.txt", "ship 1.5\n"), run("git", "mv", "package.json", "web.json", cwd=SITE)
    write(WORK / "landing/index.html", "<!doctype html><title>Aurora</title>\n"), write(WORK / "scripts/backup.sh", "#!/bin/sh\nrsync -a ~/Pictures /media\n")
    write(WORK / "scripts/clean.py", "print('clean')\n")
    (WORK / "data").mkdir()
    shutil.copy(Path(__file__).parents[2] / "assets/fonts/Sora-SemiBold.ttf", WORK / "data")
    with sqlite3.connect(WORK / "data/sky.db") as db:
        db.execute("create table station (id integer primary key, name text not null, lat real, lon real)")
        db.execute("create table reading (station integer references station(id), kp integer, clouds real, at text)")
        db.executemany("insert into station (name, lat, lon) values (?, ?, ?)", [("Lofoten", 68.2, 13.6), ("Kiruna", 67.8, 20.2)])


def downloads():
    DOWN.mkdir()
    files = sorted(TRIP.iterdir())
    with zipfile.ZipFile(DOWN / t("trip-photos.zip", "fotos-viagem.zip"), "w") as z:
        for f in files[:6]:
            z.write(f, f"{TRIP.name}/{f.name}")
        z.writestr("readme.txt", "Lofoten 2026\n")
    with tarfile.open(DOWN / "aurora-1.4.0.tar.gz", "w:gz") as tar:
        tar.add(SITE / "src", "aurora/src")
    for name, src in ((t("copy of ", "cópia de ") + files[0].name, files[0]), ("IMG_2041.jpg", files[0]), ("IMG_2042.jpg", files[3]), ("IMG_2043.jpg", files[5])):
        shutil.copy2(src, DOWN / name)
    shutil.copy2(files[3], DOWN / "IMG_2042 (1).jpg")
    for name, kb in (("rescue-disk.iso", 18000), ("setup.log", 96), ("install.log", 41), ("cache.tmp", 800), ("aurora-1.4.0.AppImage", 9200), ("fonts.7z", 2100)):
        write(DOWN / name, os.urandom(kb * 1024) if kb > 100 else ("[info] ok\n" * kb * 100))
    shutil.copy2(DOCS / t("travel-guide.pdf", "guia-de-viagem.pdf"), DOWN / t("boarding-pass.pdf", "cartao-embarque.pdf"))


def ages():
    """Dates from today to last year, so sorting and grouping by date have something to show."""
    spread = [0.05, 0.2, 1.1, 1.3, 3, 5, 8, 11, 19, 33, 47, 90, 160, 400]
    for root in (DOCS, DOWN, WORK, PICS, MUSIC, VIDEOS):
        for i, p in enumerate(sorted(q for q in root.rglob("*") if ".git" not in q.parts)):
            day = NOW - spread[i * 5 % len(spread)] * 86400 if root != PICS else NOW - (160 - i) * 86000
            os.utime(p, (day, day))
    old, new = SITE / "config-old.toml", SITE / "config-new.toml"
    os.utime(old, (NOW - 9e6, NOW - 9e6)), os.utime(new, (NOW - 9e4, NOW - 9e4))
    for f in BACKUP.iterdir():
        if (TRIP / f.name).exists():
            shutil.copystat(TRIP / f.name, f)


NOTES = t(
    "# Trip to Lofoten\n\n> Pack light, the **northern lights** will not wait.\n\n## Checklist\n\n- [x] Book the cabin\n- [x] Rent a car\n- [ ] Charge the batteries\n\n## Budget\n\n| Item | Cost |\n|---|---|\n| Cabin | 480 |\n| Car | 310 |\n\n```sh\nrsync -a ~/Pictures /media/backup\n```\n",
    "# Viagem a Lofoten\n\n> Leve pouca coisa, a **aurora boreal** não espera.\n\n## Lista\n\n- [x] Reservar a cabana\n- [x] Alugar o carro\n- [ ] Carregar as baterias\n\n## Orçamento\n\n| Item | Custo |\n|---|---|\n| Cabana | 480 |\n| Carro | 310 |\n\n```sh\nrsync -a ~/Imagens /media/backup\n```\n",
)
CONFIG = '[window]\nwidth = 1280\nheight = 720\ntheme = "light"\n\n[network]\nrefresh = 30\nretries = 1\ntimeout = 5\n\n[alerts]\nkp_min = 5\nsound = true\n'
MAIN_RS = """mod forecast;

use std::time::Duration;

/// How often the sky is checked.
const REFRESH: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
struct Sky {
    clouds: f32,
    kp: u8,
}

impl Sky {
    fn has_aurora(&self) -> bool {
        self.kp >= 5 && self.clouds < 0.3
    }
}

fn main() {
    let sky = Sky { clouds: 0.1, kp: 6 };
    if sky.has_aurora() {
        println!("look up! {}", forecast::today());
    }
    std::thread::sleep(REFRESH);
}
"""

if HOME.exists():
    sys.exit(f"{HOME} already exists: choose a new folder")
(HOME / t("Desktop", "Área de trabalho")).mkdir(parents=True)
for step in (pictures, documents, media, project, downloads, ages):
    step()
dirs = {"DESKTOP": HOME / t("Desktop", "Área de trabalho"), "DOCUMENTS": DOCS, "PICTURES": PICS, "MUSIC": MUSIC, "VIDEOS": VIDEOS, "DOWNLOAD": DOWN}
write(HOME / ".config/user-dirs.dirs", "".join(f'XDG_{k}_DIR="$HOME/{v.name}"\n' for k, v in dirs.items()))
