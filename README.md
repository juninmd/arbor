<div align="center">

English · **[Português](README.pt-BR.md)**

<img src="docs/readme/en/header.webp" alt="arbor: the file explorer that never waits for the disk" width="100%" />

<br/>

[![Release](https://img.shields.io/github/v/release/juninmd/arbor?style=for-the-badge&color=8fe6ff&label=release&labelColor=0b1024)](https://github.com/juninmd/arbor/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/juninmd/arbor/ci.yml?style=for-the-badge&label=ci&labelColor=0b1024)](https://github.com/juninmd/arbor/actions/workflows/ci.yml)
[![Bench](https://img.shields.io/github/actions/workflow/status/juninmd/arbor/bench.yml?branch=main&style=for-the-badge&label=bench&labelColor=0b1024)](https://github.com/juninmd/arbor/actions/workflows/bench.yml)
[![Downloads](https://img.shields.io/github/downloads/juninmd/arbor/total?style=for-the-badge&color=8ff0c0&labelColor=0b1024)](https://github.com/juninmd/arbor/releases)
<br/>
[![Rust](https://img.shields.io/badge/Rust-native-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b1024)](https://www.rust-lang.org)
[![iced](https://img.shields.io/badge/iced-0.14-b9a2ff?style=for-the-badge&labelColor=0b1024)](https://iced.rs)
[![Platforms](https://img.shields.io/badge/Windows%20·%20Linux%20·%20macOS-eef1ff?style=for-the-badge&labelColor=0b1024)](#install)
[![License: MIT](https://img.shields.io/github/license/juninmd/arbor?style=for-the-badge&color=8ff0c0&labelColor=0b1024)](LICENSE)

<br/>

<img src="docs/readme/en/hero.webp" alt="arbor in dual-pane mode: documents on the left, photos on the right, tabs in the title bar" width="920" />

</div>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>0.3 ms</h3>to the first frame<br><sub>folder with 100k items</sub></td>
    <td align="center" width="25%"><h3>~120 ms</h3>list, read size and date<br>and sort 100k files<br><sub>3× the usual way</sub></td>
    <td align="center" width="25%"><h3>~1.5 ms</h3>per keystroke in fuzzy filter<br><sub>100k names, fully ranked</sub></td>
    <td align="center" width="25%"><h3>0</h3>telemetry, accounts<br>or ads<br><sub>MIT, Windows · Linux · macOS</sub></td>
  </tr>
</table>

> **Open a folder with 100k files and it is already on screen.** The first frame lands in under 1 ms, the whole folder
> arrives sorted in ~100 ms and the fuzzy filter answers in ~1 ms per keystroke. The number stays on screen, in every folder.
> **F5** refreshes every view, and the default theme, *Fluent Dark*, has the clean look of Windows 11 with arbor's smooth animations.

<div align="center">
<img src="docs/readme/en/explorer.webp" alt="Default Fluent Dark theme, inspired by Windows 11: tabs in the title bar, file list and sidebar" width="920" />
</div>

### One app, three systems

| | Windows 10/11 | Linux | macOS 11+ |
|---|---|---|---|
| Download | `.zip` (portable) | `.tar.gz` (x64, arm64) | `.zip` with `arbor.app` (Apple Silicon, Intel) |
| Shortcuts | `Ctrl` | `Ctrl` | `⌘` and Finder keys |
| Computer-wide search | Everything | `plocate` / `locate` | Spotlight |
| Trash | Recycle Bin | freedesktop trash | `~/.Trash` |
| Glass | Aurora (Mica opt-in) | Aurora + compositor blur | Aurora (vibrancy opt-in) |

All three are built, tested and benchmarked by the same CI on every push.

### Fluid by design

Tabs grow and shrink, the content fades in when you switch tabs, the details pane, dialogs and menus unfold on a smooth
ease-out curve, and the frame clock only runs while something moves (`ARBOR_NO_ANIM=1` or the *Animations* switch in
Settings turns it all off). The context menu is modern: a row of quick actions (cut, copy, rename, trash) on
top, with destructive items in red.

<div align="center">
<img src="docs/readme/en/context-menu.webp" alt="Modern context menu: row of quick-action icons on top, then labeled items with shortcuts" width="720" />
</div>

---

## What is it

arbor is a native, cross-platform file explorer written in Rust with [iced](https://iced.rs): **Windows, Linux and macOS**, same features, same speed.
It goes after what annoys people most in today's explorers: the sidebar that takes 10 s, the big folder that freezes
the window, the F5 that does not refresh. The rule behind everything: **the interface never waits for the disk.** No
I/O, decoding or sorting of a large list runs on the UI thread.

The look comes from the *arbor Glass* prototype: an aurora background, glass cards, one color per file type, the
ice-and-iris selection pill and visible speed ("N items in X ms"). The window is real glass where the system allows it:
transparency with compositor blur on Linux; on macOS and Windows the glass is the aurora itself, and the system material
(vibrancy, Mica) is experimental (`ARBOR_GLASS=1`; on macOS it still covers the interface, do not use it).
`ARBOR_NO_GLASS=1` turns glass off on Linux. The scope is lean on purpose, the Spacedrive lesson: no cloud, sync or tags.

## Contents

[Screenshots](#screenshots) · [Features](#features) · [Performance](#performance) · [Install](#install) · [Auto update](#auto-update) ·
[Shortcuts](#shortcuts) · [Architecture](#architecture) · [Development](#development) · [Releases](#releases) ·
[Roadmap](#roadmap) · [License](#license)

## Screenshots

Every picture is the real app, retaken with `scripts/readme-shots/run.sh`. Click to enlarge.

### Folders, views and places

| **This PC**: user folders and drives with free space | **Home**: pinned, frequent and recent |
|---|---|
| ![This PC: user folders and drives with free space](docs/readme/en/this-pc.webp) | ![Home: pinned, frequent and recent](docs/readme/en/home.webp) |
| **Thumbnails** (`Ctrl+G`) | **Extra large icons** (`Ctrl+wheel`) |
| ![Thumbnails (Ctrl+G)](docs/readme/en/thumbnails.webp) | ![Extra large icons (Ctrl+wheel)](docs/readme/en/view-large.webp) |
| **Tiles** | **Content** |
| ![Tiles](docs/readme/en/view-tiles.webp) | ![Content](docs/readme/en/view-content.webp) |
| **Folders open in place** (`→` / `←`) | **Group by** type, date or size |
| ![Folders open in place (→ / ←)](docs/readme/en/nested.webp) | ![Group by type, date or size](docs/readme/en/groups.webp) |
| **Columns** you choose, with dimensions and creation date | **Details pane** (`Alt+P`) |
| ![Columns you choose, with dimensions and creation date](docs/readme/en/columns.webp) | ![Details pane (Alt+P)](docs/readme/en/details-pane.webp) |
| **Sidebar** with pins, saved searches and collapsible groups | **Vertical tabs** |
| ![Sidebar with pins, saved searches and collapsible groups](docs/readme/en/sidebar.webp) | ![Vertical tabs](docs/readme/en/vertical-tabs.webp) |
| **Folder sizes** in the Size column | **Disk usage map** |
| ![Folder sizes in the Size column](docs/readme/en/folder-sizes.webp) | ![Disk usage map](docs/readme/en/disk-map.webp) |
| **Color filters** by mask | **Archives open as folders** (zip, 7z, rar, tar, iso) |
| ![Color filters by mask](docs/readme/en/color-filters.webp) | ![Archives open as folders (zip, 7z, rar, tar, iso)](docs/readme/en/archive.webp) |

### Find anything

| **Fuzzy filter**: just type | **Wildcards** in the filter (`*.jpg;*.log`) |
|---|---|
| ![Fuzzy filter: just type](docs/readme/en/filter-fuzzy.webp) | ![Wildcards in the filter (.jpg;.log)](docs/readme/en/filter-wildcard.webp) |
| **Search the folder and subfolders** (`Ctrl+Shift+F`) | **Search inside files** (`Ctrl+Shift+G`) |
| ![Search the folder and subfolders (Ctrl+Shift+F)](docs/readme/en/search-folder.webp) | ![Search inside files (Ctrl+Shift+G)](docs/readme/en/search-content.webp) |
| **Search the computer** (`Ctrl+Alt+F`) | **Find duplicates**, compared byte by byte |
| ![Search the computer (Ctrl+Alt+F)](docs/readme/en/search-computer.webp) | ![Find duplicates, compared byte by byte](docs/readme/en/duplicates.webp) |
| **Flat view** (`Ctrl+B`) | **Basket**: files from several folders in one tab |
| ![Flat view (Ctrl+B)](docs/readme/en/flat-view.webp) | ![Basket: files from several folders in one tab](docs/readme/en/basket.webp) |
| **Frequent folders** (`Ctrl+K`) | **Go to path** with completion and commands (`Ctrl+L`) |
| ![Frequent folders (Ctrl+K)](docs/readme/en/jump.webp) | ![Go to path with completion and commands (Ctrl+L)](docs/readme/en/address.webp) |

### Two panes

| **Compare folders** (`Shift+F2`) | **Sync folders**, deleting nothing |
|---|---|
| ![Compare folders (Shift+F2)](docs/readme/en/compare.webp) | ![Sync folders, deleting nothing](docs/readme/en/sync.webp) |
| **Synchronized browsing** | **Drag and drop** between panes, folders and the sidebar |
| ![Synchronized browsing](docs/readme/en/sync-nav.webp) | ![Drag and drop between panes, folders and the sidebar](docs/readme/en/drag.webp) |

### Preview with Space

| **Photos**, with EXIF and a filmstrip | **Video** |
|---|---|
| ![Photos, with EXIF and a filmstrip](docs/readme/en/preview-photo.webp) | ![Video](docs/readme/en/preview-video.webp) |
| **Audio**, with cover, tags and waveform | **Mini player** with the folder as playlist (`Shift+Space`) |
| ![Audio, with cover, tags and waveform](docs/readme/en/preview-audio.webp) | ![Mini player with the folder as playlist (Shift+Space)](docs/readme/en/mini-player.webp) |
| **Diff** of two selected files | **Code** with syntax highlighting |
| ![Diff of two selected files](docs/readme/en/diff.webp) | ![Code with syntax highlighting](docs/readme/en/preview-code.webp) |
| **Markdown**, rendered | **PDF** |
| ![Markdown, rendered](docs/readme/en/preview-markdown.webp) | ![PDF](docs/readme/en/preview-pdf.webp) |
| **Spreadsheets** and CSV | **Archive contents** |
| ![Spreadsheets and CSV](docs/readme/en/preview-sheet.webp) | ![Archive contents](docs/readme/en/preview-archive.webp) |
| **Fonts** | **SQLite** schema |
| ![Fonts](docs/readme/en/preview-font.webp) | ![SQLite schema](docs/readme/en/preview-database.webp) |

### Git, commands and menus

| **Git in the folder**: branch, changes and a mark per file | **Command palette** (`Ctrl+Shift+P`) |
|---|---|
| ![Git in the folder: branch, changes and a mark per file](docs/readme/en/git.webp) | ![Command palette (Ctrl+Shift+P)](docs/readme/en/palette.webp) |
| **Tab menu**: duplicate, lock, close others | **View menu** |
| ![Tab menu: duplicate, lock, close others](docs/readme/en/tab-menu.webp) | ![View menu](docs/readme/en/view-menu.webp) |
| **New** folder, text document or zip | **Rename in place** (`F2`) |
| ![New folder, text document or zip](docs/readme/en/new-menu.webp) | ![Rename in place (F2)](docs/readme/en/rename.webp) |
| **Select by mask** (`Num +`) | **Properties** (`Alt+Enter`) |
| ![Select by mask (Num +)](docs/readme/en/select-mask.webp) | ![Properties (Alt+Enter)](docs/readme/en/properties.webp) |
| **Trash** with restore, and undo (`Ctrl+Z`) | **Layouts**: named sets of tabs and panes |
| ![Trash with restore, and undo (Ctrl+Z)](docs/readme/en/trash.webp) | ![Layouts: named sets of tabs and panes](docs/readme/en/layouts.webp) |
| **Settings** (`Ctrl+,`) | **Shortcuts**, all editable |
| ![Settings (Ctrl+,)](docs/readme/en/settings.webp) | ![Shortcuts, all editable](docs/readme/en/shortcuts.webp) |
| **10 languages** (Settings in Japanese) | **Theme menu** |
| ![10 languages (Settings in Japanese)](docs/readme/en/language.webp) | ![Theme menu](docs/readme/en/theme-menu.webp) |

### All 19 themes

| Fluent Dark (default) | Fluent Light | Arbor |
|---|---|---|
| ![Fluent Dark (default)](docs/readme/en/theme-explorer-escuro.webp) | ![Fluent Light](docs/readme/en/theme-explorer-claro.webp) | ![Arbor](docs/readme/en/theme-arbor.webp) |
| Aurora | Midnight | Graphite |
| ![Aurora](docs/readme/en/theme-aurora.webp) | ![Midnight](docs/readme/en/theme-meia-noite.webp) | ![Graphite](docs/readme/en/theme-grafite.webp) |
| Marine | Twilight | Crystal |
| ![Marine](docs/readme/en/theme-oceano.webp) | ![Twilight](docs/readme/en/theme-por-do-sol.webp) | ![Crystal](docs/readme/en/theme-vidro.webp) |
| Amethyst | Forest | Obsidian |
| ![Amethyst](docs/readme/en/theme-aurora-canto.webp) | ![Forest](docs/readme/en/theme-canto.webp) | ![Obsidian](docs/readme/en/theme-hueco-mundo.webp) |
| Dracula | Finder Dark | Finder Light |
| ![Dracula](docs/readme/en/theme-dracula.webp) | ![Finder Dark](docs/readme/en/theme-finder-escuro.webp) | ![Finder Light](docs/readme/en/theme-finder-claro.webp) |
| Adwaita Dark | Adwaita Light | Dawn |
| ![Adwaita Dark](docs/readme/en/theme-adwaita-escuro.webp) | ![Adwaita Light](docs/readme/en/theme-adwaita-claro.webp) | ![Dawn](docs/readme/en/theme-claro.webp) |
| Mint |   |   |
| ![Mint](docs/readme/en/theme-claro-canto.webp) |   |   |

## Features

* **Instant.** The folder is read on its own thread; the first 256 items show up sorted before the rest is read, and
  the full list arrives as an immutable snapshot. The list is virtualized: 200k files cost the same as 50.
* **Beautiful in motion.** *Glass* theme with embedded Sora, Manrope and JetBrains Mono fonts, icons by type (folder,
  image, code, document, audio, video, archive).
* **Themes:** flat, gradient-free colors in three groups. The default is *Fluent Dark* (Windows 11 gray, blue accent;
  *Fluent Light* is its light pair). Automatic theme follows each OS natively (Windows → Fluent, macOS → Finder, Linux →
  Adwaita). Solid dark: Arbor, Aurora, Midnight, Graphite, Marine, Twilight, Crystal, Amethyst, Forest, Obsidian, Dracula,
  Fluent Dark (default), Finder Dark and Adwaita Dark. Light: Dawn, Mint, Fluent Light, Finder Light and Adwaita Light.
  Settings saved with the old names keep working. (The theme pickers inside Settings still show the Portuguese names.) Pick from the palette button in the
  title bar or the command palette ("Tema: …", "Próximo tema"); it is saved in `~/.config/arbor/settings`.
* **Own window**, Windows 11 Explorer style: tabs in the title bar, a strip with address and command bar,
  minimize/maximize/close, drag and resize from the edges (`ARBOR_NATIVE_FRAME=1` brings back the system frame).
  Optional **vertical tabs** (theme menu or "Abas verticais" in the palette). **Collapsible and resizable sidebar**
  groups (*Quick access*, *Pinned*, *Saved searches*, *This PC*, *Network & system*), with state saved across sessions.
* **Git in the folder:** in a repository, the bar shows the branch (`main +1 −0`), how many items are modified or
  hidden, and each file gets a mark for its state. `git` runs in the background, only inside repositories, and on
  Windows without opening a terminal window.
* **Visible speed.** Every folder shows how many items it has and how long listing and sorting took; `F12` turns on an
  fps meter with the worst frame of the last second.
* **Opens on "This PC"**, like Explorer: user folders and drives/volumes with usage bar and free space. Going up from a
  drive root returns there. What is missing for parity is in
  [docs/inventario-explorer-windows.md](docs/inventario-explorer-windows.md).
* **Home**: Quick access (pinned and most visited folders) and Recent (the last 30 files opened by arbor, saved in
  arbor's config folder).
* **Network**: computers on the local network (Windows via the Browser service; Linux via `avahi-browse`, with
  `smbclient` to list shares and `gio` to mount them).
* **Command bar and context menu** like Explorer (New folder, cut, copy, paste, rename, delete, Sort, View), with
  items grayed out when they do not apply. **Pin folders** to the sidebar.
* **Group by** type, modified date ("Today", "Yesterday", "Last week"…) or size, from the Sort menu or by right-clicking
  empty space: in Details each group gets a header with its count.
* **Mouse like Explorer:** selection rectangle from empty space; drag items to a folder, the sidebar or the other
  pane (same drive moves, another drive copies; `Ctrl` copies, `Shift` moves).
* **Dual pane and tabs** (`F3`, `Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`), with per-tab history (`Alt+←` / `Alt+→`; right-click
  Back/Forward lists the history). The `›` in the address bar lists that level's subfolders, and each folder remembers
  its sort order and list/grid.
* **Columns**: right-click the header to show/hide Type, Size, Modified, Created and Dimensions (PNG/JPEG); Created and
  Dimensions are off by default and read only for visible rows; drag the divider to resize (`~/.config/arbor/columns`).
* **Folder sizes** in the Size column (palette: "Ligar/desligar tamanho das pastas"): summed in the background after
  listing, in parallel, and canceled when you leave the folder; sorting by size then counts folders.
* **Name index**, opt-in (palette: "Ligar/desligar índice de nomes"): scans the home folder on one thread and keeps only
  names in memory (compact arrays, ~40 bytes per item); "Search the computer" then answers from it on any system, with
  no Everything, Spotlight or plocate. Memory only: turning it on again rebuilds it; items created after the scan only
  show up after that.
* **Languages**: Portuguese, English, Spanish, French, German, Italian, Russian, Simplified Chinese, Japanese and Korean. Pick one in Settings (`Ctrl+,`) → Appearance → Language, effective at once, or leave it on **Automatic** to follow the system `LANG` (`zh_TW` uses Simplified Chinese; with no catalog, English). The palette has "Idioma: alternar". Commands, headers, buttons and the Settings window are translated (the new translations were not reviewed by native speakers); the rest of the interface migrates gradually to `i18n::tr`, and tests block incomplete catalogs and untranslated commands. The Chinese, Japanese and Korean interface fonts are embedded (a Noto Sans subset); file names in those languages use the system fonts.
* **Disk usage map** (palette: "Mapa de uso de disco desta pasta"): one rectangle per item with area proportional to
  size (squarified treemap); click a folder to enter, "Up" to go back, "Go to folder" to open it in the list. It
  measures in the background and groups small items into "others".
* **Open with…** (native dialog on Windows, typed program on Linux/macOS) and **Eject** removable media.
* **Fuzzy filter** in parallel (`nucleo`, Helix's engine): just type. Each extra letter filters only the previous result.
* **Compare and sync folders** in dual pane, as in Total Commander: `Shift+F2` selects on each side what exists only
  there or is newer (`Shift+F5` copies); "Sync with the other pane" copies all of it at once, after confirming,
  replacing old versions and deleting nothing.
* **Layouts** (palette: "Salvar layout" / "Abrir layout salvo"): the set of tabs and panes saved under a name in
  `~/.config/arbor/layouts/`, to switch between "Work", "Photos"… as in Directory Opus.
* **Synchronized browsing** in dual pane (palette: "Navegação sincronizada"): entering a subfolder on one side enters
  the same-named one on the other, and going up goes up on both, as in Directory Opus.
* **Tab menu** (right-click): duplicate (`Ctrl+Shift+D`), **lock** (the tab stays on its folder; navigating from it
  opens another tab, and it does not close with the rest), close the others, to the left or to the right.
* **Computer-wide search** (`Ctrl+Alt+F`): uses the index the system already has, without building another: Everything
  (`es.exe`) on Windows, Spotlight on macOS, `plocate`/`locate` on Linux. Results open in a tab, with each one's folder.
* **Basket** (item menu or palette: "Pôr na cesta", "Abrir cesta"): gathers files from several folders in one tab, to
  copy, move or compress everything at once, like Files' Shelf and Directory Opus collections.
* **Flat view** (`Ctrl+B`, as in Total Commander): the tab lists every file in the folder and subfolders, with each
  one's folder under its name; you can sort, filter and copy as in a normal folder.
* **Color filters** (palette: "Editar filtros de cor"): `*.log;*.tmp = gray`, `*.pdf = #ff6b6b`… in the `colors` file
  paint the names that match, as in XYplorer. It is a visual rule, not a tag: nothing is written to your files.
* **Wildcards and mask selection**, as in Total Commander: `*.jpg;*.png` in the filter shows only matches; `Num +` /
  `Num −` add to or remove from the selection by mask, `Num *` inverts, and "Select all of the same type" is in the palette.
* **Command palette** (`Ctrl+Shift+P`) with every command and shortcut, and **frequent folders** (`Ctrl+K`): type part
  of a visited folder's name and jump to it.
* **Preview with Space** of images (all [Vislo](https://github.com/juninmd/vislo) formats, with EXIF), text and code
  (300+ extensions and names like `Makefile`; UTF-8, UTF-16 and Windows-1252; indented JSON), PDF, video, audio
  (duration, codecs and tags via `ffprobe`), covers of Office and OpenDocument files, EPUB and CBZ, archive contents
  (ZIP, 7z, RAR, TAR, ISO, JAR, APK…), the first bytes in hex for anything else, and folder summaries. **Thumbnails**
  (`Ctrl+G`) of images (including PSD and RAW), audio covers (MP3, FLAC, M4A, OGG, Opus…), video, PDF and documents,
  with a disk cache capped at 512 MB. Video, PDF and audio covers use Quick Look on macOS and, on Linux and Windows,
  `ffmpeg` and `pdftoppm` (Poppler) if they are on PATH; without them you get the type icon.
* **More preview types:** fonts (a drawn sample), SQLite schema, executables (system and architecture), STL/OBJ
  models, torrents, binary plists and single compressed files (`.gz`, `.bz2`, `.zst`, `.xz`).
* **Play inside the preview:** audio (with waveform), video and animated GIF, with `P` to play or pause, `J`/`L` to
  skip 10 s and a seek bar. Needs `ffmpeg` (including `ffplay` for sound) on PATH.
* **Formatted preview** by extension: rendered Markdown, CSV/TSV tables, indented JSON and XML, and syntax
  highlighting for code. Office and OpenDocument (docx, xlsx, pptx, odt, ods, odp), EPUB, FB2, HTML, notebooks,
  e-mail (eml), RTF, subtitles, calendars and contacts show their content as text or tables. Press `R` for the raw file.
* **Copy listing** (empty-space menu or palette): the visible items, or only the selected ones, as a table (name, type,
  size in bytes, date, path) that pastes straight into a spreadsheet.
* **Content search** (`Ctrl+Shift+G`): opens a tab with the text files in the folder and subfolders that contain the
  text (case-insensitive; binaries and files above 32 MB are skipped). Uses the ripgrep engine.
* **Trustworthy folder size:** the sum does not cross into another device (network, autofs, FUSE, drives mounted inside
  the folder) and shows `?` or `≥ N` when something could not be read.
* **`?`** opens the palette with every command and shortcut; in the `keys` file, `preset = vim` turns on Alt+H/J/K/L.
* **Find duplicates** (palette): opens a tab with the repeated files in the folder and subfolders, from the biggest
  waste of space to the smallest. Compares size, then hash, then byte by byte: it never reports a false positive.
* **Diff two files in the preview:** select two text files with the same extension and press `Space` to see removed and
  added lines, as in `git diff` (the older file is the `-` side; `X` swaps them). The context menu and the palette
  ("Compare two files") also take different extensions or one file in each pane. `E` opens Meld, WinMerge, KDiff3,
  VS Code… (or the program from `diff =` in `settings`), which also gets binary files that differ.
* **SHA-256 sums** (palette): "Criar soma SHA-256" writes `name.sha256` (or `checksums.sha256` for several) in
  `sha256sum` format; "Conferir somas" tells which files changed or disappeared.
* **Reliable copy:** writes to `.name.arbor-part`, checks the size and only then renames. Canceling never leaves a
  half-written file. **Undo** (`Ctrl+Z`) for copy, move, rename, new folder and trash.
* **Drag tabs** in the title bar to reorder them (`Alt+Shift+←` / `Alt+Shift+→` from the keyboard); drop one below the
  bar to open its folder in a new window.
* **Folders open in place** in the Details list: the arrow beside a folder (or `→` / `←`) shows its contents indented,
  and what was open stays open when you come back or refresh. `Enter` still enters the folder.
* **Saved searches** (palette: "Salvar esta busca na barra lateral"): the search of the current tab becomes a sidebar
  item; one click runs it again. Only the query is saved, in `~/.config/arbor/searches`.
* **Undo survives a restart:** the last 20 operations (up to 7 days old) are kept in `~/.config/arbor/undo`, so `Ctrl+Z`
  still brings back what you trashed before closing arbor. Redo is per session.
* **Updates itself** from this repository's releases, with the SHA-256 checked before swapping the executable.
* Total Commander-style keys, drag files into the window, folder refreshed on its own when the disk changes, and a
  double click on an image opens Vislo, if installed.

## Performance

The [plan's](https://claude.ai/artifact/6pz11DwuP4WwtAohDcULDT) goals are tests: the
[`bench`](.github/workflows/bench.yml) workflow runs `arbor-bench suite --check` on Linux on every PR (and on Windows,
Linux and macOS on every push to `main` and manual dispatch) and fails if a goal is missed. The numbers below were
measured on 2026-12-06 (v0.42.0) on a 4-core Linux (2.3 GHz Xeon,
cloud VM, `/tmp`), on a folder of 100,064 items generated by `arbor-bench gen` itself. Range of 4 `suite` runs and median:

| Measure | arbor (median, range) | Goal |
|---|---:|---:|
| First frame (256 sorted items) | **0.3 ms** (0.28–0.51) | < 50 ms |
| Full folder: list, read metadata and sort | **102 ms** (91–118) | < 400 ms |
| Re-sort 100k items by size | **14 ms** (13–16) | < 50 ms |
| Fuzzy filter per keystroke, 100k names | **1.1 ms** (0.99–1.24) | < 8 ms (one frame at 120 Hz) |
| List memory (100k items) | **18.9 MB** | < 40 MB (whole app) |

The `suite` itself measures "the usual way" (list with `std::fs` and sort by text) at 331–357 ms: arbor is 3× to 3.7× faster.
`arbor-bench filter-times <folder>` also times five query shapes (1.3–2.3 ms each, fully ranked; see
[docs/desempenho.md](docs/desempenho.md)).

### Against the usual tools

Same folder, same machine, [hyperfine](https://github.com/sharkdp/hyperfine) with warm-up
([`scripts/bench-compare.sh`](scripts/bench-compare.sh)), average of two runs of the script. Graphical explorers have no
command-line mode, so the fair comparison is with tools that do the same job: list, read each file's size and date, and sort.

| List 100k files | Time (range between 2 runs) | |
|:---|---:|---:|
| **arbor** (list + stat + natural order) | **113–140 ms** | 1.0× |
| `fd` 9.0 (names only, no metadata) | 103–116 ms | 0.7–1.0× |
| `find -printf` size and date (unsorted) | 227–232 ms | ~1.7–2.0× |
| `ls -l --sort=version` (GNU) | 547–556 ms | ~4–4.8× |
| `eza -l` 0.18 | 882–928 ms | ~6.6–7.8× |

| Filter 100k names by "vislo" (whole process) | Time (range between 2 runs) | |
|:---|---:|---:|
| **arbor** (`nucleo` in parallel) | **12–16 ms** | 1.0× |
| `fzf --filter` 0.44 | 29 ms | 1.9–2.5× |

arbor reads metadata and sorts and still lands in `fd`'s range, which only reads names (in one of the two runs `fd` won
by ~40 ms; in the other they tied). Run-to-run variation on a cloud VM reaches 25%: use the ratios, not the
milliseconds. **Not measured here:** Windows and macOS (each platform's numbers are in the
[bench](https://github.com/juninmd/arbor/actions/workflows/bench.yml) job summary, which also compares against `dir` and
`Get-ChildItem`), frame smoothness on a real GPU (the test machine has none) and NVMe disks.

### Why it is fast

* **Parallel metadata.** Names leave the disk in one pass (`getdents` / `FindNextFile`) and each file's `stat` runs on
  all cores (`rayon`). On Windows the metadata already comes with the enumeration.
* **Natural order without comparing text.** Each name gets a byte key, computed once, in which `img2` comes before
  `img10`; sorting 100k names becomes a parallel `memcmp`.
* **mimalloc.** Listing makes hundreds of thousands of small allocations across threads; with the system allocator they
  fight over the same lock and the same folder took 4× longer (360 ms against 91 ms).
* **Immutable snapshots.** The interface gets a ready `Arc<Vec<Entry>>`, never one message per file; when refreshing an
  open folder, the old list stays on screen until the new one is complete.
* **Generations.** Each listing carries the tab's generation; leaving the folder discards the result and stops the thread.

## Command line

`arbor [folder or file] [--new-window]` opens the window; `--help` and `--version` answer in the terminal. An unknown
option exits with 2 instead of opening a tab.

`arbor --json ls [folder] [--all]` prints one JSON object per line (`name`, `path`, `kind`, `size`, `modified` in Unix
seconds, `hidden`; `modified` is `null` if the system gives no date), in the interface's natural order. No window; exits
with 1 if the folder does not open and 2 on wrong usage.

## Install

Download the file for your platform from the [latest release](https://github.com/juninmd/arbor/releases/latest):

| System | File | How to open |
|---|---|---|
| Windows 10/11 (x64) | `arbor-<version>-windows-x86_64.zip` | unzip and open `arbor.exe` (portable) |
| macOS 11+ (Apple Silicon / Intel) | `arbor-<version>-macos-aarch64.zip` / `-x86_64.zip` | drag `arbor.app` to Applications; first time, right-click → Open |
| Linux (x64 / arm64) | `arbor-<version>-linux-x86_64.tar.gz` / `-aarch64.tar.gz` | unpack and run `./arbor`; the `.desktop` file and icon come along |

Each release also ships the bare binaries (`arbor-<version>-<os>-<arch>`), which is what auto update downloads, and
`SHA256SUMS.txt`. Each binary's provenance is signed in CI:

```sh
gh attestation verify arbor-<version>-linux-x86_64 --repo juninmd/arbor
```

On Linux, the system needs the usual windowing libraries (`libxkbcommon-x11`, Vulkan or OpenGL). To build:

```sh
cargo run --release            # opens on the home folder
cargo run --release -- ~/Photos # or on a specific folder
```

## Auto update

arbor updates itself from this repository's releases, with the same approach as Vislo:

```
opened + 4 s / every 6 h ──► GET releases/latest ──► newer tag? ──► notice "arbor X available"
                                                                        │ Update and restart
   new arbor opens ◄── swap the executable ◄── SHA-256 matches? ◄── download arbor-X-<os>-<arch>
```

* The check runs a few seconds after the window opens, so it never delays startup. The palette has *Procurar
  atualizações* and *Ligar/desligar atualização automática*; `ARBOR_NO_UPDATE=1` also turns it off.
* HTTPS only and only links from `github.com/juninmd/arbor/releases/download/`; the binary is compared with the
  release's `SHA256SUMS.txt` and discarded if it does not match. Once the signing key is set up
  (`scripts/update-sign.mjs keygen`, public half in `src/update/update-pubkey.hex`, private half in the
  `ARBOR_UPDATE_SIGNING_KEY` secret), `SHA256SUMS.txt` must also carry a valid ed25519 signature
  (`SHA256SUMS.txt.sig`), so a tampered release cannot swap the binary and its sum together.
* The download shows progress and can be canceled. Files live in a dedicated folder with an unpredictable name in the
  user cache, deleted at the end (and forgotten ones after 24 h).
* The swap uses [`self-replace`](https://crates.io/crates/self-replace), which works with the executable open on
  Windows too. Copies in folders without write permission (installed by the system) get the release link instead.

## Shortcuts

| Key | Action |
|---|---|
| `Enter` / double click | Open |
| `Shift+Enter` | Open with the system app |
| `Space` | Preview (arrows switch the file, `R` toggles raw); with two files of the same extension, the diff |
| `Shift+Space` | Play audio or video straight in the mini player, with the folder as the playlist |
| `Backspace` | Folder up |
| type | Filter the folder (`Esc` clears); with `*` or `?` it becomes a wildcard (`*.jpg;*.png`) |
| `Num +` / `Num −` / `Num *` | Select / deselect by mask / invert selection |
| `Ctrl+Shift+F` / `Ctrl+Enter` in the filter | Search this folder and all subfolders (words or `*.pdf`) |
| `Ctrl+Alt+F` | Search the whole computer (Everything on Windows, Spotlight on macOS, plocate on Linux) |
| `Ctrl+B` | Flat view: every file in the subfolders in one list (again to go back) |
| `Ctrl+Shift+P` | Command palette |
| `Ctrl+K` | Jump to a frequent folder |
| `Ctrl+L`, `Alt+D`, `F4` (or double-click the path) | Go to path (accepts `~`; `Tab` completes the folder). With a prefix it becomes a command: `>theme` runs a palette command, `?name` searches the folder, `??name` the computer, `@text` looks inside files, `+note.txt` creates a file and `+folder/` a folder. PATH programs (`code .`) also run |
| `Ctrl+Shift+D` | Duplicate tab (right-click the tab: lock, close the others / to the left / to the right) |
| `Ctrl+Shift+T` | Reopen closed tab (the palette has *Restaurar abas ao abrir*) |
| `F3` / `Tab` | Dual pane / switch pane |
| `Ctrl+N` | New window |
| mouse side buttons | Back / forward |
| `F5` (or `Ctrl+R`) | Refresh the folder, in any view (list, grid, Home, This PC, search, Trash) |
| `Shift+F5` / `Shift+F6` | Copy / move to the other pane |
| `Shift+F2` | Compare the two panes' folders (selects what differs) |
| `F2` / `F7` / `Delete` | Rename / new folder / trash |
| `Shift+Delete` | Delete permanently (asks for confirmation) |
| `Ctrl+Z` | Undo |
| `Ctrl+E` / `Ctrl+Shift+E` | Extract archive / compress to zip (zip, 7z, rar, iso (read-only) and tar open as a folder with `Enter`) |
| `Ctrl+G` / `Ctrl+H` | Thumbnails / hidden files |
| `Ctrl+wheel`, `Ctrl+=` / `Ctrl+-` | Switch the view: Content ← Details → List → Tiles → small, medium, large, extra large icons |
| `Ctrl+1` … `Ctrl+4` | Sort by name, size, date, type |
| right click, `Shift+F10`, Menu key | Context menu of the item or folder |
| `Alt+P` (or `Alt+Shift+P`) / `Alt+Enter` | Details pane with preview / properties |
| `F12` | fps meter |
| `Ctrl+Shift+C` | Copy path |
| ``Ctrl+' `` | Terminal in this folder |

On macOS, `Ctrl` becomes `⌘`. To change any shortcut, use *Editar atalhos* in the palette: it opens the `keys` file (one
`Key = Command` line per shortcut) and *Recarregar atalhos* applies it without restarting. The same list is in
Settings › Shortcuts.

## Architecture

A layered workspace. The rule: the interface only receives snapshots ready to draw.

```
crates/arbor-core    no UI, testable: listing, natural order, fuzzy search, operations/undo, archives, duplicates, treemap
crates/arbor-bench   reproducible benchmarks (gen, suite --check, list, filter, dupes, copy, extract, churn)
src/                 the iced app
  main.rs            CLI entry, window setup, single-instance forwarding
  cli.rs             `--json ls` machine-readable listing
  app.rs / app/      state and update: navigation, selection, shortcuts, tasks, settings (per-area modules)
  view.rs / view/    interface: virtualized list, thumbnail grid, palette, preview, dock (per-area views)
  theme.rs           the Glass prototype tokens: colors, fonts, radii, styles and icons
  aurora.rs          the prototype's aurora (ice, iris, pink and mint blobs) painted into a texture
  glass.rs           native glass: vibrancy on macOS, transparency on Linux
  listing.rs         bridge between arbor-core's listing and iced
  update/            auto update (GitHub Releases, SHA-256, ed25519 signature, self-replace)
  media.rs / media/  preview pipeline: text, documents, images, audio/video/PDF, fonts, SQLite, archives
  thumbs/            thumbnails: images (vislo-core), audio cover, video and PDF (ffmpeg, pdftoppm, Quick Look)
  watch.rs           folder refreshed on its own (notify)
  launch.rs          open files/apps, terminal, default-explorer registration
  commands.rs        command and shortcut catalog
  session.rs, layouts.rs, pins.rs, folder_views.rs, saved_searches.rs  persisted UI state
```

Decisions taken from the plan: **stay on iced** (GPUI only comes in if the 120 fps goal fails), **the three platforms
at the same pace** and **global index off by default** when it arrives.

## Development

The Rust version is pinned in [`rust-toolchain.toml`](rust-toolchain.toml): `rustup` installs the same one in CI and on
your machine, and a new Clippy lint only arrives when it goes up in a commit of its own.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                         # core, app and updater
cargo deny check                                        # vulnerabilities, licenses and sources (deny.toml)
node --test scripts/*.test.mjs                          # release planner and update signing
cargo run --release -p arbor-bench -- suite /tmp/bench-100k --check
scripts/bench-compare.sh /tmp/bench-100k                # against ls, eza, find, fd, fzf
```

## Releases

Every push to `main` becomes a release, with no manual steps ([`release.yml`](.github/workflows/release.yml)):

1. CI runs (fmt, clippy, cargo-deny, tests on the three platforms).
2. The next version comes from the [semantic commits](https://www.conventionalcommits.org) since the highest `vX.Y.Z`
   tag (`feat` → minor, `fix` and the rest → patch, `!` → major).
3. Windows x64, Linux x64 and arm64, macOS Apple Silicon and Intel are built and packaged; `SHA256SUMS.txt` is written
   and provenance is signed.
4. `chore(release): vX.Y.Z` is committed and tagged, and the release goes out with notes grouped by type.
5. Open copies see the release and offer *Update and restart*.

## Roadmap

| Phase | Deliverable | Status |
|---|---|---|
| 0. Base | workspace, `arbor-core`, 100k-file benchmark in CI, prototype theme | ✅ |
| 1. Speed | parallel listing, natural byte order, parallel incremental filter, mimalloc | ✅ |
| 2. Beauty | Glass theme, fonts, icons by type, ms badge and fps meter; native glass on macOS and Linux; Mica on Windows and spring animations | 🟡 |
| 3. Power | operation queue with pause, persistent undo, browse .zip/.7z/.tar, single instance | ✅ |
| 4. Global search | system index (Everything, Spotlight, locate) ✅; own index (MFT/USN) | 🟡 |

## License

[MIT](LICENSE). The fonts in `assets/fonts` (Sora, Manrope, JetBrains Mono and Noto Sans SC/KR subsets for the Chinese, Japanese and Korean interface) are distributed under the
[SIL Open Font License](assets/fonts/OFL.txt).
