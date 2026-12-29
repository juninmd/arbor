//! Estado e lógica do app (o `update` do iced). A interface fica em `view.rs`.

use crate::commands::{self, Cmd};
use crate::i18n::{tr, trf};
mod address;
mod cards;
mod compare_dirs;
mod content;
mod details;
pub mod diff_files;
mod disk_usage;
mod double_click;
mod drag;
mod export;
mod filmstrip;
mod flat;
mod folder_sizes;
pub mod groups;
mod jump;
mod menu;
mod motion;
mod nest;
mod playback;
mod playlist;
mod properties;
pub mod rate;
mod repos;
mod select;
mod settings;
mod sidebar;
mod sync_nav;
mod tab_drag;
mod tabs;
mod trash_view;
mod tree;
mod undo_store;

pub use details::Details;
pub use drag::{valid_target as drag_valid, Gesture};
pub use jump::{Jump, JumpKind};
#[cfg(test)]
pub use menu::items as menu_items;
pub use menu::{submenu_of, Menu, MenuKind, Sub};
pub use playback::Playing;
pub use sidebar::SidebarGroup;

use crate::computer::{self, Drive};
use crate::media::{self, Preview};
use crate::saved_searches;
use crate::session::{self, Session};
use crate::{discovery, home, instance, keymap, launch, listing, network, pins, pointer, shortcut, trashbin, update, watch};
use arbor_core::frecency::Frecency;
use arbor_core::group::GroupBy;
use arbor_core::ops::{self, Conflict, JobEvent, Op, Undo};
use arbor_core::search::Mask;
use arbor_core::{archive, filename, fuzzy, rename, sort_entries, Entry, Snapshot, Sort, SortKey};
use iced::advanced::widget::operation::focusable;
use iced::keyboard::{key::Named, Key, Modifiers};
use iced::widget::image::Handle;
use iced::widget::operation::{self as op, AbsoluteOffset};
use iced::widget::scrollable::Viewport;
use iced::{event, keyboard, window, Event, Size, Subscription, Task};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Miniaturas na memória antes de podar o que está fora da janela.
const THUMBS_KEPT: usize = 5000;
const EXTRAS_KEPT: usize = 5000;
/// Altura de uma linha da lista: 34 px, ou 26 px no modo compacto (preferência `compact`).
pub const ROW_H_NORMAL: f32 = 34.0;
pub const ROW_H_COMPACT: f32 = 26.0;
pub const SIDEBAR_W: f32 = 236.0;
/// Barra lateral estreita para janelas abaixo de `COMPACT_W`.
pub const SIDEBAR_COMPACT_W: f32 = 184.0;
pub const COMPACT_W: f32 = 860.0;
/// Coluna das abas verticais.
/// Faixa de ícones da barra lateral recolhida.
pub const RAIL_W: f32 = 52.0;
pub use crate::window_chrome::WindowAction;

pub struct App {
    pub panes: [Pane; 2],
    pub active: usize,
    pub dual: bool,
    /// Aba à mostra em cada painel depois da última mensagem (`reread_shown`).
    shown: [Option<u64>; 2],
    /// Painel duplo com navegação sincronizada (ver `sync_nav`).
    pub sync_nav: bool,
    pub overlay: Overlay,
    pub jobs: Vec<Job>,
    next_job: u64,
    /// Desfazer: o que reverte cada operação e a própria operação (para o refazer).
    /// Gravado em `~/.config/arbor/undo`: depois de reabrir, `Option<Op>` é `None` (só o desfazer sobrevive, não o refazer).
    undo: Vec<(Undo, Option<Op>, u64)>,
    /// Operações desfeitas que Ctrl+Y refaz. Uma operação nova limpa a pilha.
    redo: Vec<Op>,
    clip: Option<(bool, Vec<PathBuf>)>,
    /// Arquivos soltos por outro app, à espera do resto do mesmo gesto.
    dropped: Vec<PathBuf>,
    sysclip: crate::sysclip::SysClip,
    pub toast: Option<Toast>,
    pub cards: cards::Cards,
    disk_stop: Arc<AtomicBool>,
    next_toast: u64,
    pub palette: crate::palettes::Palette,
    /// Abas numa coluna à esquerda em vez de na barra de título.
    pub vertical_tabs: bool,
    /// Caixas de seleção nas linhas da lista (preferência `checkboxes`).
    pub checkboxes: bool,
    /// Linhas mais baixas na lista (preferência `compact`).
    pub compact: bool,
    /// Barra lateral unificada recolhida em faixa de ícones; abre ao passar o mouse.
    pub sidebar_hide: bool,
    pub sidebar_hover: bool,
    /// Grupos recolhidos e largura ajustável da barra lateral.
    pub sidebar: sidebar::SidebarState,
    /// Calcular o tamanho das pastas na coluna Tamanho (ver `folder_sizes`).
    pub folder_sizes: bool,
    pub show_hidden: bool,
    /// "Extensões de nomes de arquivos" do Explorer; desligado, a lista mostra só o nome.
    pub hide_ext: bool,
    pub thumbs: HashMap<PathBuf, Option<Handle>>,
    /// Colunas Criado/Dimensões das linhas visíveis; `None` = leitura em andamento.
    pub extras: HashMap<PathBuf, Option<crate::extra_cols::Extra>>,
    modifiers: Modifiers,
    pub window: Size,
    pub places: Vec<(String, PathBuf)>,
    pub drives: Vec<Drive>,
    pub pins: Vec<PathBuf>,
    /// Buscas salvas na barra lateral (`saved_searches.rs`).
    pub searches: Vec<saved_searches::Saved>,
    views: crate::folder_views::FolderViews,
    pub columns: crate::columns::Columns,
    /// Alvo do menu de onde o comando atual veio (fixar ou abrir uma pasta da barra lateral).
    menu_target: Option<PathBuf>,
    pub suggest: address::Suggest,
    pub details_on: bool,
    /// Áudio ou vídeo da prévia, tocando ou pausado.
    pub playing: Option<Playing>,
    play_seq: u64,
    /// Arquivo que Shift+Espaço ou a playlist pediu para tocar no rodapé (só vale o último).
    compact_want: Option<PathBuf>,
    /// Lista da playlist aberta sobre o mini player.
    pub playlist_open: bool,
    /// Arrastando a posição: se voltava a tocar ao soltar.
    scrubbing: Option<bool>,
    /// Item sob o mouse (aba, índice), para o realce.
    pub hover: Option<(u64, usize)>,
    /// Preview em modo bruto (tecla R).
    preview_raw: bool,
    pub details: Option<Details>,
    /// Renomeação inline na própria lista (`(caminho, texto atual)`).
    pub inline_rename: Option<(PathBuf, String)>,
    /// Largura do painel de detalhes, ajustável puxando a borda esquerda (gravada nas configurações).
    pub details_w: f32,
    pub motion: motion::Motion,
    pub maximized: bool,
    /// Índice em `view_modes::MODES`: o modo usado quando a aba está em grade.
    pub zoom: usize,
    pub gesture: Gesture,
    clicks: double_click::Clicks,
    /// Quando um arrasto de aba terminou: o `SelectTab` do mesmo soltar não pode trocar a aba ativa (`tab_drag.rs`).
    tab_dropped: Option<Instant>,
    pub tree: tree::Tree,
    /// Caminho-sentinela de "Este Computador", guardado para a barra lateral poder emprestá-lo.
    pub computer: PathBuf,
    pub trash: PathBuf,
    /// Caminho-sentinela de "Início" e os arquivos abertos recentemente que ele lista.
    pub network: PathBuf,
    pub home: PathBuf,
    recent: Vec<PathBuf>,
    next_tab: u64,
    pub update: UpdateState,
    pub fps: Option<Fps>,
    /// Detector de travadas da interface (`ARBOR_TRACE_STALL`).
    stall: Option<crate::stall::Stall>,
    /// Pastas visitadas, para o Ctrl+K.
    frecency: Frecency,
    /// Abas fechadas (painel, pasta, grade), da mais antiga para a mais recente: Ctrl+Shift+T reabre.
    closed: Vec<(usize, PathBuf, bool)>,
    /// Última sessão gravada; só regrava quando muda.
    saved: Option<Session>,
    /// "Restaurar abas ao abrir" ligado (lido do disco uma vez, na abertura).
    restore: bool,
    /// Vidro nativo ativo (vibrancy/transparência): a aurora fica translúcida e o fundo da janela some.
    pub glass: bool,
    /// Textura da aurora para o tema e o vidro atuais.
    pub aurora: iced::widget::image::Handle,
}

/// Estado da atualização automática mostrado no rodapé.
#[derive(Debug, Clone)]
pub enum UpdateState {
    Idle,
    Available(update::Update),
    Working(update::Progress),
}

/// Medidor de quadros: instantes dos quadros do último segundo.
#[derive(Debug, Default)]
pub struct Fps {
    frames: std::collections::VecDeque<Instant>,
}

impl Fps {
    fn push(&mut self, at: Instant) {
        self.frames.push_back(at);
        while self.frames.front().is_some_and(|f| at.duration_since(*f) > Duration::from_secs(1)) {
            self.frames.pop_front();
        }
    }

    /// Quadros no último segundo e o pior intervalo entre dois quadros, em ms.
    pub fn stats(&self) -> (usize, f32) {
        let worst = self
            .frames
            .iter()
            .zip(self.frames.iter().skip(1))
            .map(|(a, b)| b.duration_since(*a).as_secs_f32() * 1000.0)
            .fold(0.0, f32::max);
        (self.frames.len(), worst)
    }
}

/// "Teste de velocidade": o mesmo que o `arbor-bench`, na pasta aberta, para o usuário conferir os números na máquina dele.
fn speed_test(dir: &std::path::Path) -> String {
    let snap = arbor_core::scan_all(dir, arbor_core::Sort::default());
    if let Some(e) = snap.error {
        return format!("Teste de velocidade: {e}");
    }
    let n = snap.entries.len();
    let listed = snap.elapsed;
    let t = Instant::now();
    let hits = arbor_core::fuzzy::rank_slice("a", &snap.entries, |e| e.name.as_str()).len();
    let filtered = t.elapsed();
    format!(
        "{n} itens: listar, ler metadados e ordenar em {} ms · filtro \"a\" ({hits} achados) em {:.1} ms",
        listed.as_millis(),
        filtered.as_secs_f64() * 1e3
    )
}

pub struct Pane {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

impl Pane {
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
}

/// Números da barra que dependem da pasta inteira (ver `Tab::retally`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tally {
    pub selected_bytes: u64,
    /// Itens ocultos; só contado com filtro digitado, o único lugar que o usa.
    pub hidden: usize,
}

pub struct Tab {
    pub tally: Tally,
    pub id: u64,
    pub path: PathBuf,
    /// Snapshot imutável vindo da listagem; só é copiado se a ordenação mudar enquanto ainda é compartilhado.
    pub entries: Arc<Vec<Entry>>,
    /// Itens e tempo da última listagem completa: o "N itens em X ms" do cabeçalho.
    pub listed: Option<(usize, Duration)>,
    /// Filtro que gerou `view`; se o novo filtro só acrescenta letras, filtra só o resultado anterior.
    view_filter: String,
    /// Índices de `entries` visíveis (após ocultos e filtro), na ordem de exibição.
    pub view: Vec<usize>,
    pub cursor: usize,
    pub selected: HashSet<PathBuf>,
    anchor: usize,
    pub filter: String,
    pub sort: Sort,
    pub loading: bool,
    /// O disco mudou desde a última leitura e a atualização ainda não aconteceu.
    dirty: bool,
    retry_pending: bool,
    settled_at: Instant,
    refreshing: bool,
    generation: u64,
    pub error: Option<String>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub grid: bool,
    /// Selecionar este item quando ele aparecer na listagem (ao subir de pasta, depois de copiar...).
    focus_on_load: Vec<PathBuf>,
    /// Aba de resultados de busca: consulta e se inclui ocultos. `path` é a pasta onde a busca começou.
    pub search: Option<(String, bool)>,
    /// "Agrupar por" na lista em Detalhes; `grouped` são as linhas com cabeçalhos.
    pub group: Option<GroupBy>,
    pub grouped: groups::Grouped,
    /// Subpastas que são repositórios git (têm `.git`), verificadas depois da listagem completa.
    pub repos: HashSet<PathBuf>,
    /// Estado git da pasta aberta, quando ela fica dentro de um repositório.
    pub git: Option<crate::git::GitInfo>,
    /// Itens ocultos na última listagem completa: o aviso "N ocultos" quando eles não aparecem.
    pub hidden: usize,
    /// Aba travada: navegar a partir dela abre outra aba, e ela não fecha junto com as outras.
    pub locked: bool,
    /// Pastas desta listagem já têm o tamanho somado em `entries`; `sizes_stop` cancela a soma em andamento.
    pub dir_sizes: bool,
    /// Branch do git da pasta, mostrada na barra de status.
    pub branch: Option<String>,
    sizes_stop: Arc<AtomicBool>,
    /// Pastas abertas dentro da lista em Detalhes (`nest.rs`) e o recuo de cada linha de `view`.
    pub expanded: HashSet<PathBuf>,
    pub depth: Vec<u16>,
    /// `entries` tem itens de subpastas abertas, além dos desta pasta.
    kids: bool,
    /// Pastas cuja soma ficou incompleta (sem permissão ou erro de leitura): a coluna mostra "?".
    pub unknown_sizes: std::collections::HashSet<PathBuf>,
}

impl Tab {
    fn new(id: u64, path: PathBuf) -> Tab {
        Tab {
            id,
            path,
            entries: Arc::default(),
            listed: None,
            view_filter: String::new(),
            view: vec![],
            cursor: 0,
            selected: HashSet::new(),
            anchor: 0,
            filter: String::new(),
            sort: Sort::default(),
            loading: false,
            dirty: false,
            retry_pending: false,
            settled_at: Instant::now(),
            refreshing: false,
            generation: 0,
            error: None,
            back: vec![],
            forward: vec![],
            scroll_y: 0.0,
            viewport_h: 600.0,
            tally: Tally::default(),
            grid: false,
            focus_on_load: vec![],
            search: None,
            group: None,
            grouped: groups::Grouped::default(),
            repos: HashSet::new(),
            git: None,
            hidden: 0,
            locked: false,
            dir_sizes: false,
            branch: None,
            sizes_stop: Arc::default(),
            expanded: HashSet::new(),
            depth: vec![],
            kids: false,
            unknown_sizes: Default::default(),
        }
    }

    pub fn title(&self) -> String {
        if let Some(q) = self.search.as_ref().and_then(|(q, _)| crate::global_search::query_of(q)) {
            return crate::i18n::tr("Computador: {}").replace("{}", q);
        }
        if flat::is_shelf(&self.search) {
            return tr("Cesta").into();
        }
        if flat::is_dupes(&self.search) {
            return crate::i18n::tr("Duplicados: {}").replace("{}", &ops::name(&self.path));
        }
        if flat::is_flat(&self.search) {
            return crate::i18n::tr("Plana: {}").replace("{}", &ops::name(&self.path));
        }
        if let Some(text) = self.search.as_ref().and_then(|(q, _)| q.strip_prefix(arbor_core::search::CONTENT)) {
            return crate::i18n::tr("Conteúdo: {}").replace("{}", text);
        }
        if let Some((q, _)) = &self.search {
            return crate::i18n::tr("Busca: {}").replace("{}", q);
        }
        if let Some(t) = computer::virtual_title(&self.path) {
            return t.into();
        }
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.path.to_string_lossy().into_owned())
    }

    pub fn current(&self) -> Option<&Entry> {
        self.view.get(self.cursor).map(|&i| &self.entries[i])
    }

    pub fn entry_at(&self, view_index: usize) -> Option<&Entry> {
        self.view.get(view_index).map(|&i| &self.entries[i])
    }

    /// Itens alvo de uma ação: a seleção, ou o item sob o cursor.
    pub fn targets(&self) -> Vec<PathBuf> {
        if self.selected.is_empty() {
            self.current().map(|e| vec![e.path.clone()]).unwrap_or_default()
        } else {
            self.view.iter().map(|&i| &self.entries[i].path).filter(|p| self.selected.contains(*p)).cloned().collect()
        }
    }

    pub fn scroll_id(&self) -> String {
        format!("list-{}", self.id)
    }

    pub fn filter_id(&self) -> String {
        format!("filter-{}", self.id)
    }

    /// Troca ou reordena `entries` mantendo o cursor no mesmo arquivo.
    fn edit_entries(&mut self, show_hidden: bool, f: impl FnOnce(&mut Arc<Vec<Entry>>)) {
        let keep = self.current().map(|e| e.path.clone());
        f(&mut self.entries);
        self.view.clear();
        self.view_filter.clear();
        self.rebuild(show_hidden);
        if let Some(i) = keep.and_then(|p| self.position(&p)) {
            self.cursor = i;
        }
    }

    fn rebuild(&mut self, show_hidden: bool) {
        let keep = self.current().map(|e| e.path.clone());
        // Digitar mais uma letra só pode reduzir o resultado: filtra o que já passou em vez da pasta toda.
        // Com curinga a regra não vale: "a" acha só "a", "a*" acha mais.
        let wildcard = Mask::is_wildcard(&self.filter);
        let narrowing = !wildcard && !self.view_filter.is_empty() && self.filter.starts_with(&self.view_filter) && !self.view.is_empty();
        let candidates: Vec<usize> = if narrowing {
            std::mem::take(&mut self.view)
        } else {
            let nested = self.nest_ok() && !self.expanded.is_empty();
            let root = self.path.as_path();
            // fora do modo árvore, itens de subpastas abertas ficam de fora (grade, busca, agrupar por)
            self.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| (show_hidden || !e.hidden) && (!self.kids || nested || e.path.parent() == Some(root)))
                .map(|(i, _)| i)
                .collect()
        };
        self.view = if self.filter.is_empty() {
            candidates
        } else if let Some(mask) = Mask::parse(&self.filter).filter(|_| wildcard) {
            let entries = &self.entries;
            candidates.into_iter().filter(|&i| mask.matches(&entries[i].name)).collect()
        } else {
            let entries = &self.entries;
            fuzzy::rank_slice(&self.filter, &candidates, |&i| entries[i].name.as_str()).into_iter().map(|k| candidates[k]).collect()
        };
        self.grouped = match self.group {
            Some(by) => groups::build(&mut self.view, &self.entries, by),
            None => groups::Grouped::default(),
        };
        self.depth.clear();
        if self.kids && self.filter.is_empty() && self.nest_ok() {
            self.nest_view();
        }
        self.view_filter.clone_from(&self.filter);
        if !self.filter.is_empty() {
            self.cursor = 0;
        } else if let Some(p) = keep {
            self.cursor = self.position(&p).unwrap_or(self.cursor);
        }
        self.cursor = self.cursor.min(self.view.len().saturating_sub(1));
    }

    /// Linhas da lista em Detalhes: itens mais os cabeçalhos de grupo.
    pub fn row_count(&self) -> usize {
        if self.group.is_some() {
            self.grouped.rows.len()
        } else {
            self.view.len()
        }
    }

    pub fn row_of(&self, view_index: usize) -> usize {
        if self.group.is_some() {
            self.grouped.row_of.get(view_index).copied().unwrap_or(0)
        } else {
            view_index
        }
    }

    pub fn item_at_row(&self, row: usize) -> Option<usize> {
        match self.group {
            Some(_) => match self.grouped.rows.get(row) {
                Some(groups::Row::Item(i)) => Some(*i),
                _ => None,
            },
            None => (row < self.view.len()).then_some(row),
        }
    }

    fn position(&self, path: &Path) -> Option<usize> {
        self.view.iter().position(|&i| self.entries[i].path == path)
    }

    /// Quais de `wanted` estão na lista e a posição do primeiro deles. Uma passada só: colar milhares de arquivos numa
    /// pasta grande com `position` para cada um travava a interface.
    fn locate(&self, wanted: &[PathBuf]) -> Option<(usize, HashSet<PathBuf>)> {
        let order: HashMap<&Path, usize> = wanted.iter().enumerate().map(|(i, p)| (p.as_path(), i)).collect();
        let mut first: Option<(usize, usize)> = None;
        let mut found = HashSet::new();
        for (at, &i) in self.view.iter().enumerate() {
            let path = &self.entries[i].path;
            if let Some(&rank) = order.get(path.as_path()) {
                found.insert(path.clone());
                first = first.min(Some((rank, at))).or(Some((rank, at)));
            }
        }
        first.map(|(_, at)| (at, found))
    }

    /// Soma da seleção e total de ocultos para a barra; a interface lê o resultado em vez de varrer a pasta a cada quadro.
    fn retally(&mut self) {
        let mut left = self.selected.len();
        let mut selected_bytes = 0;
        // o item sob o cursor quase sempre é toda a seleção: nem precisa procurar
        match self.current() {
            Some(e) if left == 1 && self.selected.contains(&e.path) => selected_bytes = e.size,
            _ => {
                for e in self.entries.iter() {
                    if left == 0 {
                        break;
                    }
                    if self.selected.contains(&e.path) {
                        selected_bytes += e.size;
                        left -= 1;
                    }
                }
            }
        }
        let hidden = if self.filter.is_empty() { 0 } else { self.entries.iter().filter(|e| e.hidden).count() };
        self.tally = Tally { selected_bytes, hidden };
    }
}

pub struct Job {
    pub id: u64,
    pub label: String,
    pub done: u64,
    pub total: u64,
    pub current: String,
    /// Esperando outra cópia/movimentação terminar (a fila roda uma transferência por vez).
    pub queued: bool,
    pub paused: bool,
    pub rate: rate::Rate,
    started: std::time::Instant,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    op: Op,
    kind: JobKind,
}

enum JobKind {
    Normal,
    /// Um desfazer; se der certo, `redo` vai para a pilha do Ctrl+Y.
    Undo {
        redo: Option<Op>,
    },
}

pub struct Toast {
    pub id: u64,
    pub text: String,
    pub error: bool,
}

pub enum Overlay {
    None,
    /// Itens com o mesmo nome no destino: substituir, pular ou manter os dois.
    Conflict {
        op: Op,
        clashes: Vec<crate::clash::Clash>,
    },
    Palette {
        query: String,
        selected: usize,
    },
    /// Ctrl+K: pular para uma pasta frequente digitando parte do nome.
    Frecent {
        query: String,
        selected: usize,
    },
    Prompt {
        kind: PromptKind,
        value: String,
    },
    Preview {
        path: PathBuf,
        content: Option<Preview>,
        /// Mostra o arquivo como está, sem a visão formatada.
        raw: bool,
    },
    /// Diff de dois arquivos de texto (Espaço com dois selecionados).
    Diff(diff_files::Pair),
    /// "Propriedades" do item: `None` enquanto lê o disco.
    /// Treemap da pasta: `None` enquanto mede.
    DiskUsage {
        dir: PathBuf,
        nodes: Option<Vec<arbor_core::treemap::Node>>,
    },
    /// Janela de Configurações, na aba `prefs::TABS[tab]`.
    Settings {
        tab: usize,
    },
    Properties {
        path: PathBuf,
        props: Option<Vec<(String, String)>>,
        preview: Option<Preview>,
    },
    Menu(Menu),
    Jump(jump::Jump),
    /// Painel do repositório Git: branch atual, alterações, worktrees e branches locais.
    Git,
    /// Diálogo "Abrir com…" nativo para Linux/macOS (`.desktop` / `.app`).
    OpenWith {
        file: PathBuf,
        apps: Option<Vec<crate::open_with::AppEntry>>,
    },
    /// Pergunta antes do que não tem volta (excluir de vez, esvaziar a Lixeira).
    Confirm {
        text: String,
        action: trash_view::Irreversible,
    },
    /// Soltou itens com o botão direito sobre uma pasta: copiar, mover ou criar atalho aqui.
    DropChoice {
        paths: Vec<PathBuf>,
        dest: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAction {
    Copy,
    Move,
    Shortcut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    Search,
    ContentSearch,
    Rename,
    /// F2 com vários itens selecionados: modelo ("Foto {n:3}") ou troca ("antigo => novo").
    BatchRename,
    NewFolder,
    NewFile,
    GoTo,
    OpenWith,
    SelectMask,
    DeselectMask,
    SaveLayout,
    OpenLayout,
    GlobalSearch,
}

impl PromptKind {
    pub fn title(self) -> &'static str {
        match self {
            PromptKind::Search => "Buscar nesta pasta e subpastas (palavras, ou *.pdf)",
            PromptKind::ContentSearch => "Buscar texto dentro dos arquivos desta pasta e subpastas",
            PromptKind::Rename => "Renomear",
            PromptKind::BatchRename => "Renomear em lote",
            PromptKind::NewFolder => "Nova pasta",
            PromptKind::NewFile => "Novo documento de texto",
            PromptKind::GoTo => "Ir para",
            PromptKind::OpenWith => "Abrir com (programa)",
            PromptKind::SelectMask => "Selecionar (ex.: *.jpg;*.png)",
            PromptKind::DeselectMask => "Tirar da seleção (ex.: *.tmp)",
            PromptKind::SaveLayout => "Salvar abas e painéis como layout (nome)",
            PromptKind::OpenLayout => "Abrir layout (nome)",
            PromptKind::GlobalSearch => "Buscar no computador inteiro (índice do sistema)",
        }
    }
}

pub const PALETTE_INPUT: &str = "palette-input";
pub const JUMP_INPUT: &str = "jump-input";
pub const PROMPT_INPUT: &str = "prompt-input";
pub const INLINE_RENAME_INPUT: &str = "inline-rename-input";

#[derive(Debug, Clone)]
pub enum Message {
    Listed {
        tab: u64,
        generation: u64,
        snap: Snapshot,
    },
    Key {
        key: Key,
        modifiers: Modifiers,
        text: Option<String>,
        captured: bool,
    },
    Modifiers(Modifiers),
    Resized(Size),
    Dropped(PathBuf),
    /// Todos os arquivos soltos de uma vez já chegaram.
    DropEnded,
    Run(Cmd),
    ContextMenu {
        tab: u64,
        index: Option<usize>,
    },
    SidebarMenu(PathBuf),
    /// Botão direito na barra de endereço, sobre um degrau ou sobre a pasta aberta.
    AddressMenu {
        tab: u64,
        path: PathBuf,
    },
    OpenMenu(MenuKind),
    MenuRun(Cmd),
    JumpOpen {
        kind: JumpKind,
        dir: Option<PathBuf>,
    },
    JumpListed {
        generation: u64,
        dirs: Vec<PathBuf>,
    },
    JumpPick(usize),
    JumpHover(usize),
    MenuHover(usize),
    /// O mouse passou sobre um item do submenu.
    SubmenuHover(usize),
    /// Fim da tolerância antes de trocar ou fechar um submenu.
    MenuIntent(u64),
    EditorOpened(Result<(), String>),
    Suggested {
        generation: u64,
        items: Vec<PathBuf>,
    },
    SuggestPick(usize),
    Zoom(bool),
    Created(Result<PathBuf, String>),
    /// Resultado de uma tarefa em segundo plano para virar aviso (verde) ou erro.
    Notice(Result<String, String>),
    TreeToggle(PathBuf),
    /// Clique numa busca salva da barra lateral e o "×" que a remove.
    OpenSearch(usize),
    /// Seta ao lado de uma pasta na lista em Detalhes: abre ou fecha o conteúdo no lugar.
    ToggleExpand {
        tab: u64,
        path: PathBuf,
    },
    /// Conteúdo de uma pasta expandida (`None` se a leitura falhou).
    Expanded {
        tab: u64,
        generation: u64,
        dir: PathBuf,
        snap: Option<Snapshot>,
    },
    RemoveSearch(usize),
    TrashListed(Result<Vec<Entry>, String>),
    TrashDone(Result<String, String>),
    Confirmed,
    Ejected(Result<(), String>),
    /// Compartilhamento montado pelo GVFS (Linux): a aba troca o caminho UNC pela pasta montada.
    #[cfg(target_os = "linux")]
    Mounted {
        tab: u64,
        result: Result<PathBuf, String>,
    },
    /// Varredura periódica de discos: só atualiza a tela se um volume entrou ou saiu.
    DrivesPolled(Vec<Drive>),
    DrivesTick,
    TreeLoaded {
        path: PathBuf,
        dirs: Vec<PathBuf>,
    },
    PressItem {
        tab: u64,
        index: usize,
    },
    PressEmpty(u64),
    /// Propriedades: `None` troca "somente leitura"; `Some(bit)` inverte um bit de permissão (`0o400`...).
    ChangePermission {
        path: PathBuf,
        bit: Option<u32>,
    },
    /// Caixa de seleção da linha: liga ou desliga só este item, sem mexer nos outros.
    ToggleCheck {
        tab: u64,
        index: usize,
    },
    BandMove {
        tab: u64,
        at: iced::Point,
    },
    PointerMoved(iced::Point),
    PointerUp,
    PointerUpRight,
    PressItemRight {
        tab: u64,
        index: usize,
    },
    DropChoose(DropAction),
    ColResizeStart(crate::columns::Col),
    /// Move a coluna uma posição para a esquerda ou direita na ordem exibida.
    ColMove {
        col: crate::columns::Col,
        left: bool,
    },
    HeaderMenu,
    DragOver(Option<PathBuf>),
    DragLeave {
        from: PathBuf,
        back: Option<PathBuf>,
    },
    DetailsLoaded {
        path: PathBuf,
        preview: Preview,
        props: Vec<(String, String)>,
        link: Option<details::LinkInfo>,
    },
    /// Navega até o destino de um link simbólico (ou à pasta que o contém).
    GoToLinkTarget(PathBuf),
    /// Recalcular "Início" (fixados, frequentes e recentes) e o resultado lido do disco.
    HomeRefresh,
    HomeListed(Vec<Entry>),
    /// Calcular o SHA-256 do arquivo do painel de detalhes, e o resultado.
    HashFile(PathBuf),
    Hashed {
        path: PathBuf,
        result: Result<String, String>,
    },
    Click {
        tab: u64,
        index: usize,
    },
    /// O mouse entrou (`over`) ou saiu de um item da lista, da grade ou de um bloco.
    Hover {
        tab: u64,
        index: usize,
        over: bool,
    },
    Activate {
        tab: u64,
        index: usize,
    },
    Scrolled {
        tab: u64,
        viewport: Viewport,
    },
    /// Tamanho da área da lista. O `Scrolled` só chega quando há o que rolar.
    ListSized {
        tab: u64,
        size: Size,
    },
    Navigate(PathBuf),
    NavigateIn {
        tab: u64,
        path: PathBuf,
    },
    SelectTab {
        pane: usize,
        index: usize,
    },
    /// Botão apertado numa aba (o `SelectTab` só chega ao soltar): começa o arrasto.
    TabPress {
        pane: usize,
        index: usize,
    },
    CloseTabAt {
        pane: usize,
        index: usize,
    },
    /// Botão direito numa aba.
    TabMenu {
        pane: usize,
        index: usize,
    },
    NewTabIn(usize),
    /// Mouse entrou ou saiu da barra lateral recolhida.
    SidebarHover(bool),
    FocusPane(usize),
    SortBy {
        tab: u64,
        key: SortKey,
    },
    FilterChanged {
        tab: u64,
        value: String,
    },
    FilterSubmit,
    PaletteQuery(String),
    JumpQuery(String),
    JumpRun(usize),
    PaletteRun(usize),
    PaletteHover(usize),
    PromptChanged(String),
    PromptSubmit,
    CloseOverlay,
    SettingsTab(usize),
    /// O sistema mudou entre claro e escuro.
    SystemTheme(iced::theme::Mode),
    /// Alterna a preferência (ou, com valor, grava essa opção) e volta ao padrão com `None` + reset.
    Pref {
        key: &'static str,
        value: Option<String>,
    },
    PrefReset(&'static str),
    PickTheme(crate::palettes::Palette),
    /// Alternar Formatado/Bruto no preview.
    PreviewRaw(bool),
    /// Seta da tira de miniaturas do preview (-1 ou +1).
    PreviewStep(isize),
    /// Miniatura clicada na tira (índice da vista).
    PreviewPick(usize),
    /// Tocar ou pausar a mídia da prévia (ou a do mini player).
    PlayToggle,
    /// Saltar segundos (negativo volta).
    PlaySkip(f64),
    /// Modo compacto: segue tocando num mini player no rodapé.
    PlayDock,
    /// Mini player: voltar à prévia completa, ou fechar (para de tocar).
    PlayExpand,
    PlayClose,
    /// Arrastando a barra de posição, e o fim do arrasto.
    PlayScrub(f64),
    PlayScrubEnd,
    /// Playlist do mini player: anterior (-1) ou próximo (+1), item clicado e mostrar/recolher a lista.
    PlayStep(isize),
    PlayPick(usize),
    PlaylistToggle,
    /// Mídia lida para tocar direto no rodapé (Shift+Espaço ou playlist); `fallback` abre a prévia se não tocar.
    CompactLoaded {
        path: PathBuf,
        content: Preview,
        fallback: bool,
    },
    PlayerEvent(u64, crate::media::player::Event),
    /// Link clicado num Markdown do preview.
    PreviewLink(String),
    DiffLoaded {
        old: PathBuf,
        new: PathBuf,
        content: Result<crate::text_diff::Outcome, crate::text_diff::Failure>,
    },
    DiffScrolled(Viewport),
    /// Troca os lados do diff aberto.
    DiffSwap,
    /// Leva o par do diff aberto para a ferramenta externa.
    DiffExternal,
    PreviewLoaded {
        path: PathBuf,
        raw: bool,
        content: Preview,
    },
    WaveLoaded {
        path: PathBuf,
        wave: Option<iced::widget::image::Handle>,
    },
    Thumb {
        path: PathBuf,
        thumb: media::Thumb,
    },
    Extras(Vec<(PathBuf, crate::extra_cols::Extra)>),
    Job {
        id: u64,
        event: JobEvent,
    },
    CancelJob(u64),
    /// Dispensa (ou expira) um cartão de operação concluída.
    CardDismiss(u64),
    CardUndo(u64),
    DiskScanned {
        dir: PathBuf,
        nodes: Option<Vec<arbor_core::treemap::Node>>,
    },
    DiskOpen(PathBuf),
    DiskGo(PathBuf),
    /// Texto para o aviso do rodapé, vindo de uma tarefa em segundo plano.
    Info(String),
    /// Itens de um compactado já extraídos para o cache, prontos para a área de transferência.
    ArchiveCopied(Result<Vec<PathBuf>, String>),
    /// Resultado de abrir um arquivo de dentro de um compactado.
    Opened {
        name: String,
        result: Result<(), String>,
    },
    PauseJob(u64),
    /// Resposta do diálogo de conflito; `None` cancela.
    ResolveConflict(Option<Conflict>),
    /// "Só os mais novos": substitui onde a origem é mais recente e pula o resto.
    KeepNewer,
    ToastExpired(u64),
    DirChanged(PathBuf),
    /// Fim da espera entre duas atualizações da mesma pasta.
    DirDirty(u64),
    Places(Vec<Drive>),
    Glass(bool),
    /// Janela sem moldura do sistema: arrastar, redimensionar e os três botões vêm da barra de título.
    Window(WindowAction),
    Frame(Instant),
    /// Quadro de animação: só redesenha (a posição sai do relógio na `view`).
    MotionTick,
    StallTick(Instant),
    /// Janela maximizada some com o contorno de 1 px (encostaria na borda da tela).
    Maximized(bool),
    PropsLoaded {
        path: PathBuf,
        preview: Preview,
        props: Vec<(String, String)>,
    },
    /// Começou a puxar a borda esquerda do painel de detalhes.
    DetailsResizeStart,
    /// Recolhe ou expande um grupo da barra lateral.
    SidebarToggle(SidebarGroup),
    /// Começou a puxar a borda direita da barra lateral.
    SidebarResizeStart,
    Repos {
        tab: u64,
        dir: PathBuf,
        repos: HashSet<PathBuf>,
    },
    Git {
        tab: u64,
        dir: PathBuf,
        info: Option<crate::git::GitInfo>,
    },
    Branch {
        tab: u64,
        dir: PathBuf,
        branch: Option<String>,
    },
    /// Abre o painel de branches e worktrees do repositório da aba ativa.
    GitOpen,
    /// Navega até um worktree (na aba atual ou numa aba nova).
    OpenWorktree(PathBuf),
    OpenWorktreeNewTab(PathBuf),
    /// Ações interativas no painel Git (executadas fora da interface).
    GitSwitch(String),
    GitStage {
        path: String,
        stage: bool,
    },
    GitActionDone(Result<String, String>),
    GitRefresh,
    /// Lista de apps carregada para "Abrir com…".
    OpenWithLoaded {
        file: PathBuf,
        apps: Vec<crate::open_with::AppEntry>,
    },
    OpenWithRun {
        file: PathBuf,
        exec: String,
    },
    OpenWithManual,
    /// Renomeação inline na lista (F2): digitação e confirmação.
    InlineRenameChanged(String),
    InlineRenameSubmit,
    DirSizes {
        tab: u64,
        dir: PathBuf,
        sizes: Option<Vec<(PathBuf, arbor_core::du::Size)>>,
    },
    UpdateCheck {
        manual: bool,
    },
    UpdateChecked {
        manual: bool,
        result: Result<Option<update::Update>, String>,
    },
    UpdateInstall,
    UpdateProgress(update::Progress),
    UpdateRestart,
    UpdateDismiss,
    /// Outra execução do arbor pediu esta pasta (ou só uma janela nova, se `None`).
    Remote(Option<PathBuf>),
}

impl App {
    pub fn boot() -> (App, Task<Message>) {
        let start = instance::start_arg().and_then(start_dir).unwrap_or_else(computer::path);
        let second = dirs::download_dir().filter(|d| d.is_dir()).unwrap_or_else(|| start.clone());
        let has_arg = std::env::args_os().nth(1).is_some();
        let restore = session::restore_enabled();
        let palette = crate::palettes::load();
        crate::palettes::set(palette);
        let restored = if !has_arg && restore { Session::load() } else { None };
        let mut app = App {
            panes: [
                Pane { tabs: vec![Tab::new(0, start.clone())], active: 0 },
                Pane { tabs: vec![Tab::new(1, second.clone())], active: 0 },
            ],
            active: 0,
            dual: false,
            sync_nav: false,
            closed: vec![],
            saved: None,
            shown: [None; 2],
            restore,
            overlay: Overlay::None,
            jobs: vec![],
            next_job: 0,
            undo: undo_store::load(),
            redo: vec![],
            clip: None,
            dropped: vec![],
            sysclip: Default::default(),
            toast: None,
            cards: Default::default(),
            disk_stop: Arc::new(AtomicBool::new(false)),
            next_toast: 0,
            palette,
            checkboxes: crate::prefs::flag("checkboxes"),
            compact: crate::prefs::flag("compact"),
            vertical_tabs: crate::session::setting("vertical_tabs").as_deref() == Some("true"),
            sidebar_hide: crate::session::setting("sidebar_autohide").as_deref() == Some("true"),
            sidebar_hover: false,
            folder_sizes: folder_sizes::enabled(),
            show_hidden: false,
            hide_ext: false,
            thumbs: HashMap::new(),
            extras: HashMap::new(),
            modifiers: Modifiers::default(),
            window: Size::new(1280.0, 800.0),
            places: computer::places(),
            drives: vec![],
            pins: pins::load(pins::file().as_deref()),
            searches: saved_searches::load(saved_searches::file().as_deref()),
            views: crate::folder_views::FolderViews::load(crate::folder_views::FolderViews::default_file()),
            columns: crate::columns::Columns::load(crate::columns::Columns::file().as_deref()),
            menu_target: None,
            suggest: Default::default(),
            details_on: false,
            hover: None,
            preview_raw: false,
            playing: None,
            play_seq: 0,
            compact_want: None,
            playlist_open: false,
            scrubbing: None,
            details: None,
            inline_rename: None,
            details_w: details::saved_width(),
            sidebar: sidebar::SidebarState::load(),
            motion: Default::default(),
            maximized: false,
            zoom: crate::view_modes::DEFAULT,
            gesture: Gesture::None,
            clicks: double_click::Clicks::default(),
            tab_dropped: None,
            // "Este Computador" começa aberto na barra lateral, mostrando os discos
            tree: tree::Tree { open: [computer::path()].into(), ..Default::default() },
            computer: computer::path(),
            trash: trashbin::path(),
            home: home::path(),
            network: discovery::path(),
            recent: home::load(),
            next_tab: 2,
            update: UpdateState::Idle,
            fps: None,
            stall: crate::stall::threshold_from_env().map(|t| crate::stall::Stall::new(t, Instant::now())),
            frecency: load_frecency(),
            glass: false,
            aurora: crate::aurora::render(palette, 1.0),
        };
        let lists = match restored {
            Some(session) => app.restore(session),
            None => Task::batch([app.load(0, start, false), app.load(1, second, false)]),
        };
        crate::i18n::init();
        if crate::name_index::enabled() {
            crate::name_index::start();
        }
        let tasks = Task::batch([
            window::oldest().and_then(|id| window::run(id, crate::glass::apply)).map(Message::Glass),
            fit_monitor(),
            lists,
            scan_drives(),
            if update::auto_enabled() {
                Task::perform(tokio::time::sleep(update::FIRST_CHECK), |_| Message::UpdateCheck { manual: false })
            } else {
                Task::none()
            },
        ]);
        let resume = match crate::copy_opts::interrupted() {
            Some((_, n)) => app.notify(
                trf(
                    "Uma cópia foi interrompida (faltam {}). Paleta: \"Retomar cópia interrompida\"",
                    &[&crate::i18n::count(n, "1 arquivo", "{} arquivos")],
                ),
                false,
            ),
            None => Task::none(),
        };
        let system = if crate::prefs::flag("theme_auto") { iced::system::theme().map(Message::SystemTheme) } else { Task::none() };
        (app, Task::batch([tasks, resume, system]))
    }

    /// Recria as abas da sessão salva e já começa a listar todas elas.
    fn restore(&mut self, session: Session) -> Task<Message> {
        self.dual = session.dual;
        self.active = session.active;
        let mut tasks = Vec::new();
        for (pane, (active, tabs)) in session.panes.into_iter().enumerate() {
            let mut list = Vec::new();
            for (path, grid) in tabs {
                let mut tab = Tab::new(self.next_tab, path.clone());
                self.next_tab += 1;
                tab.grid = grid;
                tasks.push(Self::load_tab(&mut tab, path, false));
                list.push(tab);
            }
            self.panes[pane] = Pane { tabs: list, active };
        }
        Task::batch(tasks)
    }

    fn session(&self) -> Session {
        let pane = |p: &Pane| (p.active, p.tabs.iter().map(|t| (t.path.clone(), t.grid)).collect());
        Session { dual: self.dual, active: self.active, panes: [pane(&self.panes[0]), pane(&self.panes[1])] }
    }

    /// Grava a sessão se ela mudou (e se restaurar estiver ligado). Barato: compara poucas strings.
    fn persist(&mut self) {
        if !self.restore {
            return;
        }
        let now = self.session();
        if self.saved.as_ref() != Some(&now) {
            now.save();
            self.saved = Some(now);
        }
    }

    pub fn title(&self) -> String {
        format!("{} · arbor", self.tab().title())
    }

    fn set_palette(&mut self, p: crate::palettes::Palette) -> Task<Message> {
        self.palette = p;
        crate::palettes::set(p);
        self.refresh_aurora();
        match crate::palettes::save(p) {
            Ok(()) => Task::none(),
            Err(e) => self.notify(trf("Não salvou o tema: {}", &[&e]), true),
        }
    }

    /// Mais translúcida com vidro nativo, para o material do sistema aparecer; opaca sem ele.
    fn refresh_aurora(&mut self) {
        self.aurora = crate::aurora::render(self.palette, if self.glass { 0.62 } else { 1.0 });
    }

    pub fn tab(&self) -> &Tab {
        self.panes[self.active].tab()
    }

    fn tab_mut(&mut self) -> &mut Tab {
        self.panes[self.active].tab_mut()
    }

    fn other_pane(&self) -> usize {
        1 - self.active
    }

    fn find_tab(&mut self, id: u64) -> Option<&mut Tab> {
        self.panes.iter_mut().flat_map(|p| p.tabs.iter_mut()).find(|t| t.id == id)
    }

    fn pane_of(&self, id: u64) -> Option<usize> {
        self.panes.iter().position(|p| p.tabs.iter().any(|t| t.id == id))
    }

    /// Largura reservada à barra lateral: aberta, ou só a faixa quando recolhida (a aberta flutua por cima).
    pub fn side_w(&self) -> f32 {
        if self.vertical_tabs && self.sidebar_hide {
            RAIL_W
        } else {
            self.open_side_w()
        }
    }

    /// Barra lateral mais o filete ou a alça que a separa dos arquivos.
    pub fn side_total(&self) -> f32 {
        let divider = if self.vertical_tabs && self.sidebar_hide { 1.0 } else { crate::view::SPLIT_W };
        self.side_w() + divider
    }

    /// Largura da barra lateral aberta: respeita o tamanho ajustado pelo usuário e cabe na janela.
    pub fn open_side_w(&self) -> f32 {
        if self.window.width < COMPACT_W {
            sidebar::clamp_width(self.sidebar.width.min(SIDEBAR_COMPACT_W), self.window.width)
        } else {
            sidebar::clamp_width(self.sidebar.width, self.window.width)
        }
    }

    /// Largura da lista de um painel (para decidir quais colunas cabem).
    pub fn list_width(&self) -> f32 {
        self.grid_width() + 20.0
    }

    pub fn grid_cols(&self) -> usize {
        ((self.grid_width() / self.cell_w()).floor() as usize).max(1)
    }

    fn grid_width(&self) -> f32 {
        let panes = if self.dual { 2.0 } else { 1.0 };
        // Painel de detalhes aberto tira largura da grade; sem isso a última coluna sai cortada.
        let details = if self.details_on { self.details_w + crate::view::SPLIT_W } else { 0.0 };
        // painéis encostados (filete de 1 px entre eles) e o recuo da grade
        (self.window.width - self.side_total() - details - (panes - 1.0)) / panes - 20.0
    }

    pub fn mode(&self) -> &'static crate::view_modes::Mode {
        &crate::view_modes::MODES[self.zoom]
    }

    pub fn cell_w(&self) -> f32 {
        if self.mode().shape == crate::view_modes::Shape::Content {
            return self.grid_width().clamp(200.0, crate::columns::LIST_MAX);
        }
        self.mode().w
    }

    pub fn cell_h(&self) -> f32 {
        self.mode().h
    }

    pub fn row_h(&self) -> f32 {
        if self.compact {
            ROW_H_COMPACT
        } else {
            ROW_H_NORMAL
        }
    }

    /// Ctrl+roda como no Explorer: Detalhes → Lista → Blocos → ícones pequenos … extra grandes, e de volta.
    fn zoom(&mut self, larger: bool) -> Task<Message> {
        let grid = self.tab().grid;
        let Some(next) = crate::view_modes::step(grid.then_some(self.zoom), larger) else {
            return if grid { self.run(Cmd::ToggleGrid) } else { Task::none() };
        };
        let changed = next != self.zoom;
        self.zoom = next;
        if !grid {
            return self.run(Cmd::ToggleGrid);
        }
        if !changed {
            return Task::none();
        }
        let id = self.tab().id;
        Task::batch([self.reveal_cursor(id), self.request_thumbs(id)])
    }

    /// Ctrl+Shift+1..8 como no Explorer: troca direto para Ícones extra grandes … Conteúdo.
    fn set_view_mode(&mut self, mode: Option<usize>) -> Task<Message> {
        let grid = self.tab().grid;
        let Some(next) = mode else {
            return if grid { self.run(Cmd::ToggleGrid) } else { Task::none() };
        };
        let changed = next != self.zoom;
        self.zoom = next;
        if !grid {
            return self.run(Cmd::ToggleGrid);
        }
        if !changed {
            return Task::none();
        }
        let id = self.tab().id;
        Task::batch([self.reveal_cursor(id), self.request_thumbs(id)])
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = event::listen_with(|event, status, _| match event {
            Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) if pointer::ctrl() => {
                let y = match delta {
                    iced::mouse::ScrollDelta::Lines { y, .. } | iced::mouse::ScrollDelta::Pixels { y, .. } => y,
                };
                (y != 0.0).then_some(Message::Zoom(y > 0.0))
            }
            Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                pointer::track(&event);
                pointer::armed().then_some(Message::PointerMoved(position))
            }
            // Sempre, mesmo sem gesto armado: num toque rápido o soltar chega antes de o apertar ser tratado. Perdê-lo
            // deixava o gesto preso, e o próximo movimento arrastava o arquivo sem botão nenhum apertado.
            Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Message::PointerUp),
            // Sempre, mesmo sem gesto armado: soltar fora da janela não pode deixar o gesto preso.
            Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Right)) => Some(Message::PointerUpRight),
            // Botões laterais do mouse voltam e avançam.
            Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Back)) => Some(Message::Run(Cmd::Back)),
            Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Forward)) => Some(Message::Run(Cmd::Forward)),
            // Num+ / Num− / Num* selecionam por máscara e invertem, como no Total Commander.
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character(c),
                location: keyboard::Location::Numpad,
                modifiers,
                ..
            }) if status == event::Status::Ignored && !modifiers.command() && !modifiers.alt() && matches!(c.as_str(), "+" | "-" | "*") => {
                Some(Message::Run(match c.as_str() {
                    "+" => Cmd::SelectMask,
                    "-" => Cmd::DeselectMask,
                    _ => Cmd::InvertSelection,
                }))
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, text, .. }) => {
                Some(Message::Key { key, modifiers, text: text.map(|t| t.to_string()), captured: status == event::Status::Captured })
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                pointer::set_ctrl(m.command());
                Some(Message::Modifiers(m))
            }
            Event::Window(window::Event::Resized(size)) => Some(Message::Resized(size)),
            Event::Window(window::Event::FileDropped(path)) => Some(Message::Dropped(path)),
            _ => None,
        });
        let visible = if self.dual { &self.panes[..] } else { &self.panes[self.active..=self.active] };
        let watchers = visible
            .iter()
            .filter(|p| !computer::is_virtual(&p.tab().path))
            .map(|p| Subscription::run_with(p.tab().path.clone(), watch::watch).map(Message::DirChanged));
        let fps = if self.fps.is_some() { window::frames().map(Message::Frame) } else { Subscription::none() };
        // `window::frames` só chega quando algo já pediu redesenho; um relógio garante os quadros da animação
        let motion = if self.motion.animating(Instant::now()) {
            iced::time::every(motion::FRAME).map(|_| Message::MotionTick)
        } else {
            Subscription::none()
        };
        let updates = if update::auto_enabled() {
            iced::time::every(update::EVERY).map(|_| Message::UpdateCheck { manual: false })
        } else {
            Subscription::none()
        };
        let stall =
            if self.stall.is_some() { iced::time::every(crate::stall::PERIOD).map(Message::StallTick) } else { Subscription::none() };
        let remote = Subscription::run(instance::requests).map(Message::Remote);
        let system_theme = iced::system::theme_changes().map(Message::SystemTheme);
        let drives = iced::time::every(DRIVES_EVERY).map(|_| Message::DrivesTick);
        Subscription::batch(std::iter::once(keys).chain(watchers).chain([fps, stall, motion, updates, drives, remote, system_theme]))
    }

    // ---------- navegação e listagem ----------

    /// Lista `path` na aba ativa do painel `pane`. `refresh` mantém os itens atuais até a nova lista chegar.
    fn load(&mut self, pane: usize, path: PathBuf, refresh: bool) -> Task<Message> {
        let view = (!refresh).then(|| self.views.get(&path));
        let tab = self.panes[pane].tab_mut();
        if let Some(v) = view {
            tab.sort = v.sort;
            tab.grid = v.grid;
            tab.group = v.group;
        }
        Self::load_tab(tab, path, refresh)
    }

    fn load_tab(tab: &mut Tab, path: PathBuf, refresh: bool) -> Task<Message> {
        tab.generation += 1;
        folder_sizes::cancel(tab);
        tab.loading = true;
        tab.dirty = false; // esta leitura já enxerga o que mudou até agora
        tab.refreshing = refresh;
        if !refresh {
            tab.focus_on_load.retain(|p| p.parent() == Some(path.as_path()));
            tab.path = path.clone();
            tab.entries = Arc::default();
            tab.view.clear();
            tab.view_filter.clear();
            tab.listed = None;
            tab.selected.clear();
            tab.cursor = 0;
            tab.scroll_y = 0.0;
            tab.filter.clear();
            tab.error = None;
        }
        let (id, generation, sort) = (tab.id, tab.generation, tab.sort);
        let scroll = if refresh { Task::none() } else { op::scroll_to(tab.scroll_id(), AbsoluteOffset { x: 0.0, y: 0.0 }) };
        if computer::is(&path) {
            return Task::batch([scan_drives(), scroll]);
        }
        if trashbin::is(&path) {
            return Task::batch([scan_trash(), scroll]);
        }
        if home::is(&path) {
            return Task::batch([Task::done(Message::HomeRefresh), scroll]);
        }
        if discovery::is(&path) {
            tab.search = None;
            return Task::batch([
                Task::run(listing::list_network(sort), move |snap| Message::Listed { tab: id, generation, snap }),
                scroll,
            ]);
        }
        #[cfg(target_os = "linux")]
        if let Some((server, share)) = network::split_share(&path) {
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || network::mount_share(&server, &share)).await.unwrap_or_else(|e| Err(e.to_string()))
                },
                move |result| Message::Mounted { tab: id, result },
            );
        }
        if let Some(server) = network::server_root(&path) {
            tab.search = None;
            return Task::batch([
                Task::run(listing::list_shares(server, sort), move |snap| Message::Listed { tab: id, generation, snap }),
                scroll,
            ]);
        }
        let stream = match (tab.search.clone(), archive::split(&path)) {
            (Some((query, _)), _) if refresh && crate::global_search::query_of(&query).is_some() => {
                let q = crate::global_search::query_of(&query).unwrap_or_default().to_string();
                Task::run(listing::global(q, sort), move |snap| Message::Listed { tab: id, generation, snap })
            }
            (Some((query, _)), _) if refresh && query == crate::shelf::QUERY => {
                Task::run(listing::shelf(sort), move |snap| Message::Listed { tab: id, generation, snap })
            }
            (Some((query, hidden)), _) if refresh && query == arbor_core::dupes::QUERY => {
                Task::run(listing::dupes(path, hidden), move |snap| Message::Listed { tab: id, generation, snap })
            }
            (Some((query, hidden)), _) if refresh => {
                Task::run(listing::search(path, query, sort, hidden), move |snap| Message::Listed { tab: id, generation, snap })
            }
            (_, Some((file, inner))) => {
                tab.search = None;
                Task::run(listing::list_archive(file, inner, sort), move |snap| Message::Listed { tab: id, generation, snap })
            }
            _ => {
                tab.search = None;
                Task::run(listing::list(path, sort), move |snap| Message::Listed { tab: id, generation, snap })
            }
        };
        Task::batch([stream, scroll])
    }

    fn navigate(&mut self, pane: usize, path: PathBuf) -> Task<Message> {
        let old = self.panes[pane].tab().path.clone();
        let task = self.navigate_one(pane, path.clone());
        let follow = self.follow(pane, &old, &path);
        Task::batch([task, follow])
    }

    fn navigate_one(&mut self, pane: usize, path: PathBuf) -> Task<Message> {
        let tab = self.panes[pane].tab_mut();
        let same = tab.path == path;
        // na busca e na visão plana `path` é a pasta de partida: pedir por ela sai dos resultados
        if same && tab.search.is_none() {
            return Task::none();
        }
        if tab.locked {
            return self.new_tab_at(pane, path);
        }
        if !same {
            let tab = self.panes[pane].tab_mut();
            let old = std::mem::replace(&mut tab.path, path.clone());
            tab.back.push(old);
            tab.forward.clear();
        }
        self.load(pane, path, false)
    }

    fn go_up(&mut self) -> Task<Message> {
        let tab = self.tab();
        // \\servidor sobe para "Rede", e "Rede" para "Este Computador", como no Explorer.
        let parent = if network::server_root(&tab.path).is_some() {
            discovery::path()
        } else if discovery::is(&tab.path) {
            computer::path()
        } else if computer::is_virtual(&tab.path) {
            return Task::none();
        } else {
            // Acima da raiz de um disco fica "Este Computador"; \\servidor\compartilhamento sobe para o servidor.
            tab.path.parent().map(Path::to_path_buf).or_else(|| network::share_parent(&tab.path)).unwrap_or_else(computer::path)
        };
        let child = tab.path.clone();
        let pane = self.active;
        let task = self.navigate(pane, parent);
        self.tab_mut().focus_on_load = vec![child];
        task
    }

    fn history(&mut self, back: bool) -> Task<Message> {
        if self.tab().locked {
            return self.notify("Aba travada: destrave para voltar ou avançar", false);
        }
        let tab = self.tab_mut();
        let target = if back { tab.back.pop() } else { tab.forward.pop() };
        let Some(target) = target else { return Task::none() };
        let current = tab.path.clone();
        if back {
            tab.forward.push(current.clone())
        } else {
            tab.back.push(current.clone())
        }
        tab.focus_on_load = vec![current];
        let pane = self.active;
        self.load(pane, target, false)
    }

    fn open_entry(&mut self, pane: usize, entry: Entry) -> Task<Message> {
        // Compactados abrem como pasta (Shift+Enter abre no app do sistema).
        if entry.is_dir || (archive::is_archive(&entry.path) && entry.path.is_file()) {
            self.navigate(pane, entry.path)
        } else if archive::split(&entry.path).is_some() {
            // Arquivo de dentro de um compactado: extrai para o cache e abre de lá.
            let name = entry.name.clone();
            let path = entry.path;
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        let real = arbor_core::materialize::real(&path).map_err(|e| e.to_string())?;
                        launch::open(&real)
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
                },
                move |r| Message::Opened { name: name.clone(), result: r },
            )
        } else {
            match launch::open(&entry.path) {
                Ok(()) => {
                    home::record(&mut self.recent, &entry.path);
                    home::save(&self.recent);
                    Task::none()
                }
                Err(e) => self.notify(trf("Não abriu {}: {}", &[&entry.name, &e]), true),
            }
        }
    }

    fn on_listed(&mut self, id: u64, generation: u64, snap: Snapshot) -> Task<Message> {
        let show_hidden = self.show_hidden;
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        if tab.generation != generation {
            return Task::none();
        }
        // Ao atualizar uma pasta já aberta, os itens antigos ficam na tela até a lista nova estar completa.
        if tab.refreshing && !snap.complete {
            return Task::none();
        }
        // A ordenação pode ter mudado enquanto a lista era lida; o snapshot veio na ordem antiga.
        // "Este Computador" chega já agrupado (pastas, depois discos); só reordena se pedirem.
        let sort = tab.sort;
        let grouped = computer::is(&tab.path) || home::is(&tab.path);
        // Sem isto o cursor acompanhava o primeiro arquivo do trecho inicial (a ordem do disco) até onde a ordenação o
        // levasse: abrir uma pasta grande marcava um item qualquer, às vezes fora da tela.
        let untouched = !tab.refreshing && tab.cursor == 0 && tab.selected.is_empty();
        tab.kids = false; // o snapshot novo traz só os itens desta pasta; `reopen_expanded` relê as abertas
        tab.edit_entries(show_hidden, |entries| {
            *entries = snap.entries;
            if !grouped && !entries.is_sorted_by(|a, b| arbor_core::compare(a, b, sort).is_le()) {
                sort_entries(Arc::<Vec<Entry>>::make_mut(entries), sort);
            }
        });
        if untouched {
            tab.cursor = 0;
        }
        let complete = snap.complete;
        if complete {
            if !tab.refreshing && snap.error.is_none() {
                let path = tab.path.clone();
                self.frecency.visit(&path);
                save_frecency(&self.frecency);
            }
            let Some(tab) = self.find_tab(id) else { return Task::none() };
            tab.loading = false;
            tab.settled_at = Instant::now();
            tab.listed = Some((tab.entries.len(), snap.elapsed));
            tab.hidden = tab.entries.iter().filter(|e| e.hidden).count();
            if tab.refreshing {
                let alive: HashSet<&Path> = tab.entries.iter().map(|e| e.path.as_path()).collect();
                tab.selected.retain(|p| alive.contains(p.as_path()));
                tab.refreshing = false;
            }
            tab.error = snap.error;
        }
        let tab = self.find_tab(id).expect("aba existe");
        let mut task = Task::none();
        if !tab.focus_on_load.is_empty() {
            let wanted = tab.focus_on_load.clone();
            if let Some((first, found)) = tab.locate(&wanted) {
                tab.cursor = first;
                tab.anchor = first;
                tab.selected = found;
                if !tab.loading || tab.selected.len() == wanted.len() {
                    tab.focus_on_load.clear();
                }
                task = self.reveal_cursor(id);
            }
        }
        let extras = if complete {
            let again = self.pane_of(id).map_or_else(Task::none, |p| self.refresh_dirty(p));
            Task::batch([self.scan_repos(id), self.measure_dirs(id), self.read_branch(id), again, self.reopen_expanded(id)])
        } else {
            Task::none()
        };
        Task::batch([task, self.request_thumbs(id), extras])
    }

    // ---------- seleção e rolagem ----------

    fn move_cursor(&mut self, delta: isize, extend: bool) -> Task<Message> {
        let cols = if self.tab().grid { self.grid_cols() as isize } else { 1 };
        let page = ((self.tab().viewport_h / if self.tab().grid { self.cell_h() } else { self.row_h() }) as isize).max(1) * cols;
        let delta = match delta {
            isize::MIN => isize::MIN / 2,
            isize::MAX => isize::MAX / 2,
            d if d.abs() == 1000 => d.signum() * page,
            d if d.abs() == 100 => d.signum() * cols,
            d => d,
        };
        let tab = self.tab_mut();
        if tab.view.is_empty() {
            return Task::none();
        }
        let last = tab.view.len() as isize - 1;
        tab.cursor = (tab.cursor as isize).saturating_add(delta).clamp(0, last) as usize;
        if extend {
            let (a, b) = (tab.anchor.min(tab.cursor), tab.anchor.max(tab.cursor));
            tab.selected = (a..=b).filter_map(|i| tab.entry_at(i).map(|e| e.path.clone())).collect();
        } else {
            tab.anchor = tab.cursor;
            tab.selected = tab.current().map(|e| e.path.clone()).into_iter().collect();
        }
        let id = tab.id;
        let reveal = self.reveal_cursor(id);
        let preview = self.refresh_preview();
        Task::batch([reveal, preview])
    }

    /// Rola o mínimo necessário para o cursor ficar visível.
    fn reveal_cursor(&mut self, id: u64) -> Task<Message> {
        let (cols, cell_h, row_h) = (self.grid_cols(), self.cell_h(), self.row_h());
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        let (row, h) = if tab.grid { (tab.cursor / cols, cell_h) } else { (tab.row_of(tab.cursor), row_h) };
        let top = row as f32 * h;
        let target = if top < tab.scroll_y {
            top
        } else if top + h > tab.scroll_y + tab.viewport_h {
            top + h - tab.viewport_h
        } else {
            return Task::none();
        };
        tab.scroll_y = target.max(0.0);
        let task = op::scroll_to(tab.scroll_id(), AbsoluteOffset { x: 0.0, y: tab.scroll_y });
        Task::batch([task, self.request_thumbs(id)])
    }

    fn click(&mut self, id: u64, index: usize) -> Task<Message> {
        if let Some(pane) = self.pane_of(id) {
            self.active = pane;
        }
        let mods = self.modifiers;
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        let Some(path) = tab.entry_at(index).map(|e| e.path.clone()) else { return Task::none() };
        if mods.command() {
            if !tab.selected.remove(&path) {
                tab.selected.insert(path);
            }
            tab.anchor = index;
        } else if mods.shift() {
            let (a, b) = (tab.anchor.min(index), tab.anchor.max(index));
            tab.selected = (a..=b).filter_map(|i| tab.entry_at(i).map(|e| e.path.clone())).collect();
        } else {
            tab.selected = HashSet::from([path]);
            tab.anchor = index;
        }
        tab.cursor = index;
        self.refresh_preview()
    }

    // ---------- miniaturas e preview ----------

    fn request_thumbs(&mut self, id: u64) -> Task<Message> {
        Task::batch([self.request_grid_thumbs(id), self.request_extras(id)])
    }

    /// Lê Criado/Dimensões só das linhas da janela (lista), uma tarefa para o lote todo.
    fn request_extras(&mut self, id: u64) -> Task<Message> {
        if !self.columns.any_lazy() {
            return Task::none();
        }
        let Some(tab) = self.panes.iter().flat_map(|p| p.tabs.iter()).find(|t| t.id == id) else { return Task::none() };
        if tab.grid || computer::is(&tab.path) {
            return Task::none();
        }
        let first = ((tab.scroll_y / self.row_h()).floor() as usize).saturating_sub(crate::view::OVERSCAN);
        let end = (first + (tab.viewport_h / self.row_h()).ceil() as usize + 2 * crate::view::OVERSCAN).min(tab.row_count());
        let window: Vec<PathBuf> =
            (first..end).filter_map(|r| tab.item_at_row(r)).filter_map(|i| tab.entry_at(i)).map(|e| e.path.clone()).collect();
        let wanted: Vec<PathBuf> = window.iter().filter(|p| !self.extras.contains_key(*p)).cloned().collect();
        if self.extras.len() + wanted.len() > EXTRAS_KEPT {
            let keep: HashSet<&PathBuf> = window.iter().collect();
            self.extras.retain(|p, _| keep.contains(p));
        }
        if wanted.is_empty() {
            return Task::none();
        }
        for p in &wanted {
            self.extras.insert(p.clone(), None);
        }
        Task::perform(crate::extra_cols::read_all(wanted, self.columns.shown(crate::columns::Col::Dims)), Message::Extras)
    }

    fn request_grid_thumbs(&mut self, id: u64) -> Task<Message> {
        let (cols, cell_h) = (self.grid_cols(), self.cell_h());
        let Some(tab) = self.panes.iter().flat_map(|p| p.tabs.iter()).find(|t| t.id == id) else { return Task::none() };
        if !tab.grid || self.mode().shape == crate::view_modes::Shape::Line {
            return Task::none();
        }
        let first_row = (tab.scroll_y / cell_h).floor() as usize;
        let rows = (tab.viewport_h / cell_h).ceil() as usize + 2;
        let start = first_row.saturating_sub(1) * cols;
        let end = ((first_row + rows) * cols).min(tab.view.len());
        let window: Vec<PathBuf> = (start..end)
            .filter_map(|i| tab.entry_at(i))
            .filter(|e| !e.is_dir && crate::thumbs::supported(&e.path))
            .map(|e| e.path.clone())
            .collect();
        // Quem saiu da tela não precisa mais de miniatura: tarefas ainda na fila desistem sozinhas.
        media::want(id, &window);
        let wanted: Vec<PathBuf> = window.iter().filter(|p| !self.thumbs.contains_key(*p)).cloned().collect();
        if self.thumbs.len() + wanted.len() > THUMBS_KEPT {
            // Só o que está na janela fica: esvaziar tudo faria a grade piscar e pedir tudo de novo.
            let keep: HashSet<&PathBuf> = window.iter().collect();
            self.thumbs.retain(|p, _| keep.contains(p));
        }
        Task::batch(wanted.into_iter().map(|path| {
            self.thumbs.insert(path.clone(), None);
            Task::perform(media::thumbnail(path.clone()), move |thumb| Message::Thumb { path: path.clone(), thumb })
        }))
    }

    fn open_preview(&mut self) -> Task<Message> {
        let Some(entry) = self.tab().current() else { return Task::none() };
        self.preview_path(entry.path.clone())
    }

    fn preview_path(&mut self, path: PathBuf) -> Task<Message> {
        let raw = self.preview_raw;
        self.overlay = Overlay::Preview { path: path.clone(), content: None, raw };
        let load =
            Task::perform(media::preview(path.clone(), raw), move |content| Message::PreviewLoaded { path: path.clone(), raw, content });
        Task::batch([load, self.request_strip_thumbs()])
    }

    /// A escolha vale para os próximos arquivos até fechar o app.
    fn set_preview_raw(&mut self, raw: bool) -> Task<Message> {
        self.preview_raw = raw;
        match &self.overlay {
            Overlay::Preview { raw: shown, .. } if *shown != raw => self.open_preview(),
            _ => Task::none(),
        }
    }

    /// Com o preview aberto, mover o cursor troca o arquivo mostrado (como o Quick Look).
    fn refresh_preview(&mut self) -> Task<Message> {
        match &self.overlay {
            Overlay::Preview { path, .. } if self.tab().current().is_some_and(|e| &e.path != path) => self.open_preview(),
            _ => Task::none(),
        }
    }

    // ---------- operações ----------

    /// Uma operação nova do usuário: limpa o refazer.
    fn start(&mut self, op: Op) -> Task<Message> {
        self.redo.clear();
        self.start_job(op, JobKind::Normal)
    }

    /// Copiar/mover: pergunta antes se algum nome já existe no destino.
    fn transfer(&mut self, op: Op) -> Task<Message> {
        let (Op::Copy { sources, dest, .. } | Op::Move { sources, dest, .. }) = &op else { return self.start(op) };
        if archive::split(dest).is_some() {
            return self.notify(ARCHIVE_READ_ONLY, true);
        }
        // Arrastado de dentro de um compactado: os itens não existem no disco, então copiar é extrair.
        if let Some(extract) = extract_op(sources, dest) {
            return self.start(extract);
        }
        let names = ops::conflicts(sources, dest);
        if names.is_empty() {
            return self.start(op);
        }
        let clashes = crate::clash::compare(sources, dest, &names);
        self.overlay = Overlay::Conflict { op, clashes };
        Task::none()
    }

    fn start_job(&mut self, op: Op, kind: JobKind) -> Task<Message> {
        let id = self.next_job;
        self.next_job += 1;
        let queued = op.is_transfer() && self.jobs.iter().any(|j| j.op.is_transfer() && !j.queued);
        let (cancel, pause) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let label = op.label();
        self.jobs.push(Job {
            id,
            label,
            done: 0,
            total: 0,
            current: String::new(),
            queued,
            paused: false,
            rate: Default::default(),
            started: std::time::Instant::now(),
            cancel,
            pause,
            op,
            kind,
        });
        if queued {
            return Task::none();
        }
        self.spawn_job(id)
    }

    fn spawn_job(&mut self, id: u64) -> Task<Message> {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else { return Task::none() };
        job.queued = false;
        let stream = ops::spawn(job.op.clone(), job.cancel.clone(), job.pause.clone(), crate::copy_opts::options());
        Task::run(stream, move |event| Message::Job { id, event })
    }

    /// Depois de uma transferência terminar, começa a próxima da fila.
    fn next_queued(&mut self) -> Task<Message> {
        if self.jobs.iter().any(|j| j.op.is_transfer() && !j.queued) {
            return Task::none();
        }
        match self.jobs.iter().find(|j| j.queued).map(|j| j.id) {
            Some(id) => self.spawn_job(id),
            None => Task::none(),
        }
    }

    fn toggle_name_index(&mut self) -> Task<Message> {
        let on = !crate::name_index::enabled();
        if let Err(e) = crate::session::set_setting(crate::name_index::SETTING, if on { "true" } else { "false" }) {
            return self.notify(format!("Índice de nomes: {e}"), true);
        }
        if on {
            crate::name_index::start();
            self.notify("Índice de nomes ligado: varrendo a pasta pessoal em segundo plano", false)
        } else {
            crate::name_index::stop();
            self.notify("Índice de nomes desligado", false)
        }
    }

    fn notify(&mut self, text: impl Into<String>, error: bool) -> Task<Message> {
        self.next_toast += 1;
        let id = self.next_toast;
        // Aviso fixo chega em português; o que tem lacuna já veio traduzido por `trf` e passa direto.
        let text = text.into();
        self.toast = Some(Toast { id, text: tr(&text).to_string(), error });
        Task::perform(tokio::time::sleep(Duration::from_secs(if error { 7 } else { 4 })), move |_| Message::ToastExpired(id))
    }

    /// Relê a pasta se algo mudou nela, sem passar de uma leitura a cada 4× o tempo que a anterior levou.
    /// Enquanto uma cópia grande escreve numa pasta de 100 mil itens, reler a cada 250 ms gastaria os núcleos todos;
    /// mudanças que chegam durante a leitura não se perdem: a marca fica e a pasta é relida logo depois.
    fn refresh_dirty(&mut self, pane: usize) -> Task<Message> {
        let t = self.panes[pane].tab_mut();
        if !t.dirty || t.loading || t.search.is_some() {
            return Task::none();
        }
        let gap = t.listed.map_or(Duration::ZERO, |(_, took)| arbor_core::scan::refresh_gap(took));
        let wait = gap.saturating_sub(t.settled_at.elapsed());
        if wait.is_zero() {
            t.dirty = false;
            let path = t.path.clone();
            return self.load(pane, path, true);
        }
        if std::mem::replace(&mut t.retry_pending, true) {
            return Task::none();
        }
        let id = t.id;
        Task::perform(tokio::time::sleep(wait), move |()| Message::DirDirty(id))
    }

    fn refresh_all(&mut self) -> Task<Message> {
        let tasks: Vec<_> = (0..2)
            .map(|p| {
                let path = self.panes[p].tab().path.clone();
                self.load(p, path, true)
            })
            .collect();
        Task::batch(tasks)
    }

    /// Copiar/recortar: guarda no arbor e também na área de transferência do sistema.
    fn put_on_clip(&mut self, cut: bool, items: Vec<PathBuf>) -> Task<Message> {
        let n = items.len();
        if n == 0 {
            return Task::none();
        }
        // No Linux e no macOS o recorte fica marcado só aqui; no Windows o Explorer também o respeita.
        let shared = self.sysclip.set_files(&items, cut).is_ok();
        self.clip = Some((cut, items));
        let done = match (cut, n == 1) {
            (true, true) => "{} recortado",
            (true, false) => "{} recortados",
            (false, true) => "{} copiado",
            (false, false) => "{} copiados",
        };
        let only_here = if shared { "" } else { tr(" (só no arbor: a área do sistema não respondeu)") };
        let text = trf("{}. {} cola.", &[&trf(done, &[&crate::i18n::items(n)]), &Cmd::Paste.shortcut()]);
        self.notify(text + only_here, !shared)
    }

    /// A pasta atual é o interior de um compactado: (compactado, caminho interno).
    fn in_archive(&self) -> Option<(PathBuf, PathBuf)> {
        archive::split(&self.tab().path)
    }

    fn run(&mut self, cmd: Cmd) -> Task<Message> {
        let pane = self.active;
        // Dentro de um compactado tudo é só leitura; copiar para o outro painel vira extrair.
        if let Some((file, inner)) = self.in_archive() {
            match cmd {
                Cmd::CopyToOther | Cmd::Extract => {
                    let members: Vec<PathBuf> =
                        self.tab().targets().iter().filter_map(|p| p.strip_prefix(&file).ok().map(Path::to_path_buf)).collect();
                    let members = if members.is_empty() && !inner.as_os_str().is_empty() { vec![inner] } else { members };
                    let dest = if self.dual {
                        self.panes[self.other_pane()].tab().path.clone()
                    } else {
                        file.parent().map(Path::to_path_buf).unwrap_or_default()
                    };
                    if archive::split(&dest).is_some() {
                        return self.notify("Escolha uma pasta comum como destino", true);
                    }
                    return self.start(Op::Extract { archive: file, members, dest });
                }
                // Outros apps só leem do disco: o que vai para a área de transferência é a cópia extraída.
                Cmd::Copy => {
                    let items = self.tab().targets();
                    if items.is_empty() {
                        return Task::none();
                    }
                    let wait = self.notify(trf("Preparando {} para copiar…", &[&crate::i18n::items(items.len())]), false);
                    let extract = Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                items.iter().map(|p| arbor_core::materialize::real(p).map_err(|e| e.to_string())).collect()
                            })
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r)
                        },
                        Message::ArchiveCopied,
                    );
                    return Task::batch([wait, extract]);
                }
                cmd if cmd.writes_here() => return self.notify(ARCHIVE_READ_ONLY, true),
                _ => {}
            }
        }
        // "Este Computador" é virtual: renomear, apagar ou colar ali agiria nas pastas e discos de verdade.
        let here = computer::is_virtual(&self.tab().path);
        let there = self.dual && computer::is_virtual(&self.panes[self.other_pane()].tab().path);
        if trashbin::is(&self.tab().path)
            && matches!(cmd, Cmd::Open | Cmd::OpenDefault | Cmd::OpenWith | Cmd::Copy | Cmd::CopyToOther | Cmd::Preview)
        {
            return self.notify("Restaure o item para abrir ou copiar", false);
        }
        let writes_here =
            matches!(cmd, Cmd::Paste | Cmd::Trash | Cmd::Rename | Cmd::NewFolder | Cmd::NewTextFile | Cmd::Cut | Cmd::MoveToOther);
        if (here && writes_here) || (there && matches!(cmd, Cmd::CopyToOther | Cmd::MoveToOther)) {
            return self.notify(trf("{} não aceita essa operação; abra uma pasta", &[&tr(computer::TITLE)]), true);
        }
        match cmd {
            Cmd::Extract => {
                let archives: Vec<PathBuf> = self.tab().targets().into_iter().filter(|p| archive::is_archive(p) && p.is_file()).collect();
                if archives.is_empty() {
                    return self.notify("Selecione um zip, 7z, rar, iso ou tar para extrair", false);
                }
                let dir = self.tab().path.clone();
                let dests = extract_dests(&dir, &archives);
                let tasks: Vec<_> = archives
                    .into_iter()
                    .zip(dests)
                    .map(|(archive, dest)| self.start(Op::Extract { archive, members: vec![], dest }))
                    .collect();
                Task::batch(tasks)
            }
            Cmd::Compress => {
                let sources = self.tab().targets();
                if sources.is_empty() {
                    return Task::none();
                }
                let base = if sources.len() == 1 { folder_name(&sources[0]) } else { self.tab().title() };
                let dest = ops::unique_dest(&self.tab().path, &format!("{base}.zip"));
                self.start(Op::Compress { sources, dest })
            }
            Cmd::Open => match self.tab().current().cloned() {
                Some(e) => self.open_entry(pane, e),
                None => Task::none(),
            },
            Cmd::OpenDefault => match self.tab().current() {
                Some(e) => match launch::open_default(&e.path) {
                    Ok(()) => Task::none(),
                    Err(err) => self.notify(err, true),
                },
                None => Task::none(),
            },
            Cmd::OpenWith => match self.tab().current().filter(|e| !e.is_dir) {
                Some(e) if cfg!(windows) => match launch::open_with_dialog(&e.path) {
                    Ok(()) => Task::none(),
                    Err(err) => self.notify(err, true),
                },
                Some(e) => {
                    let file = e.path.clone();
                    let arg = file.clone();
                    self.overlay = Overlay::OpenWith { file: file.clone(), apps: None };
                    Task::perform(
                        async move { tokio::task::spawn_blocking(move || crate::open_with::discover(&arg)).await.unwrap_or_default() },
                        move |apps| Message::OpenWithLoaded { file: file.clone(), apps },
                    )
                }
                None => Task::none(),
            },
            Cmd::RunAsAdmin => match self.tab().current().filter(|e| launch::elevatable(&e.path)) {
                Some(e) => match launch::run_as_admin(&e.path) {
                    Ok(()) => Task::none(),
                    Err(err) => self.notify(format!("Executar como administrador: {err}"), true),
                },
                None => Task::none(),
            },
            Cmd::Preview => {
                if matches!(self.overlay, Overlay::Preview { .. }) {
                    self.overlay = Overlay::None;
                    Task::none()
                } else if let Some((old, new)) = self.same_kind_pair() {
                    self.open_diff(old, new, true)
                } else {
                    self.open_preview()
                }
            }
            Cmd::OpenInNewTab => {
                let current_dir = self.tab().current().filter(|e| e.is_dir).map(|e| e.path.clone());
                match self.menu_target.clone().or(current_dir) {
                    Some(path) => self.new_tab_at(pane, path),
                    None => Task::none(),
                }
            }
            Cmd::Pin => {
                let current_dir = self.tab().current().filter(|e| e.is_dir).map(|e| e.path.clone());
                let path = self.menu_target.clone().or(current_dir).unwrap_or_else(|| self.tab().path.clone());
                if computer::is_virtual(&path) {
                    return Task::none();
                }
                let pinned = pins::toggle(&mut self.pins, &path);
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
                match pins::save(pins::file().as_deref(), &self.pins) {
                    Ok(()) => {
                        self.notify(if pinned { trf("{} fixada na barra lateral", &[&name]) } else { format!("{name} desafixada") }, false)
                    }
                    Err(e) => self.notify(trf("Não salvou as pastas fixadas: {}", &[&e]), true),
                }
            }
            Cmd::Details => {
                self.details_on = !self.details_on;
                if !self.details_on {
                    self.details = None;
                }
                Task::none()
            }
            Cmd::NewMenu => self.open_menu(MenuKind::New, None),
            Cmd::CopyAsMenu => self.open_menu(MenuKind::CopyAs, None),
            Cmd::CopyQuoted | Cmd::CopyName | Cmd::CopyStem | Cmd::CopyDir | Cmd::CopyRelative | Cmd::CopyUrl => {
                let mut paths = self.tab().targets();
                if paths.is_empty() {
                    paths.push(self.tab().path.clone());
                }
                let root = self.tab().git.as_ref().map(|g| g.root.as_path());
                let text = crate::dev::clip_text(cmd, &paths, root);
                Task::batch([iced::clipboard::write(text), self.notify("Copiado", false)])
            }
            Cmd::OpenInEditor => {
                // sobre um item: ele (ou a seleção que o contém); fora disso, a pasta aberta
                let paths = match self.menu_target.clone() {
                    Some(p) if self.tab().selected.contains(&p) => self.tab().targets(),
                    Some(p) => vec![p],
                    None => vec![self.tab().path.clone()],
                };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || crate::dev::open_in_editor(paths)).await.unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::EditorOpened,
                )
            }
            Cmd::SortMenu => self.open_menu(MenuKind::Sort, None),
            Cmd::ViewMenu => self.open_menu(MenuKind::View, None),
            Cmd::ThemeMenu => self.open_menu(MenuKind::Themes, None),
            Cmd::WindowMinimize => self.update(Message::Window(WindowAction::Minimize)),
            Cmd::WindowMaximize => self.update(Message::Window(WindowAction::ToggleMaximize)),
            Cmd::WindowClose => self.update(Message::Window(WindowAction::Close)),
            Cmd::ShortcutList => {
                let tab = crate::prefs::TABS.iter().position(|t| *t == crate::prefs::Tab::Shortcuts).unwrap_or(0);
                self.overlay = Overlay::Settings { tab };
                Task::none()
            }
            Cmd::Properties => self.open_properties(),
            Cmd::DiskUsage => self.open_disk_usage(),
            Cmd::ZoomIn => self.zoom(true),
            Cmd::ZoomOut => self.zoom(false),
            Cmd::Restore | Cmd::Purge | Cmd::EmptyTrash | Cmd::DeleteNow => self.trash_cmd(cmd),
            Cmd::Eject => {
                let Some(path) = self.menu_target.clone().or_else(|| self.tab().current().map(|e| e.path.clone())) else {
                    return Task::none();
                };
                if !self.drives.iter().any(|d| d.path == path && d.removable()) {
                    return self.notify("Só dá para ejetar mídia removível", false);
                }
                Task::perform(
                    async move { tokio::task::spawn_blocking(move || computer::eject(&path)).await.unwrap_or_else(|e| Err(e.to_string())) },
                    Message::Ejected,
                )
            }
            Cmd::MapDrive => match computer::map_drive_dialog() {
                Ok(()) => Task::none(),
                Err(e) => self.notify(format!("Não abriu o diálogo de mapear unidade: {e}"), true),
            },
            Cmd::Up => self.go_up(),
            Cmd::CursorUp => self.move_cursor(-1, false),
            Cmd::CursorDown => self.move_cursor(1, false),
            Cmd::Back => self.history(true),
            Cmd::Forward => self.history(false),
            Cmd::Refresh => {
                let path = self.tab().path.clone();
                self.load(pane, path, true)
            }
            Cmd::NewTab => self.new_tab(pane),
            Cmd::CloseTab => {
                let i = self.panes[pane].active;
                self.close_tab(pane, i)
            }
            Cmd::LockTab => self.toggle_lock(),
            Cmd::SyncNav => self.toggle_sync_nav(),
            Cmd::SaveLayout => {
                let last = crate::layouts::names().into_iter().next().unwrap_or_else(|| "Trabalho".into());
                self.open_prompt(PromptKind::SaveLayout, last)
            }
            Cmd::OpenLayout => match crate::layouts::names().into_iter().next() {
                Some(last) => self.open_prompt(PromptKind::OpenLayout, last),
                None => self.notify("Nenhum layout salvo ainda: use \"Salvar layout\"", false),
            },
            Cmd::CopyListing => self.copy_listing(),
            Cmd::CompareFiles => self.compare_files(),
            Cmd::RotateRight | Cmd::RotateLeft => {
                let clockwise = cmd == Cmd::RotateRight;
                let Some(path) = self.tab().current().filter(|e| !e.is_dir).map(|e| e.path.clone()) else {
                    return self.notify("Selecione uma imagem PNG ou JPEG", true);
                };
                if !crate::image_actions::is_rotatable(&path) {
                    return self.notify("Só PNG e JPEG podem ser girados", true);
                }
                let p = path.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || crate::image_actions::rotate(&p, clockwise))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |res| {
                        Message::Notice(res.map(|()| {
                            if clockwise {
                                "Imagem girada para a direita".into()
                            } else {
                                "Imagem girada para a esquerda".into()
                            }
                        }))
                    },
                )
            }
            Cmd::SetWallpaper => {
                let Some(path) = self.tab().current().filter(|e| !e.is_dir).map(|e| e.path.clone()) else {
                    return self.notify("Selecione uma imagem", true);
                };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || crate::image_actions::set_wallpaper(&path))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    |res| Message::Notice(res.map(|()| "Papel de parede atualizado".into())),
                )
            }
            Cmd::CreateChecksums => self.create_checksums(),
            Cmd::VerifyChecksums => self.verify_checksums(),
            Cmd::FolderSizes => self.toggle_folder_sizes(),
            Cmd::NameIndex => self.toggle_name_index(),
            Cmd::Language => match crate::i18n::cycle() {
                Ok(l) => self.notify(l.name(), false),
                Err(e) => self.notify(format!("Idioma: {e}"), true),
            },
            Cmd::CompareDirs => self.compare_dirs(),
            Cmd::SyncDirs => self.sync_dirs(),
            Cmd::DuplicateTab => self.duplicate_tab(),
            Cmd::CloseOtherTabs => self.close_many(tabs::Close::Others),
            Cmd::CloseTabsLeft => self.close_many(tabs::Close::Left),
            Cmd::CloseTabsRight => self.close_many(tabs::Close::Right),
            Cmd::ReopenTab => {
                let Some((pane, path, grid)) = self.closed.pop() else { return self.notify("Nenhuma aba fechada", false) };
                let task = self.new_tab(pane);
                self.panes[pane].tab_mut().grid = grid;
                let reload = self.navigate(pane, path);
                self.panes[pane].tab_mut().back.clear();
                Task::batch([task, reload])
            }
            Cmd::ToggleRestore => {
                let on = !self.restore;
                match session::set_restore_enabled(on) {
                    Ok(()) => {
                        self.restore = on;
                        self.saved = None;
                        self.persist();
                        self.notify(if on { "O arbor vai abrir com estas abas" } else { "O arbor vai abrir do zero" }, false)
                    }
                    Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
                }
            }
            Cmd::MoveTabLeft => self.move_active_tab(-1),
            Cmd::MoveTabRight => self.move_active_tab(1),
            Cmd::NextTab | Cmd::PrevTab => {
                let p = &mut self.panes[pane];
                let n = p.tabs.len();
                p.active = if cmd == Cmd::NextTab { (p.active + 1) % n } else { (p.active + n - 1) % n };
                Task::none()
            }
            Cmd::ToggleDual => {
                self.dual = !self.dual;
                Task::none()
            }
            Cmd::SwitchPane => {
                if self.dual {
                    self.active = self.other_pane();
                }
                Task::none()
            }
            Cmd::CopyToOther | Cmd::MoveToOther => {
                if !self.dual {
                    self.dual = true;
                    return self.notify("Painel duplo aberto: escolha o destino e aperte Shift+F5/Shift+F6 de novo", false);
                }
                let sources = self.tab().targets();
                let dest = self.panes[self.other_pane()].tab().path.clone();
                if sources.is_empty() {
                    return Task::none();
                }
                let conflict = Conflict::KeepBoth;
                self.transfer(if cmd == Cmd::CopyToOther {
                    Op::Copy { sources, dest, conflict }
                } else {
                    Op::Move { sources, dest, conflict }
                })
            }
            Cmd::Copy | Cmd::Cut => {
                let items = self.tab().targets();
                self.put_on_clip(cmd == Cmd::Cut, items)
            }
            Cmd::Paste => {
                let system = self.sysclip.files();
                let Some((cut, sources)) = crate::sysclip::choose(self.clip.as_ref(), system) else { return Task::none() };
                let dest = self.tab().path.clone();
                let conflict = Conflict::KeepBoth;
                if cut {
                    self.clip = None;
                    self.sysclip.clear();
                    self.transfer(Op::Move { sources, dest, conflict })
                } else {
                    self.transfer(Op::Copy { sources, dest, conflict })
                }
            }
            Cmd::Undo => match self.undo.pop() {
                Some((u, op, _)) => {
                    undo_store::save(&self.undo);
                    self.cards.forget_undo();
                    self.start_job(Op::Undo(u), JobKind::Undo { redo: op })
                }
                None => self.notify("Nada para desfazer", false),
            },
            Cmd::Redo => match self.redo.pop() {
                Some(op) => self.start_job(op, JobKind::Normal),
                None => self.notify("Nada para refazer", false),
            },
            Cmd::SelectAll => {
                let tab = self.tab_mut();
                tab.selected = tab.view.iter().map(|&i| tab.entries[i].path.clone()).collect();
                Task::none()
            }
            Cmd::Rename if self.tab().targets().len() > 1 => self.open_prompt(PromptKind::BatchRename, "{name}".into()),
            Cmd::Rename => match self.tab().current() {
                Some(e) if !self.tab().grid => {
                    let (path, value, is_dir) = (e.path.clone(), e.name.clone(), e.is_dir);
                    let end = rename_stem_len(&value, is_dir);
                    self.inline_rename = Some((path, value));
                    Task::batch([op::focus(INLINE_RENAME_INPUT), op::select_range(INLINE_RENAME_INPUT, 0, end)])
                }
                Some(e) => {
                    let value = e.name.clone();
                    let is_dir = e.is_dir;
                    self.open_prompt_select(PromptKind::Rename, value, is_dir)
                }
                None => Task::none(),
            },
            Cmd::NewFolder => self.open_prompt_select(PromptKind::NewFolder, "Nova pasta".into(), true),
            Cmd::NewTextFile => self.open_prompt_select(PromptKind::NewFile, "Novo documento de texto.txt".into(), false),
            Cmd::NewZip => self.open_prompt_select(PromptKind::NewFile, "Nova pasta compactada.zip".into(), false),
            Cmd::CreateShortcut => {
                let tasks: Vec<_> = self
                    .tab()
                    .targets()
                    .into_iter()
                    .map(|target| {
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    let link = shortcut::link_path(&target).ok_or("caminho sem nome")?;
                                    shortcut::create(&target, &link).map(|()| link)
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()))
                            },
                            Message::Created,
                        )
                    })
                    .collect();
                Task::batch(tasks)
            }
            Cmd::NewWindow => {
                let arg = (!here).then(|| self.tab().path.clone());
                match launch::new_window(arg.as_deref()) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(format!("Nova janela: {e}"), true),
                }
            }
            Cmd::FlatView => self.toggle_flat(),
            Cmd::AddToShelf => self.add_to_shelf(),
            Cmd::ShowShelf => self.show_shelf(),
            Cmd::RemoveFromShelf => self.remove_from_shelf(),
            Cmd::GlobalSearch => {
                let filter = self.tab().filter.trim().to_string();
                self.open_prompt(PromptKind::GlobalSearch, filter)
            }
            Cmd::FindDuplicates => self.find_duplicates(),
            Cmd::SelectMask => self.open_mask_prompt(PromptKind::SelectMask),
            Cmd::DeselectMask => self.open_mask_prompt(PromptKind::DeselectMask),
            Cmd::SelectSameKind => self.select_same_kind(),
            Cmd::InvertSelection => {
                let tab = self.tab_mut();
                let all: HashSet<PathBuf> = tab.view.iter().map(|&i| tab.entries[i].path.clone()).collect();
                tab.selected = all.difference(&tab.selected).cloned().collect();
                Task::none()
            }
            Cmd::Trash => {
                let paths = self.tab().targets();
                if paths.is_empty() {
                    return Task::none();
                }
                self.start(Op::Trash { paths })
            }
            Cmd::SaveSearch => self.save_search(),
            Cmd::ContentSearch => self.open_prompt(PromptKind::ContentSearch, String::new()),
            Cmd::Filter => {
                let id = self.tab().filter_id();
                op::focus(id)
            }
            Cmd::Search => {
                let filter = self.tab().filter.trim().to_string();
                if filter.is_empty() {
                    self.open_prompt(PromptKind::Search, String::new())
                } else {
                    let show = self.show_hidden;
                    let tab = self.tab_mut();
                    tab.filter.clear();
                    tab.rebuild(show);
                    self.start_search(filter)
                }
            }
            Cmd::GoTo => {
                // pelo menu do endereço, o campo começa no degrau clicado
                let at = self.menu_target.clone().unwrap_or_else(|| self.tab().path.clone());
                let path = if computer::is_virtual(&at) { String::new() } else { at.to_string_lossy().into_owned() };
                self.open_prompt(PromptKind::GoTo, path)
            }
            Cmd::ToggleExtensions => {
                self.hide_ext = !self.hide_ext;
                Task::none()
            }
            Cmd::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                let show = self.show_hidden;
                self.panes.iter_mut().flat_map(|p| p.tabs.iter_mut()).for_each(|t| {
                    t.view_filter.clear();
                    t.rebuild(show)
                });
                self.notify(if show { "Mostrando ocultos" } else { "Ocultos escondidos" }, false)
            }
            Cmd::ColKind | Cmd::ColSize | Cmd::ColModified | Cmd::ColCreated | Cmd::ColDims => {
                let col = column_of(cmd).expect("comando de coluna");
                self.columns.toggle(col);
                // Dimensões ligada depois de Criado: o que já foi lido sem dimensões precisa ser lido de novo.
                if col == crate::columns::Col::Dims {
                    self.extras.clear();
                }
                let id = self.tab().id;
                Task::batch([self.save_columns(), self.request_extras(id)])
            }
            Cmd::ToggleGrid => {
                let tab = self.tab_mut();
                tab.grid = !tab.grid;
                tab.scroll_y = 0.0;
                let id = tab.id;
                let scroll = op::scroll_to(tab.scroll_id(), AbsoluteOffset { x: 0.0, y: 0.0 });
                let saved = self.remember_view(id);
                let reveal = self.reveal_cursor(id);
                Task::batch([scroll, reveal, saved, self.request_thumbs(id)])
            }
            Cmd::SortName => self.sort_by(SortKey::Name),
            Cmd::SortSize => self.sort_by(SortKey::Size),
            Cmd::SortModified => self.sort_by(SortKey::Modified),
            Cmd::SortKind => self.sort_by(SortKey::Kind),
            Cmd::GroupNone | Cmd::GroupKind | Cmd::GroupModified | Cmd::GroupSize => {
                let by = group_of(cmd).expect("comando de agrupar");
                let show_hidden = self.show_hidden;
                let tab = self.tab_mut();
                tab.group = by;
                tab.edit_entries(show_hidden, |_| {});
                let id = tab.id;
                let saved = self.remember_view(id);
                Task::batch([saved, self.reveal_cursor(id)])
            }
            Cmd::ToggleTheme => self.set_palette(self.palette.next()),
            Cmd::ThemeArbor
            | Cmd::ThemeAurora
            | Cmd::ThemeLight
            | Cmd::ThemeMidnight
            | Cmd::ThemeGraphite
            | Cmd::ThemeOcean
            | Cmd::ThemeSunset
            | Cmd::ThemeCanto
            | Cmd::ThemeHuecoMundo
            | Cmd::ThemeDracula
            | Cmd::ThemeVidro
            | Cmd::ThemeAuroraCanto
            | Cmd::ThemeClaroCanto
            | Cmd::ThemeExplorerClaro
            | Cmd::ThemeExplorerEscuro
            | Cmd::ThemeFinderClaro
            | Cmd::ThemeFinderEscuro
            | Cmd::ThemeAdwaitaClaro
            | Cmd::ThemeAdwaitaEscuro => self.set_palette(crate::palettes::Palette::of_cmd(cmd).expect("comando de tema")),
            Cmd::VerticalTabs => {
                self.vertical_tabs = !self.vertical_tabs;
                match crate::session::set_setting("vertical_tabs", if self.vertical_tabs { "true" } else { "false" }) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
                }
            }
            Cmd::SidebarAutoHide => {
                self.sidebar_hide = !self.sidebar_hide;
                self.sidebar_hover = false;
                match crate::session::set_setting("sidebar_autohide", if self.sidebar_hide { "true" } else { "false" }) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
                }
            }
            Cmd::CopyPath => {
                let text = self.tab().targets().iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
                let text = if text.is_empty() { self.tab().path.to_string_lossy().into_owned() } else { text };
                Task::batch([iced::clipboard::write(text), self.notify("Caminho copiado", false)])
            }
            Cmd::CopyAddress => {
                let path = self.menu_target.clone().unwrap_or_else(|| self.tab().path.clone());
                if computer::is_virtual(&path) {
                    return Task::none();
                }
                Task::batch([iced::clipboard::write(path.to_string_lossy().into_owned()), self.notify("Endereço copiado", false)])
            }
            Cmd::Terminal => {
                // botão direito numa pasta abre o terminal nela; no resto, na pasta aberta
                let dir = match self.menu_target.clone().filter(|p| p.is_dir()) {
                    Some(d) => d,
                    None if here => dirs::home_dir().unwrap_or_default(),
                    None => self.tab().path.clone(),
                };
                match launch::terminal_here(&dir) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(format!("Terminal: {e}"), true),
                }
            }
            Cmd::OpenRemote => match self.tab().git.as_ref().and_then(|g| g.remote.clone()) {
                Some(url) => match open::that_detached(&url) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(format!("Remoto: {e}"), true),
                },
                None => Task::none(),
            },
            Cmd::Reveal => {
                let target = self.tab().current().map(|e| e.path.clone()).unwrap_or_else(|| self.tab().path.clone());
                match launch::reveal(&target) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(e, true),
                }
            }
            Cmd::WhoUses => {
                let targets = self.tab().targets();
                if targets.is_empty() {
                    return Task::none();
                }
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let lines: Vec<String> = targets
                                .iter()
                                .filter_map(|p| {
                                    let who = arbor_core::lockers::who_uses(p);
                                    (!who.is_empty()).then(|| format!("{}: {}", ops::name(p), arbor_core::lockers::describe(&who)))
                                })
                                .collect();
                            if lines.is_empty() {
                                "Nenhum programa está usando a seleção".to_string()
                            } else {
                                trf("Em uso por {}", &[&lines.join(" · ")])
                            }
                        })
                        .await
                        .unwrap_or_default()
                    },
                    Message::Info,
                )
            }
            Cmd::Settings => {
                self.overlay = Overlay::Settings { tab: 0 };
                Task::none()
            }
            Cmd::ToggleFps => {
                self.fps = if self.fps.is_some() { None } else { Some(Fps::default()) };
                Task::none()
            }
            Cmd::SpeedTest => {
                let dir = self.tab().path.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || speed_test(&dir))
                            .await
                            .unwrap_or_else(|_| "O teste de velocidade falhou".into())
                    },
                    Message::Info,
                )
            }
            Cmd::CheckUpdates => self.update(Message::UpdateCheck { manual: true }),
            Cmd::ToggleCopyVerify => match crate::copy_opts::toggle_verify() {
                Ok(on) => {
                    self.notify(if on { "Cópias conferidas byte a byte (mais lento)" } else { "Cópias sem conferência extra" }, false)
                }
                Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
            },
            Cmd::CycleCopyLimit => match crate::copy_opts::cycle_limit() {
                Ok(0) => self.notify("Cópia sem limite de velocidade", false),
                Ok(mb) => self.notify(trf("Cópia limitada a {} MB/s", &[&mb]), false),
                Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
            },
            Cmd::ResumeCopy => match crate::copy_opts::interrupted() {
                Some((journal, _)) => self.start(Op::Resume { journal }),
                None => self.notify("Nenhuma cópia interrompida", false),
            },
            Cmd::ToggleAutoUpdate => {
                let on = !update::auto_enabled();
                match update::set_auto_enabled(on) {
                    Ok(()) => self.notify(if on { "Atualização automática ligada" } else { "Atualização automática desligada" }, false),
                    Err(e) => self.notify(trf("Não salvou a preferência: {}", &[&e]), true),
                }
            }
            Cmd::EditKeys => match keymap::ensure_file().and_then(|f| launch::open_default(&f).map(|_| f)) {
                Ok(f) => self.notify(format!("Editando {}. Salve e use \"Recarregar atalhos\".", f.display()), false),
                Err(e) => self.notify(format!("Atalhos: {e}"), true),
            },
            Cmd::EditOpenRules => match crate::open_rules::ensure_file().and_then(|f| launch::open_default(&f).map(|_| f)) {
                Ok(f) => self.notify(format!("Editando {}. Vale já no próximo duplo clique.", f.display()), false),
                Err(e) => self.notify(format!("Abrir com por tipo: {e}"), true),
            },
            Cmd::EditColors => match crate::colors::ensure_file().and_then(|f| launch::open_default(&f).map(|_| f)) {
                Ok(f) => self.notify(format!("Editando {}. Salve e use \"Recarregar filtros de cor\".", f.display()), false),
                Err(e) => self.notify(format!("Filtros de cor: {e}"), true),
            },
            Cmd::ReloadColors => match crate::colors::reload() {
                (n, bad) if bad.is_empty() => self.notify(
                    if n == 1 {
                        "1 filtro de cor ativo".to_string()
                    } else if n == 0 {
                        "Nenhum filtro de cor ativo".to_string()
                    } else {
                        trf("{} filtros de cor ativos", &[&n])
                    },
                    false,
                ),
                (n, bad) => self.notify(trf("Filtros de cor: {}; linhas ignoradas: {}", &[&n, &bad.join(" | ")]), true),
            },
            Cmd::ReloadKeys => {
                let (n, bad) = keymap::reload();
                if bad.is_empty() {
                    self.notify(trf("Atalhos personalizados ativos: {}", &[&n]), false)
                } else {
                    self.notify(trf("Atalhos ativos: {}; linhas ignoradas: {}", &[&n, &bad.join(" | ")]), true)
                }
            }
            Cmd::Jump => {
                self.overlay = Overlay::Frecent { query: String::new(), selected: 0 };
                op::focus(JUMP_INPUT)
            }
            Cmd::SetDefault | Cmd::UnsetDefault => match instance::set_default(cmd == Cmd::SetDefault) {
                Ok(msg) => self.notify(msg, false),
                Err(e) => self.notify(e, true),
            },
            Cmd::Palette => {
                self.overlay = Overlay::Palette { query: String::new(), selected: 0 };
                op::focus(PALETTE_INPUT)
            }
        }
    }

    fn on_update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::UpdateCheck { manual } => {
                if matches!(self.update, UpdateState::Working(_)) {
                    return Task::none();
                }
                let toast = if manual { self.notify("Procurando atualizações…", false) } else { Task::none() };
                let check = Task::perform(
                    async { tokio::task::spawn_blocking(update::check).await.map_err(|e| e.to_string()).and_then(|r| r) },
                    move |result| Message::UpdateChecked { manual, result },
                );
                Task::batch([toast, check])
            }
            Message::UpdateChecked { manual, result } => match result {
                Ok(Some(u)) => {
                    self.update = UpdateState::Available(u);
                    Task::none()
                }
                Ok(None) if manual => self.notify(trf("O arbor {} já é a versão mais nova", &[&update::CURRENT]), false),
                Err(e) if manual => self.notify(trf("Atualização: {}", &[&e]), true),
                _ => Task::none(),
            },
            Message::UpdateInstall => {
                let UpdateState::Available(u) = &self.update else { return Task::none() };
                if !update::can_self_update() {
                    let page = u.page.clone();
                    return match open::that_detached(&page) {
                        Ok(()) => self.notify("Esta cópia não pode se trocar sozinha; abri a página da release", false),
                        Err(e) => self.notify(format!("Abra {page}: {e}"), true),
                    };
                }
                let u = u.clone();
                self.update = UpdateState::Working(update::Progress::Downloading { received: 0, total: None });
                let (tx, rx) = iced::futures::channel::mpsc::unbounded();
                std::thread::spawn(move || {
                    let progress = tx.clone();
                    if let Err(e) = update::install(&u, &mut |p| {
                        let _ = progress.unbounded_send(p);
                    }) {
                        let _ = tx.unbounded_send(update::Progress::Failed(e));
                    }
                });
                Task::run(rx, Message::UpdateProgress)
            }
            Message::UpdateProgress(p) => {
                if let update::Progress::Failed(e) = &p {
                    let text = trf("A atualização falhou: {}", &[&e]);
                    self.update = UpdateState::Idle;
                    return self.notify(text, true);
                }
                self.update = UpdateState::Working(p);
                Task::none()
            }
            Message::UpdateRestart => match update::restart() {
                Ok(()) => iced::exit(),
                Err(e) => self.notify(trf("Reabra o arbor para usar a versão nova ({})", &[&e]), true),
            },
            Message::UpdateDismiss => {
                if matches!(self.update, UpdateState::Working(update::Progress::Downloading { .. })) {
                    update::cancel();
                }
                self.update = UpdateState::Idle;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn sort_by(&mut self, key: SortKey) -> Task<Message> {
        let id = self.tab().id;
        self.sort_tab(id, key)
    }

    fn sort_tab(&mut self, id: u64, key: SortKey) -> Task<Message> {
        let show = self.show_hidden;
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        tab.sort = if tab.sort.key == key { Sort { key, desc: !tab.sort.desc } } else { Sort { key, desc: key != SortKey::Name } };
        let sort = tab.sort;
        tab.edit_entries(show, |entries| sort_entries(Arc::<Vec<Entry>>::make_mut(entries), sort));
        let saved = self.remember_view(id);
        Task::batch([saved, self.reveal_cursor(id)])
    }

    /// Grava ordenação e modo da pasta da aba para a próxima visita.
    fn remember_view(&mut self, id: u64) -> Task<Message> {
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        let (path, view) = (tab.path.clone(), crate::folder_views::View { sort: tab.sort, grid: tab.grid, group: tab.group });
        if computer::is_virtual(&path) {
            return Task::none();
        }
        match self.views.set(&path, view) {
            Err(e) => self.notify(trf("Não salvou a visão da pasta: {}", &[&e]), true),
            Ok(()) => Task::none(),
        }
    }

    /// Abre uma aba de resultados no painel ativo, buscando `query` a partir da pasta atual.
    fn start_search(&mut self, query: String) -> Task<Message> {
        let root = self.tab().path.clone();
        self.start_search_in(root, query)
    }

    fn start_search_in(&mut self, root: PathBuf, query: String) -> Task<Message> {
        let pane = self.active;
        let _ = self.new_tab(pane);
        let hidden = self.show_hidden;
        let tab = self.panes[pane].tab_mut();
        // Zera a aba nova (a listagem comum é descartada) e roda a busca no lugar dela, mostrando cada lote.
        let _ = Self::load_tab(tab, root.clone(), false);
        tab.search = Some((query, hidden));
        let task = Self::load_tab(tab, root, true);
        tab.refreshing = false;
        task
    }

    /// Guarda a busca da aba atual na barra lateral.
    fn save_search(&mut self) -> Task<Message> {
        let Some((query, _)) = self.tab().search.clone() else {
            return self.notify("Abra uma busca nesta aba para salvá-la", false);
        };
        let saved = saved_searches::Saved { name: saved_searches::default_name(&query), query, root: self.tab().path.clone() };
        if !saved_searches::add(&mut self.searches, saved) {
            return self.notify("Esta busca já está salva (ou o limite de buscas foi atingido)", false);
        }
        match saved_searches::save(saved_searches::file().as_deref(), &self.searches) {
            Ok(()) => self.notify("Busca salva na barra lateral", false),
            Err(e) => self.notify(trf("Não salvou a busca: {}", &[&e]), true),
        }
    }

    fn remove_search(&mut self, i: usize) -> Task<Message> {
        if i >= self.searches.len() {
            return Task::none();
        }
        self.searches.remove(i);
        match saved_searches::save(saved_searches::file().as_deref(), &self.searches) {
            Ok(()) => Task::none(),
            Err(e) => self.notify(trf("Não salvou as buscas: {}", &[&e]), true),
        }
    }

    fn open_prompt(&mut self, kind: PromptKind, value: String) -> Task<Message> {
        self.suggest.items.clear();
        self.suggest.selected = None;
        self.overlay = Overlay::Prompt { kind, value };
        // No "Ir para" o texto inicial é só o caminho atual: selecionado, o que se digita (ou um prefixo >, ?, @, +) o substitui.
        let select = if kind == PromptKind::GoTo { op::select_all(PROMPT_INPUT) } else { op::move_cursor_to_end(PROMPT_INPUT) };
        Task::batch([op::focus(PROMPT_INPUT), select])
    }

    /// Abre o prompt selecionando só o nome (sem a extensão), como no Windows Explorer.
    fn open_prompt_select(&mut self, kind: PromptKind, value: String, is_dir: bool) -> Task<Message> {
        let end = rename_stem_len(&value, is_dir);
        self.suggest.items.clear();
        self.suggest.selected = None;
        self.overlay = Overlay::Prompt { kind, value };
        Task::batch([op::focus(PROMPT_INPUT), op::select_range(PROMPT_INPUT, 0, end)])
    }

    fn commit_inline_rename(&mut self) -> Task<Message> {
        let Some((from, raw)) = self.inline_rename.take() else { return Task::none() };
        let value = raw.trim().to_string();
        if value.is_empty() {
            return iced::advanced::widget::operate(focusable::unfocus());
        }
        if let Err(e) = filename::check(&value) {
            return self.notify(e, true);
        }
        let to = renamed(&from, &value);
        if to == from {
            return iced::advanced::widget::operate(focusable::unfocus());
        }
        self.start(Op::Rename { from, to })
    }

    fn new_tab(&mut self, pane: usize) -> Task<Message> {
        let path = self.panes[pane].tab().path.clone();
        self.new_tab_at(pane, path)
    }

    fn new_tab_at(&mut self, pane: usize, path: PathBuf) -> Task<Message> {
        let id = self.next_tab;
        self.next_tab += 1;
        let p = &mut self.panes[pane];
        let mut tab = Tab::new(id, path.clone());
        tab.sort = p.tab().sort;
        tab.grid = p.tab().grid;
        p.tabs.push(tab);
        p.active = p.tabs.len() - 1;
        self.active = pane;
        self.load(pane, path, false)
    }

    fn close_tab(&mut self, pane: usize, index: usize) -> Task<Message> {
        let p = &mut self.panes[pane];
        if p.tabs.len() == 1 {
            return Task::none();
        }
        if p.tabs.get(index).is_some_and(|t| t.locked) {
            return self.notify("Aba travada: destrave antes de fechar", false);
        }
        let p = &mut self.panes[pane];
        let tab = p.tabs.remove(index);
        self.motion.tab_closed(pane, index, tab.title(), Instant::now());
        self.closed.push((pane, tab.path, tab.grid));
        if self.closed.len() > 30 {
            self.closed.remove(0);
        }
        let p = &mut self.panes[pane];
        if p.active >= p.tabs.len() || p.active > index {
            p.active = p.active.saturating_sub(1);
        }
        Task::none()
    }

    pub(super) fn palette_items(query: &str) -> Vec<Cmd> {
        if query.is_empty() {
            return commands::ALL.to_vec();
        }
        fuzzy::rank(query, commands::ALL.iter().map(|c| c.label())).into_iter().map(|i| commands::ALL[i]).collect()
    }

    /// Pastas do Ctrl+K: um caminho digitado que existe vem primeiro, depois as frequentes.
    pub fn jump_view(&self) -> Vec<PathBuf> {
        let Overlay::Frecent { query, .. } = &self.overlay else { return vec![] };
        let mut items = Vec::new();
        let typed = PathBuf::from(query.trim());
        if typed.is_absolute() && typed.is_dir() {
            items.push(typed);
        }
        for p in self.frecency.query(query, 12) {
            if !items.contains(&p) {
                items.push(p);
            }
        }
        items.truncate(12);
        items
    }

    pub fn palette_view(&self) -> Vec<Cmd> {
        match &self.overlay {
            Overlay::Palette { query, .. } => Self::palette_items(query),
            _ => vec![],
        }
    }

    /// Itens da renomeação em lote, na ordem em que aparecem na lista.
    fn batch_items(&self) -> Vec<rename::Item> {
        let tab = self.tab();
        let targets: HashSet<PathBuf> = tab.targets().into_iter().collect();
        tab.view
            .iter()
            .map(|&i| &tab.entries[i])
            .filter(|e| targets.contains(&e.path))
            .map(|e| rename::Item { path: e.path.clone(), modified: e.modified, is_dir: e.is_dir })
            .collect()
    }

    /// Prévia mostrada enquanto o modelo é digitado: quantos mudam e os primeiros pares (antes, depois).
    pub fn batch_preview(&self, pattern: &str) -> Result<(usize, Vec<(String, String)>), String> {
        let pairs = rename::plan(pattern, &self.batch_items())?;
        let first = pairs.iter().take(6).map(|(from, to)| (ops::name(from), ops::name(to))).collect();
        Ok((pairs.len(), first))
    }

    fn submit_prompt(&mut self) -> Task<Message> {
        let Overlay::Prompt { kind, value } = std::mem::replace(&mut self.overlay, Overlay::None) else { return Task::none() };
        let value = value.trim().to_string();
        if value.is_empty() {
            return Task::none();
        }
        let dir = self.tab().path.clone();
        if matches!(kind, PromptKind::Rename | PromptKind::NewFolder | PromptKind::NewFile) {
            if let Err(e) = filename::check(&value) {
                self.overlay = Overlay::Prompt { kind, value };
                return self.notify(e, true);
            }
        }
        match kind {
            PromptKind::Search => self.start_search(value),
            PromptKind::ContentSearch => self.start_search(format!("{}{value}", arbor_core::search::CONTENT)),
            PromptKind::GlobalSearch => self.start_search(format!("{}{value}", crate::global_search::PREFIX)),
            PromptKind::SelectMask | PromptKind::DeselectMask => self.submit_mask(kind, &value),
            PromptKind::SaveLayout => match crate::layouts::save(&value, &self.session()) {
                Ok(()) => self.notify(trf("Layout \"{}\" salvo", &[&value.trim()]), false),
                Err(e) => self.notify(e, true),
            },
            PromptKind::OpenLayout => match crate::layouts::load(&value) {
                Ok(session) => {
                    let task = self.restore(session);
                    Task::batch([task, self.notify(format!("Layout \"{}\" aberto", value.trim()), false)])
                }
                Err(e) => self.notify(e, true),
            },
            PromptKind::BatchRename => match rename::plan(&value, &self.batch_items()) {
                Ok(pairs) if pairs.is_empty() => self.notify("Nenhum nome muda com esse modelo", false),
                Ok(pairs) => self.start(Op::RenameMany { pairs }),
                Err(e) => {
                    self.overlay = Overlay::Prompt { kind, value };
                    self.notify(e, true)
                }
            },
            PromptKind::Rename => {
                let Some(from) = self.tab().current().map(|e| e.path.clone()) else { return Task::none() };
                let to = renamed(&from, &value);
                if to == from {
                    return Task::none();
                }
                self.start(Op::Rename { from, to })
            }
            PromptKind::NewFolder => {
                let path = ops::unique_dest(&dir, &value);
                self.start(Op::Mkdir { path })
            }
            PromptKind::NewFile => {
                let path = ops::unique_dest(&dir, &value);
                self.tab_mut().focus_on_load = vec![path.clone()];
                Task::perform(
                    async move {
                        let p = path.clone();
                        // ".zip" nasce como zip vazio válido, como "Nova pasta compactada" do Windows.
                        let body: &'static [u8] = if shortcut::is_zip_name(&value) { &shortcut::EMPTY_ZIP } else { &[] };
                        tokio::task::spawn_blocking(move || {
                            use std::io::Write;
                            std::fs::OpenOptions::new().write(true).create_new(true).open(&p)?.write_all(body)
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()))
                        .map(|()| path)
                    },
                    Message::Created,
                )
            }
            PromptKind::OpenWith => {
                let Some(file) = self.tab().current().map(|e| e.path.clone()) else { return Task::none() };
                match launch::open_with(&value, &file) {
                    Ok(()) => Task::none(),
                    Err(err) => self.notify(err, true),
                }
            }
            PromptKind::GoTo => {
                let picked = self.chosen_suggestion();
                let typed = picked.is_none().then(|| value.clone());
                let value = picked.unwrap_or(value);
                let expanded = if let Some(rest) = value.strip_prefix('~') {
                    dirs::home_dir().map(|h| h.join(rest.trim_start_matches(['/', '\\']))).unwrap_or_else(|| PathBuf::from(&value))
                } else {
                    PathBuf::from(&value)
                };
                let target = if expanded.is_relative() { dir.join(expanded) } else { expanded };
                if target.is_dir() || network::server_root(&target).is_some() {
                    let pane = self.active;
                    self.navigate(pane, target)
                } else if let Some(parent) = target.parent().filter(|_| target.exists()) {
                    let pane = self.active;
                    let task = self.navigate(pane, parent.to_path_buf());
                    self.tab_mut().focus_on_load = vec![target];
                    task
                } else if let Some(verb) = typed.as_deref().and_then(crate::address_verbs::parse) {
                    self.run_verb(verb)
                } else if let Some(result) =
                    typed.filter(|_| crate::address_cmd::enabled()).and_then(|t| crate::address_cmd::start(&t, &dir))
                {
                    match result {
                        Ok(()) => Task::none(),
                        Err(e) => self.notify(e, true),
                    }
                } else {
                    self.notify(trf("Caminho não encontrado: {}", &[&target.display()]), true)
                }
            }
        }
    }

    fn on_key(&mut self, key: Key, mods: Modifiers, text: Option<String>, captured: bool) -> Task<Message> {
        let named = match &key {
            Key::Named(n) => Some(*n),
            _ => None,
        };
        // Overlays primeiro.
        // Num diálogo sem campo de texto, Enter capturado é o mesmo Enter que rodou o comando na paleta:
        // não pode fechar, abrir nem confirmar o que acabou de aparecer.
        let has_field = matches!(self.overlay, Overlay::None | Overlay::Palette { .. } | Overlay::Frecent { .. } | Overlay::Prompt { .. });
        if captured && named == Some(Named::Enter) && !has_field {
            return Task::none();
        }
        match &mut self.overlay {
            Overlay::Palette { query, selected } => {
                let n = Self::palette_items(query).len();
                match named {
                    Some(Named::Escape) => self.overlay = Overlay::None,
                    Some(Named::ArrowDown) if n > 0 => *selected = (*selected + 1) % n,
                    Some(Named::ArrowUp) if n > 0 => *selected = (*selected + n - 1) % n,
                    _ => {}
                }
                return Task::none();
            }
            Overlay::Frecent { .. } => {
                let n = self.jump_view().len();
                if let Overlay::Frecent { selected, .. } = &mut self.overlay {
                    match named {
                        Some(Named::Escape) => self.overlay = Overlay::None,
                        Some(Named::ArrowDown) if n > 0 => *selected = (*selected + 1) % n,
                        Some(Named::ArrowUp) if n > 0 => *selected = (*selected + n - 1) % n,
                        _ => {}
                    }
                }
                return Task::none();
            }
            Overlay::Conflict { .. } => {
                let choice = match (&key, named) {
                    (_, Some(Named::Escape)) => Some(None),
                    (_, Some(Named::Enter)) => Some(Some(Conflict::KeepBoth)),
                    (Key::Character(c), _) => match c.to_lowercase().as_str() {
                        "s" => Some(Some(Conflict::Replace)),
                        "p" => Some(Some(Conflict::Skip)),
                        "m" => Some(Some(Conflict::KeepBoth)),
                        "n" => return self.update(Message::KeepNewer),
                        _ => None,
                    },
                    _ => None,
                };
                return choice.map_or_else(Task::none, |c| self.update(Message::ResolveConflict(c)));
            }
            Overlay::Prompt { .. } => return self.prompt_key(named),
            Overlay::Preview { .. } => {
                return match named {
                    // Shift+Espaço na prévia: desce para o mini player
                    Some(Named::Space) if mods.shift() => self.play_dock(),
                    Some(Named::Escape | Named::Space) => {
                        self.overlay = Overlay::None;
                        Task::none()
                    }
                    // o que está tocando desce para o mini player em vez de parar
                    Some(Named::ArrowDown) => {
                        self.dock_running();
                        self.move_cursor(if self.tab().grid { 100 } else { 1 }, false)
                    }
                    Some(Named::ArrowUp) => {
                        self.dock_running();
                        self.move_cursor(if self.tab().grid { -100 } else { -1 }, false)
                    }
                    Some(Named::ArrowRight) => {
                        self.dock_running();
                        self.move_cursor(1, false)
                    }
                    Some(Named::ArrowLeft) => {
                        self.dock_running();
                        self.move_cursor(-1, false)
                    }
                    None if matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("r")) && !mods.command() && !mods.alt() => {
                        self.set_preview_raw(!self.preview_raw)
                    }
                    Some(Named::Enter) => {
                        self.overlay = Overlay::None;
                        self.run(Cmd::Open)
                    }
                    // tocar e saltar, como nos players: P (ou K), J e L
                    None if mods.command() || mods.alt() => Task::none(),
                    None => match &key {
                        Key::Character(c) if c.eq_ignore_ascii_case("p") || c.eq_ignore_ascii_case("k") => self.play_toggle(),
                        Key::Character(c) if c.eq_ignore_ascii_case("j") => self.play_skip(-10.0),
                        Key::Character(c) if c.eq_ignore_ascii_case("l") => self.play_skip(10.0),
                        Key::Character(c) if c.eq_ignore_ascii_case("m") => self.play_dock(),
                        _ => Task::none(),
                    },
                    _ => Task::none(),
                };
            }
            Overlay::Diff(_) => return self.diff_key(named, &key),
            Overlay::DiskUsage { .. } => {
                if matches!(named, Some(Named::Escape | Named::Enter)) {
                    self.disk_stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.overlay = Overlay::None;
                }
                return Task::none();
            }
            Overlay::Settings { tab } => {
                match named {
                    Some(Named::Escape) => self.overlay = Overlay::None,
                    Some(Named::ArrowRight) => *tab = (*tab + 1) % crate::prefs::TABS.len(),
                    Some(Named::ArrowLeft) => *tab = (*tab + crate::prefs::TABS.len() - 1) % crate::prefs::TABS.len(),
                    _ => {}
                }
                return Task::none();
            }
            Overlay::Properties { .. } | Overlay::Git | Overlay::OpenWith { .. } => {
                if matches!(named, Some(Named::Escape | Named::Enter)) {
                    self.overlay = Overlay::None;
                }
                return Task::none();
            }
            Overlay::Menu(_) => return self.menu_key(named),
            Overlay::Jump(_) => return self.jump_key(named),
            Overlay::DropChoice { .. } => {
                if matches!(named, Some(Named::Escape)) {
                    self.overlay = Overlay::None;
                }
                return Task::none();
            }
            Overlay::Confirm { .. } => {
                return match named {
                    Some(Named::Enter) => self.confirmed(),
                    Some(Named::Escape) => {
                        self.overlay = Overlay::None;
                        Task::none()
                    }
                    _ => Task::none(),
                };
            }
            Overlay::None => {}
        }

        // Renomeação inline na lista: Esc cancela, Tab confirma e avança para o próximo item (Shift+Tab volta).
        if self.inline_rename.is_some() {
            match named {
                Some(Named::Escape) => {
                    self.inline_rename = None;
                    return iced::advanced::widget::operate(focusable::unfocus());
                }
                Some(Named::Tab) => {
                    let submit = self.commit_inline_rename();
                    let step = if mods.shift() { -1 } else { 1 };
                    let mv = self.move_cursor(step, false);
                    let next = self.run(Cmd::Rename);
                    return Task::batch([submit, mv, next]);
                }
                _ => {}
            }
        }

        // Atalhos do usuário valem antes dos de fábrica. Num campo de texto, só os com Ctrl/Alt ou teclas F.
        let is_f = matches!(&key, Key::Named(n) if format!("{n:?}").strip_prefix('F').is_some_and(|d| d.parse::<u8>().is_ok()));
        if !captured || mods.command() || mods.alt() || is_f {
            if let Some(cmd) = keymap::lookup(&key, mods) {
                return self.run(cmd);
            }
        }
        let cmd_mod = mods.command();
        let mac = crate::platform::mac();
        let grid = self.tab().grid;
        // Teclas que funcionam mesmo com o filtro focado.
        match named {
            Some(Named::Escape) => {
                if !matches!(self.gesture, Gesture::None) {
                    self.gesture = Gesture::None;
                    pointer::arm(false);
                }
                let tab = self.tab_mut();
                if !tab.filter.is_empty() {
                    tab.filter.clear();
                    let show = self.show_hidden;
                    self.tab_mut().rebuild(show);
                }
                return iced::advanced::widget::operate(focusable::unfocus());
            }
            // Finder: ⌘↑ sobe uma pasta, ⌘↓ abre
            Some(Named::ArrowUp) if mac && cmd_mod && !captured => return self.go_up(),
            Some(Named::ArrowDown) if mac && cmd_mod && !captured => return self.run(Cmd::Open),
            // Descer do filtro leva o foco para a lista: com o cursor preso no campo, Ctrl+C, Delete e Enter agiriam nele.
            Some(Named::ArrowDown | Named::ArrowUp) => {
                let step = if grid { 100 } else { 1 };
                let moved = self.move_cursor(if named == Some(Named::ArrowDown) { step } else { -step }, mods.shift());
                let leave = if self.inline_rename.is_none() { iced::advanced::widget::operate(focusable::unfocus()) } else { Task::none() };
                return Task::batch([moved, leave]);
            }
            Some(Named::PageDown) => return self.move_cursor(1000, mods.shift()),
            Some(Named::PageUp) => return self.move_cursor(-1000, mods.shift()),
            Some(Named::ArrowLeft) if mods.alt() && mods.shift() && !captured => return self.run(Cmd::MoveTabLeft),
            Some(Named::ArrowRight) if mods.alt() && mods.shift() && !captured => return self.run(Cmd::MoveTabRight),
            Some(Named::Tab) if mods.control() => return self.run(if mods.shift() { Cmd::PrevTab } else { Cmd::NextTab }),
            Some(Named::ContextMenu) => return self.keyboard_menu(),
            Some(Named::F10) if mods.shift() => return self.keyboard_menu(),
            Some(Named::F2) if mods.shift() => return self.run(Cmd::CompareDirs),
            Some(Named::F2) => return self.run(Cmd::Rename),
            Some(Named::F3) => return self.run(Cmd::ToggleDual),
            Some(Named::F5) if mods.shift() => return self.run(Cmd::CopyToOther),
            Some(Named::F5) => return self.run(Cmd::Refresh),
            Some(Named::F6) if mods.shift() => return self.run(Cmd::MoveToOther),
            Some(Named::F6) if !captured => return self.run(Cmd::GoTo),
            Some(Named::F6) => return iced::advanced::widget::operate(focusable::unfocus()),
            Some(Named::F7) => return self.run(Cmd::NewFolder),
            Some(Named::F4) => return self.run(Cmd::GoTo),
            Some(Named::F8) => return self.run(Cmd::Trash),
            Some(Named::F11) => return window::oldest().and_then(window::toggle_maximize),
            Some(Named::F12) => return self.run(Cmd::ToggleFps),
            _ => {}
        }
        if cmd_mod {
            if let Key::Character(c) = &key {
                let c = c.to_lowercase();
                // Windows Explorer: Ctrl+Shift+1..8 escolhem o modo de exibição diretamente.
                if mods.shift() {
                    let mode = match c.as_str() {
                        "1" | "!" => Some(Some(5)),
                        "2" | "@" => Some(Some(4)),
                        "3" | "#" => Some(Some(3)),
                        "4" | "$" => Some(Some(2)),
                        "5" | "%" => Some(Some(0)),
                        "6" | "^" => Some(None),
                        "7" | "&" => Some(Some(1)),
                        "8" | "*" => Some(Some(crate::view_modes::CONTENT)),
                        _ => None,
                    };
                    if let Some(m) = mode {
                        return self.set_view_mode(m);
                    }
                }
                let cmd = match (c.as_str(), mods.shift()) {
                    ("p", true) => Some(Cmd::Palette),
                    ("[", _) if mac => Some(Cmd::Back),
                    ("]", _) if mac => Some(Cmd::Forward),
                    ("i", false) if mac && !captured => Some(Cmd::Properties),
                    (".", true) if mac => Some(Cmd::ToggleHidden),
                    ("o", false) if mac && !captured => Some(Cmd::Open),
                    ("k", false) => Some(Cmd::Jump),
                    (",", false) => Some(Cmd::Settings),
                    ("=" | "+", _) => Some(Cmd::ZoomIn),
                    ("-", _) => Some(Cmd::ZoomOut),
                    ("c", true) => Some(Cmd::CopyPath),
                    ("n", true) => Some(Cmd::NewFolder),
                    ("n", false) => Some(Cmd::NewWindow),
                    ("t", false) => Some(Cmd::NewTab),
                    ("e", false) => Some(Cmd::Extract),
                    ("e", true) => Some(Cmd::Compress),
                    ("t", true) => Some(Cmd::ReopenTab),
                    ("d", true) => Some(Cmd::DuplicateTab),
                    ("d", false) if !captured => Some(Cmd::Trash),
                    ("w", false) => Some(Cmd::CloseTab),
                    ("r", false) => Some(Cmd::Refresh),
                    ("l", false) => Some(Cmd::GoTo),
                    ("f", false) if mods.alt() => Some(Cmd::GlobalSearch),
                    ("f", false) => Some(Cmd::Filter),
                    ("f", true) => Some(Cmd::Search),
                    ("g", true) => Some(Cmd::ContentSearch),
                    ("h", false) => Some(Cmd::ToggleHidden),
                    ("g", false) => Some(Cmd::ToggleGrid),
                    ("b", false) => Some(Cmd::FlatView),
                    ("1", _) => Some(Cmd::SortName),
                    ("2", _) => Some(Cmd::SortSize),
                    ("3", _) => Some(Cmd::SortModified),
                    ("4", _) => Some(Cmd::SortKind),
                    ("'", _) => Some(Cmd::Terminal),
                    ("\\", _) => Some(Cmd::ToggleDual),
                    // Ctrl+C/X/V/Z/A dentro de um campo de texto são do campo.
                    ("c", false) if !captured => Some(Cmd::Copy),
                    ("x", false) if !captured => Some(Cmd::Cut),
                    ("v", false) if !captured => Some(Cmd::Paste),
                    ("z", false) if !captured => Some(Cmd::Undo),
                    ("z", true) | ("y", false) if !captured => Some(Cmd::Redo),
                    ("a", false) if !captured => Some(Cmd::SelectAll),
                    _ => None,
                };
                return cmd.map_or_else(Task::none, |c| self.run(c));
            }
        }
        // Alt+P (painel de visualização do Explorer) e Alt+Shift+P abrem o mesmo painel, que já traz o preview.
        if mods.alt() && matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("p")) {
            return self.run(Cmd::Details);
        }
        // Alt+D: barra de endereço, como no Explorer.
        if mods.alt() && !mods.shift() && matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("d")) {
            return self.run(Cmd::GoTo);
        }
        if captured {
            return Task::none();
        }
        match named {
            Some(Named::Enter) if mods.alt() => return self.run(Cmd::Properties),
            // Finder: Return renomeia; abrir é ⌘O ou ⌘↓
            Some(Named::Enter) if mac && !cmd_mod && !mods.shift() => return self.run(Cmd::Rename),
            Some(Named::Enter) => return self.run(if mods.shift() { Cmd::OpenDefault } else { Cmd::Open }),
            Some(Named::Space) if mods.shift() => return self.play_compact(),
            Some(Named::Space) => return self.run(Cmd::Preview),
            // Finder: ⌘⌫ move para o Lixo, ⌥⌘⌫ exclui direto
            Some(Named::Backspace) if mac && cmd_mod && mods.alt() => return self.run(Cmd::DeleteNow),
            Some(Named::Backspace) if mac && cmd_mod && trashbin::is(&self.tab().path) => return self.run(Cmd::Purge),
            Some(Named::Backspace) if mac && cmd_mod => return self.run(Cmd::Trash),
            Some(Named::Backspace) => return self.go_up(),
            Some(Named::Delete) if mods.shift() => return self.run(Cmd::DeleteNow),
            Some(Named::Delete) if trashbin::is(&self.tab().path) => return self.run(Cmd::Purge),
            Some(Named::Delete) => return self.run(Cmd::Trash),
            Some(Named::Tab) => return self.run(Cmd::SwitchPane),
            Some(Named::Home) if mods.alt() => return self.navigate(self.active, self.home.clone()),
            Some(Named::Home) => return self.move_cursor(isize::MIN, mods.shift()),
            Some(Named::End) => return self.move_cursor(isize::MAX, mods.shift()),
            Some(Named::ArrowLeft) if mods.alt() => return self.run(Cmd::Back),
            Some(Named::ArrowRight) if mods.alt() => return self.run(Cmd::Forward),
            Some(Named::ArrowUp) if mods.alt() => return self.go_up(),
            Some(Named::ArrowRight) if grid => return self.move_cursor(1, mods.shift()),
            Some(Named::ArrowLeft) if grid => return self.move_cursor(-1, mods.shift()),
            Some(Named::ArrowRight) => return self.expand_key(true).unwrap_or_else(|| self.run(Cmd::Open)),
            Some(Named::ArrowLeft) => return self.expand_key(false).unwrap_or_else(|| self.go_up()),
            _ => {}
        }
        // "?" abre a paleta, que lista todos os comandos com o atalho de cada um (os do arquivo `keys` incluídos).
        if text.as_deref() == Some("?") && !cmd_mod && !mods.alt() && self.tab().filter.is_empty() {
            return self.run(Cmd::Palette);
        }
        // Digitar filtra a pasta na hora, sem precisar clicar no campo.
        if let Some(t) = text.filter(|t| !mods.alt() && !cmd_mod && t.chars().all(|c| !c.is_control()) && !t.trim().is_empty()) {
            let show = self.show_hidden;
            let tab = self.tab_mut();
            tab.filter.push_str(&t);
            tab.rebuild(show);
            let id = tab.filter_id();
            let tab_id = tab.id;
            return Task::batch([op::focus(id.clone()), op::move_cursor_to_end(id), self.reveal_cursor(tab_id)]);
        }
        Task::none()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // Só mensagens que podem mudar abas ou painéis gravam a sessão; quadros, rolagem e progresso não.
        let structural = matches!(
            message,
            Message::Run(_)
                | Message::Key { .. }
                | Message::Navigate(_)
                | Message::NavigateIn { .. }
                | Message::Activate { .. }
                | Message::SelectTab { .. }
                | Message::CloseTabAt { .. }
                | Message::NewTabIn(_)
                | Message::PromptSubmit
                | Message::PaletteRun(_)
        );
        // estas chegam às dezenas por segundo e não mexem na seleção nem nos itens
        let passive = matches!(
            message,
            Message::Hover { .. }
                | Message::Scrolled { .. }
                | Message::ListSized { .. }
                | Message::PointerMoved(_)
                | Message::DragOver(_)
                | Message::DragLeave { .. }
                | Message::Thumb { .. }
                | Message::Extras(_)
                | Message::Frame(_)
                | Message::MotionTick
                | Message::StallTick(_)
                | Message::Modifiers(_)
                | Message::MenuHover(_)
                | Message::SubmenuHover(_)
                | Message::PaletteHover(_)
        );
        let before = std::mem::discriminant(&self.overlay);
        let task = self.handle(message);
        if !passive {
            self.panes.iter_mut().for_each(|p| p.tab_mut().retally());
        }
        if structural {
            self.persist();
        }
        self.stop_orphan_player();
        self.observe_motion(before);
        Task::batch([task, self.reread_shown(), self.refresh_details()])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Listed { tab, generation, snap } => self.on_listed(tab, generation, snap),
            Message::Window(action) => crate::window_chrome::run(action),
            Message::Glass(on) => {
                self.glass = on;
                self.refresh_aurora();
                Task::none()
            }
            Message::Frame(at) => {
                if let Some(fps) = &mut self.fps {
                    fps.push(at);
                }
                Task::none()
            }
            m @ (Message::UpdateCheck { .. }
            | Message::UpdateChecked { .. }
            | Message::UpdateInstall
            | Message::UpdateProgress(_)
            | Message::UpdateRestart
            | Message::UpdateDismiss) => self.on_update(m),
            Message::Key { key, modifiers, text, captured } => self.on_key(key, modifiers, text, captured),
            Message::Modifiers(m) => {
                self.modifiers = m;
                Task::none()
            }
            Message::Resized(size) => {
                self.window = size;
                self.details_w = details::clamp_width(self.details_w, size.width, self.side_total());
                let ids: Vec<u64> = self.panes.iter().map(|p| p.tab().id).collect();
                let maximized = window::latest().and_then(window::is_maximized).map(Message::Maximized);
                Task::batch(ids.into_iter().map(|id| self.request_thumbs(id)).chain([maximized]).collect::<Vec<_>>())
            }
            Message::MotionTick => Task::none(),
            Message::StallTick(at) => {
                if let Some(blocked) = self.stall.as_mut().and_then(|s| s.tick(at)) {
                    eprintln!("[arbor] interface presa por {} ms", blocked.as_millis());
                }
                Task::none()
            }
            Message::Maximized(on) => {
                self.maximized = on;
                Task::none()
            }
            Message::PropsLoaded { path, preview, props } => self.on_props(path, preview, props),
            Message::DetailsResizeStart => self.details_resize_start(),
            Message::SidebarToggle(group) => self.toggle_sidebar_group(group),
            Message::SidebarResizeStart => self.sidebar_resize_start(),
            Message::Repos { tab, dir, repos } => self.on_repos(tab, dir, repos),
            Message::Git { tab, dir, info } => self.on_git(tab, dir, info),
            Message::Branch { tab, dir, branch } => self.on_branch(tab, dir, branch),
            Message::GitOpen => {
                if self.tab().git.is_some() {
                    self.overlay = Overlay::Git;
                }
                Task::none()
            }
            Message::OpenWorktree(path) => {
                self.overlay = Overlay::None;
                self.navigate(self.active, path)
            }
            Message::OpenWorktreeNewTab(path) => {
                self.overlay = Overlay::None;
                self.new_tab_at(self.active, path)
            }
            Message::GitSwitch(branch) => {
                let Some(root) = self.tab().git.as_ref().map(|g| g.root.clone()) else { return Task::none() };
                let ok_msg = format!("Branch: {branch}");
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || crate::git::switch_branch(&root, &branch))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |r| Message::GitActionDone(r.map(|()| ok_msg.clone())),
                )
            }
            Message::GitStage { path, stage } => {
                let Some(root) = self.tab().git.as_ref().map(|g| g.root.clone()) else { return Task::none() };
                let ok_msg = if stage { format!("Staged: {path}") } else { format!("Unstaged: {path}") };
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || crate::git::set_staged(&root, &path, stage))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |r| Message::GitActionDone(r.map(|()| ok_msg.clone())),
                )
            }
            Message::GitActionDone(result) => {
                let id = self.tab().id;
                let toast = match result {
                    Ok(msg) => self.notify(msg, false),
                    Err(e) => self.notify(e, true),
                };
                Task::batch([toast, self.scan_repos(id), self.read_branch(id)])
            }
            Message::GitRefresh => {
                let id = self.tab().id;
                Task::batch([self.scan_repos(id), self.read_branch(id)])
            }
            Message::OpenWithLoaded { file, apps } => {
                if let Overlay::OpenWith { file: cur, apps: slot } = &mut self.overlay {
                    if *cur == file {
                        *slot = Some(apps);
                    }
                }
                Task::none()
            }
            Message::OpenWithRun { file, exec } => {
                self.overlay = Overlay::None;
                match launch::open_with(&exec, &file) {
                    Ok(()) => Task::none(),
                    Err(e) => self.notify(e, true),
                }
            }
            Message::OpenWithManual => self.open_prompt(PromptKind::OpenWith, String::new()),
            Message::InlineRenameChanged(v) => {
                if let Some((_, cur)) = &mut self.inline_rename {
                    *cur = v;
                }
                Task::none()
            }
            Message::InlineRenameSubmit => self.commit_inline_rename(),
            Message::DirSizes { tab, dir, sizes } => self.on_dir_sizes(tab, dir, sizes),
            Message::Dropped(path) => {
                // O sistema avisa um arquivo por vez; juntos viram uma operação, um conflito e um desfazer.
                self.dropped.push(path);
                if self.dropped.len() > 1 {
                    return Task::none();
                }
                Task::perform(async { tokio::time::sleep(DROP_WINDOW).await }, |()| Message::DropEnded)
            }
            Message::DropEnded => {
                let dest = self.tab().path.clone();
                let mut sources = std::mem::take(&mut self.dropped);
                sources.retain(|p| p.parent() != Some(dest.as_path()));
                if computer::is_virtual(&dest) || sources.is_empty() {
                    return Task::none();
                }
                self.transfer(Op::Copy { sources, dest, conflict: Conflict::KeepBoth })
            }
            Message::Run(cmd) => self.run(cmd),
            Message::ContextMenu { tab, index } => {
                if let Some(pane) = self.pane_of(tab) {
                    self.active = pane;
                }
                let Some(t) = self.find_tab(tab) else { return Task::none() };
                let Some(i) = index else {
                    let target = Some(t.path.clone());
                    return self.open_menu(MenuKind::Background, target);
                };
                let Some(entry) = t.entry_at(i).cloned() else { return Task::none() };
                // Como no Explorer: botão direito fora da seleção seleciona só o item clicado.
                let task = if t.selected.contains(&entry.path) {
                    t.cursor = i;
                    Task::none()
                } else {
                    let saved = std::mem::take(&mut self.modifiers);
                    let task = self.click(tab, i);
                    self.modifiers = saved;
                    task
                };
                Task::batch([task, self.open_menu(MenuKind::Item { dir: entry.is_dir }, Some(entry.path))])
            }
            Message::SidebarMenu(path) => self.open_menu(MenuKind::Sidebar, Some(path)),
            Message::AddressMenu { tab, path } => {
                if let Some(pane) = self.pane_of(tab) {
                    self.active = pane;
                }
                self.open_menu(MenuKind::Address, Some(path))
            }
            Message::OpenMenu(kind) => self.open_menu(kind, None),
            Message::MenuRun(cmd) => self.run_from_menu(cmd),
            Message::JumpOpen { kind, dir } => self.open_jump(kind, dir),
            Message::JumpListed { generation, dirs } => self.jump_listed(generation, dirs),
            Message::JumpPick(i) => self.jump_pick(i),
            Message::JumpHover(i) => {
                if let Overlay::Jump(j) = &mut self.overlay {
                    j.selected = Some(i);
                }
                Task::none()
            }
            Message::MenuHover(i) => self.menu_hover(i),
            Message::SubmenuHover(i) => self.submenu_hover(i),
            Message::MenuIntent(intent) => self.menu_intent(intent),
            Message::EditorOpened(result) => match result {
                Ok(()) => Task::none(),
                Err(e) => self.notify(e, true),
            },
            Message::Click { tab, index } => {
                if self.clicks.press(tab, index, pointer::get(), Instant::now()) {
                    return self.update(Message::Activate { tab, index });
                }
                self.click(tab, index)
            }
            Message::Hover { tab, index, over } => {
                // a saída de um item pode chegar depois da entrada no vizinho: só apaga o que ainda é o dela
                if over {
                    self.hover = Some((tab, index));
                } else if self.hover == Some((tab, index)) {
                    self.hover = None;
                }
                Task::none()
            }
            Message::Activate { tab, index } => {
                // o botão ainda está apertado: soltar não pode selecionar nem arrastar itens da pasta nova
                self.gesture = Gesture::None;
                let Some(pane) = self.pane_of(tab) else { return Task::none() };
                let entry = self.find_tab(tab).and_then(|t| t.entry_at(index).cloned());
                match entry {
                    Some(e) => self.open_entry(pane, e),
                    None => Task::none(),
                }
            }
            Message::ListSized { tab, size } => {
                if let Some(t) = self.find_tab(tab) {
                    t.viewport_h = size.height;
                }
                self.request_thumbs(tab)
            }
            Message::Scrolled { tab, viewport } => {
                // rolando, o item sob o mouse muda sem que ele se mexa: melhor apagar que realçar o errado
                self.hover = None;
                if let Some(t) = self.find_tab(tab) {
                    t.scroll_y = viewport.absolute_offset().y;
                    t.viewport_h = viewport.bounds().height;
                }
                self.request_thumbs(tab)
            }
            Message::Navigate(path) => {
                let pane = self.active;
                self.navigate(pane, path)
            }
            Message::NavigateIn { tab, path } => {
                let Some(pane) = self.pane_of(tab) else { return Task::none() };
                self.active = pane;
                self.navigate(pane, path)
            }
            Message::SelectTab { pane, index } => {
                self.active = pane;
                // soltar o botão depois de arrastar uma aba também chega aqui, com o índice de antes
                if self.tab_just_dropped() {
                    return Task::none();
                }
                self.panes[pane].active = index.min(self.panes[pane].tabs.len() - 1);
                Task::none()
            }
            Message::TabPress { pane, index } => {
                self.tab_press(pane, index);
                Task::none()
            }
            Message::CloseTabAt { pane, index } => self.close_tab(pane, index),
            Message::TabMenu { pane, index } => self.tab_menu(pane, index),
            Message::SidebarHover(on) => {
                self.sidebar_hover = on && self.sidebar_hide;
                Task::none()
            }
            Message::NewTabIn(pane) => self.new_tab(pane),
            Message::FocusPane(pane) => {
                self.active = pane;
                Task::none()
            }
            Message::SortBy { tab, key } => self.sort_tab(tab, key),
            Message::FilterChanged { tab, value } => {
                let show = self.show_hidden;
                if let Some(pane) = self.pane_of(tab) {
                    self.active = pane;
                }
                if let Some(t) = self.find_tab(tab) {
                    t.filter = value;
                    t.rebuild(show);
                    t.scroll_y = 0.0;
                    let scroll = op::scroll_to(t.scroll_id(), AbsoluteOffset { x: 0.0, y: 0.0 });
                    return Task::batch([scroll, self.request_thumbs(tab)]);
                }
                Task::none()
            }
            Message::FilterSubmit => {
                // Ctrl+Enter no filtro busca o mesmo texto nas subpastas.
                let task = self.run(if self.modifiers.command() { Cmd::Search } else { Cmd::Open });
                Task::batch([task, iced::advanced::widget::operate(focusable::unfocus())])
            }
            Message::PaletteQuery(q) => {
                if let Overlay::Palette { query, selected } = &mut self.overlay {
                    *query = q;
                    *selected = 0;
                }
                Task::none()
            }
            Message::PaletteHover(i) => {
                if let Overlay::Palette { selected, .. } = &mut self.overlay {
                    *selected = i;
                }
                Task::none()
            }
            Message::PaletteRun(index) => {
                let Overlay::Palette { query, selected } = &self.overlay else { return Task::none() };
                let i = if index == usize::MAX { *selected } else { index };
                let cmd = Self::palette_items(query).get(i).copied();
                self.overlay = Overlay::None;
                cmd.map_or_else(Task::none, |c| self.run(c))
            }
            Message::JumpQuery(q) => {
                if let Overlay::Frecent { query, selected } = &mut self.overlay {
                    *query = q;
                    *selected = 0;
                }
                Task::none()
            }
            Message::JumpRun(index) => {
                let Overlay::Frecent { selected, .. } = &self.overlay else { return Task::none() };
                let i = if index == usize::MAX { *selected } else { index };
                let target = self.jump_view().get(i).cloned();
                self.overlay = Overlay::None;
                match target {
                    Some(dir) => {
                        let pane = self.active;
                        self.navigate(pane, dir)
                    }
                    None => Task::none(),
                }
            }
            Message::PromptChanged(v) => {
                let goto = matches!(self.overlay, Overlay::Prompt { kind: PromptKind::GoTo, .. });
                if let Overlay::Prompt { value, .. } = &mut self.overlay {
                    *value = v.clone();
                }
                if goto {
                    self.request_suggestions(v)
                } else {
                    Task::none()
                }
            }
            Message::Suggested { generation, items } => self.on_suggested(generation, items),
            Message::SuggestPick(i) => self.accept_suggestion(Some(i)),
            Message::Zoom(larger) => self.zoom(larger),
            Message::TreeToggle(path) => self.tree_toggle(path),
            Message::OpenSearch(i) => match self.searches.get(i).cloned() {
                Some(s) => self.start_search_in(s.root, s.query),
                None => Task::none(),
            },
            Message::RemoveSearch(i) => self.remove_search(i),
            Message::ToggleExpand { tab, path } => self.toggle_expand(tab, path),
            Message::Expanded { tab, generation, dir, snap } => self.on_expanded(tab, generation, dir, snap),
            Message::TrashListed(result) => self.on_trash_listed(result),
            Message::TrashDone(result) => self.on_trash_done(result),
            Message::Confirmed => self.confirmed(),
            Message::Ejected(result) => {
                let note = match result {
                    Ok(()) => self.notify("Pode remover a mídia com segurança", false),
                    Err(e) => self.notify(trf("Não ejetou: {}", &[&e]), true),
                };
                Task::batch([note, scan_drives()])
            }
            #[cfg(target_os = "linux")]
            Message::Mounted { tab, result } => {
                let Some(pane) = self.pane_of(tab).filter(|&p| self.panes[p].tab().id == tab) else { return Task::none() };
                match result {
                    // Troca o caminho sem histórico: voltar não remonta o compartilhamento.
                    Ok(dir) if network::split_share(&self.panes[pane].tab().path).is_some() => {
                        self.panes[pane].tab_mut().path = dir.clone();
                        self.load(pane, dir, false)
                    }
                    Ok(_) => Task::none(),
                    Err(e) => {
                        fail_load(self.panes[pane].tab_mut(), &e);
                        self.notify(e, true)
                    }
                }
            }
            Message::TreeLoaded { path, dirs } => {
                self.tree.children.insert(path, dirs);
                Task::none()
            }
            Message::Notice(result) => match result {
                Ok(text) => self.notify(text, false),
                Err(e) => self.notify(e, true),
            },
            Message::Created(result) => match result {
                Ok(_) => Task::none(),
                Err(e) => self.notify(trf("Não criou o arquivo: {}", &[&e]), true),
            },
            Message::PressItem { tab, index } => self.press_item(tab, index),
            Message::PressEmpty(tab) => self.press_empty(tab),
            Message::ChangePermission { path, bit } => self.change_permission(path, bit),
            Message::ToggleCheck { tab, index } => {
                if let Some(pane) = self.pane_of(tab) {
                    self.active = pane;
                }
                if let Some(t) = self.find_tab(tab) {
                    if let Some(path) = t.entry_at(index).map(|e| e.path.clone()) {
                        if !t.selected.remove(&path) {
                            t.selected.insert(path);
                        }
                        t.cursor = index;
                    }
                }
                Task::none()
            }
            Message::BandMove { tab, at } => self.band_move(tab, at),
            Message::PointerMoved(at) => self.pointer_moved(at),
            Message::PointerUp => self.pointer_up(),
            Message::PointerUpRight => self.pointer_up_right(),
            Message::PressItemRight { tab, index } => self.press_item_right(tab, index),
            Message::DropChoose(a) => self.drop_choice(a),
            Message::ColResizeStart(col) => self.resize_start(col),
            Message::ColMove { col, left } => {
                if self.columns.move_col(col, left) {
                    self.save_columns()
                } else {
                    Task::none()
                }
            }
            Message::HeaderMenu => self.open_menu(MenuKind::Columns, None),
            Message::DragOver(target) => self.drag_over(target),
            Message::DragLeave { from, back } => self.drag_leave(from, back),
            Message::DetailsLoaded { path, preview, props, link } => self.on_details(path, preview, props, link),
            Message::WaveLoaded { path, wave } => self.on_wave(path, wave),
            Message::GoToLinkTarget(target) => {
                if target.is_dir() {
                    self.navigate(self.active, target)
                } else if let Some(parent) = target.parent().map(Path::to_path_buf) {
                    let active = self.active;
                    self.panes[active].tab_mut().focus_on_load = vec![target];
                    self.navigate(active, parent)
                } else {
                    self.notify("Destino do link não encontrado", true)
                }
            }
            Message::HashFile(path) => self.hash_file(path),
            Message::HomeRefresh => {
                let mut quick = self.pins.clone();
                quick.extend(self.frecency.query("", home::FREQUENT));
                let recent = self.recent.clone();
                Task::perform(
                    async move { tokio::task::spawn_blocking(move || home::entries(&quick, &recent)).await.unwrap_or_default() },
                    Message::HomeListed,
                )
            }
            Message::HomeListed(entries) => {
                let snap = Snapshot { entries: Arc::new(entries), complete: true, elapsed: Duration::ZERO, error: None };
                let tabs: Vec<_> =
                    self.panes.iter().flat_map(|p| &p.tabs).filter(|t| home::is(&t.path)).map(|t| (t.id, t.generation)).collect();
                Task::batch(tabs.into_iter().map(|(id, generation)| self.on_listed(id, generation, snap.clone())).collect::<Vec<_>>())
            }
            Message::Hashed { path, result } => self.on_hashed(path, result),
            Message::PromptSubmit => self.submit_prompt(),
            Message::SystemTheme(mode) => match mode {
                iced::theme::Mode::None => Task::none(),
                m if crate::prefs::flag("theme_auto") => {
                    let next = crate::palettes::Palette::for_system(m == iced::theme::Mode::Dark);
                    if next == self.palette {
                        Task::none()
                    } else {
                        self.set_palette(next)
                    }
                }
                _ => Task::none(),
            },
            Message::SettingsTab(i) => {
                if let Overlay::Settings { tab } = &mut self.overlay {
                    *tab = i.min(crate::prefs::TABS.len() - 1);
                }
                Task::none()
            }
            Message::Pref { key, value } => self.set_pref(key, value),
            Message::PrefReset(key) => self.reset_pref(key),
            Message::PickTheme(p) => self.set_palette(p),
            // o X de um conflito vale "Cancelar"
            Message::CloseOverlay if matches!(self.overlay, Overlay::Conflict { .. }) => self.handle(Message::ResolveConflict(None)),
            Message::CloseOverlay => {
                if matches!(self.overlay, Overlay::DiskUsage { .. }) {
                    self.disk_stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                self.overlay = Overlay::None;
                Task::none()
            }
            Message::PreviewRaw(raw) => self.set_preview_raw(raw),
            Message::PreviewStep(dir) => self.strip_step(dir),
            Message::PreviewPick(index) => self.strip_pick(index),
            Message::PlayToggle => self.play_toggle(),
            Message::PlaySkip(delta) => self.play_skip(delta),
            Message::PlayDock => self.play_dock(),
            Message::PlayExpand => self.play_expand(),
            Message::PlayClose => {
                self.play_close();
                Task::none()
            }
            Message::PlayScrub(to) => self.play_scrub(to),
            Message::PlayScrubEnd => self.play_scrub_end(),
            Message::PlayStep(dir) => self.play_step(dir),
            Message::PlayPick(index) => self.play_pick(index),
            Message::PlaylistToggle => {
                self.playlist_open = !self.playlist_open;
                Task::none()
            }
            Message::CompactLoaded { path, content, fallback } => self.compact_loaded(path, content, fallback),
            Message::PlayerEvent(id, event) => self.player_event(id, event),
            Message::PreviewLink(url) => {
                // o documento não é confiável: só endereços de rede e e-mail, nunca arquivos ou programas
                if ["https://", "http://", "mailto:"].iter().any(|p| url.starts_with(p)) {
                    if let Err(e) = open::that_detached(&url) {
                        return self.notify(trf("Não abriu o link: {}", &[&e]), true);
                    }
                }
                Task::none()
            }
            Message::DiffLoaded { old, new, content } => self.on_diff(old, new, content),
            Message::DiffScrolled(v) => self.diff_scrolled(v.absolute_offset().y),
            Message::DiffSwap => self.diff_swap(),
            Message::DiffExternal => self.diff_external(),
            Message::PreviewLoaded { path, raw, content: loaded } => {
                if let Overlay::Preview { path: p, content, raw: shown } = &mut self.overlay {
                    if *p == path && *shown == raw {
                        let wave = if loaded.needs_wave() { details::load_wave(path) } else { Task::none() };
                        *content = Some(loaded);
                        return Task::batch([self.autoplay(), wave]);
                    }
                }
                Task::none()
            }
            Message::Extras(list) => {
                for (path, extra) in list {
                    self.extras.insert(path, Some(extra));
                }
                Task::none()
            }
            Message::Thumb { path, thumb } => {
                match thumb {
                    media::Thumb::Ready(handle) => {
                        self.thumbs.insert(path, Some(handle));
                    }
                    // Saiu da tela antes de começar: esquece e confere se já voltou, para não ficar sem miniatura.
                    media::Thumb::Skipped => {
                        self.thumbs.remove(&path);
                        let ids: Vec<u64> = self.panes.iter().map(|p| p.tab().id).collect();
                        let mut tasks: Vec<_> = ids.into_iter().map(|id| self.request_thumbs(id)).collect();
                        if matches!(self.overlay, Overlay::Preview { .. }) {
                            tasks.push(self.request_strip_thumbs());
                        }
                        return Task::batch(tasks);
                    }
                    media::Thumb::Failed => {}
                }
                Task::none()
            }
            Message::Job { id, event } => match event {
                JobEvent::Progress { done, total, current } => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                        (j.done, j.total, j.current) = (done, total, current);
                        j.rate.push(std::time::Instant::now(), done);
                    }
                    Task::none()
                }
                JobEvent::Finished(result) => {
                    let Some(pos) = self.jobs.iter().position(|j| j.id == id) else { return Task::none() };
                    let job = self.jobs.remove(pos);
                    let refresh = self.refresh_all();
                    let next = self.next_queued();
                    let detail = cards::detail(job.total, job.started.elapsed());
                    let toast = match result {
                        Ok(outcome) => {
                            let undoable = outcome.undo.is_some() && matches!(job.kind, JobKind::Normal);
                            match (outcome.undo, job.kind) {
                                (Some(u), JobKind::Normal) => {
                                    self.undo.push((u, Some(job.op), undo_store::now()));
                                    if self.undo.len() > 100 {
                                        self.undo.remove(0);
                                    }
                                    undo_store::save(&self.undo);
                                }
                                (_, JobKind::Undo { redo }) => self.redo.extend(redo),
                                _ => {}
                            }
                            let tab = self.tab_mut();
                            tab.focus_on_load = outcome.created.into_iter().filter(|p| p.parent() == Some(tab.path.as_path())).collect();
                            let id = self.cards.push(outcome.summary, detail, false, undoable);
                            Task::perform(tokio::time::sleep(Duration::from_secs(8)), move |_| Message::CardDismiss(id))
                        }
                        Err(e) if e == arbor_core::ops::NO_TRASH => self.no_trash_here(job.op),
                        Err(e) => {
                            self.cards.push(trf("Erro: {}", &[&e]), detail, true, false);
                            Task::none()
                        }
                    };
                    Task::batch([refresh, next, toast])
                }
            },
            Message::Info(text) => self.notify(text, false),
            Message::ArchiveCopied(result) => match result {
                Ok(items) => self.put_on_clip(false, items),
                Err(e) => self.notify(trf("Não copiou: {}", &[&e]), true),
            },
            Message::Opened { name, result } => match result {
                Ok(()) => Task::none(),
                Err(e) => self.notify(trf("Não abriu {}: {}", &[&name, &e]), true),
            },
            Message::CancelJob(id) => {
                // Na fila, ainda não começou: basta tirar.
                if self.jobs.iter().any(|j| j.id == id && j.queued) {
                    self.jobs.retain(|j| j.id != id);
                } else if let Some(j) = self.jobs.iter().find(|j| j.id == id) {
                    j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                Task::none()
            }
            Message::DiskScanned { dir, nodes } => self.on_disk_scanned(dir, nodes),
            Message::DiskOpen(dir) => self.scan_disk(dir),
            Message::DiskGo(dir) => self.disk_go(dir),
            Message::CardDismiss(id) => {
                self.cards.dismiss(id);
                Task::none()
            }
            Message::CardUndo(id) => {
                self.cards.dismiss(id);
                self.run(Cmd::Undo)
            }
            Message::PauseJob(id) => {
                if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id && !j.queued) {
                    j.paused = !j.paused;
                    j.pause.store(j.paused, std::sync::atomic::Ordering::Relaxed);
                }
                Task::none()
            }
            Message::ResolveConflict(choice) => {
                let Overlay::Conflict { op, .. } = std::mem::replace(&mut self.overlay, Overlay::None) else { return Task::none() };
                let Some(conflict) = choice else { return Task::none() };
                let op = match op {
                    Op::Copy { sources, dest, .. } => Op::Copy { sources, dest, conflict },
                    Op::Move { sources, dest, .. } => Op::Move { sources, dest, conflict },
                    other => other,
                };
                self.start(op)
            }
            Message::KeepNewer => {
                let Overlay::Conflict { op, clashes } = std::mem::replace(&mut self.overlay, Overlay::None) else { return Task::none() };
                let conflict = Conflict::Replace;
                let op = match op {
                    Op::Copy { sources, dest, .. } => Op::Copy { sources: crate::clash::newer_sources(&sources, &clashes), dest, conflict },
                    Op::Move { sources, dest, .. } => Op::Move { sources: crate::clash::newer_sources(&sources, &clashes), dest, conflict },
                    other => other,
                };
                if matches!(&op, Op::Copy { sources, .. } | Op::Move { sources, .. } if sources.is_empty()) {
                    return self.notify("Nada a fazer: o destino já tem as versões mais novas", false);
                }
                self.start(op)
            }
            Message::ToastExpired(id) => {
                if self.toast.as_ref().is_some_and(|t| t.id == id) {
                    self.toast = None;
                }
                Task::none()
            }
            Message::DirChanged(path) => {
                let panes: Vec<usize> =
                    (0..2).filter(|&p| self.panes[p].tab().path == path && self.panes[p].tab().search.is_none()).collect();
                for &p in &panes {
                    self.panes[p].tab_mut().dirty = true;
                }
                Task::batch(panes.into_iter().map(|p| self.refresh_dirty(p)).collect::<Vec<_>>())
            }
            Message::DirDirty(id) => match self.pane_of(id) {
                Some(p) => {
                    if let Some(t) = self.find_tab(id) {
                        t.retry_pending = false;
                    }
                    self.refresh_dirty(p)
                }
                None => Task::none(),
            },
            Message::Remote(target) => {
                let pane = self.active;
                let tab = self.new_tab(pane);
                let go = match target.and_then(start_dir_keep) {
                    Some((dir, file)) => {
                        let task = self.navigate(pane, dir);
                        let t = self.tab_mut();
                        t.back.clear();
                        t.focus_on_load = file.into_iter().collect();
                        task
                    }
                    None => Task::none(),
                };
                let focus = window::latest().and_then(window::gain_focus);
                Task::batch([tab, go, focus])
            }
            Message::DrivesTick => {
                Task::perform(async { tokio::task::spawn_blocking(computer::drives).await.unwrap_or_default() }, Message::DrivesPolled)
            }
            Message::DrivesPolled(drives) => {
                let ids = |v: &[Drive]| v.iter().map(|d| (d.label.clone(), d.path.clone())).collect::<Vec<_>>();
                if ids(&drives) == ids(&self.drives) {
                    return Task::none();
                }
                self.handle(Message::Places(drives))
            }
            Message::Places(drives) => {
                self.drives = drives;
                let snap = Snapshot {
                    entries: Arc::new(computer::entries(&self.places, &self.drives)),
                    complete: true,
                    elapsed: Duration::ZERO,
                    error: None,
                };
                let tabs: Vec<_> =
                    self.panes.iter().flat_map(|p| &p.tabs).filter(|t| computer::is(&t.path)).map(|t| (t.id, t.generation)).collect();
                Task::batch(tabs.into_iter().map(|(id, generation)| self.on_listed(id, generation, snap.clone())).collect::<Vec<_>>())
            }
        }
    }
}

/// Monitor menor que a janela padrão: encolhe (vale ao restaurar) e maximiza, para nada ficar fora da tela.
fn fit_monitor() -> Task<Message> {
    window::oldest().and_then(|id| {
        window::monitor_size(id).then(move |monitor| match monitor.and_then(crate::window_fit::shrunk) {
            Some(size) => window::resize(id, size).chain(window::maximize(id, true)),
            None => Task::none(),
        })
    })
}

fn frecency_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("arbor").join("frecency"))
}

fn load_frecency() -> Frecency {
    frecency_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| Frecency::from_text(&t)).unwrap_or_default()
}

/// Grava numa thread à parte (arquivo pequeno, troca atômica).
fn save_frecency(f: &Frecency) {
    let Some(file) = frecency_file() else { return };
    crate::persist::spawn(file, f.to_text());
}

/// Como [`start_dir`], mas lembrando o arquivo pedido para selecioná-lo na pasta.
fn start_dir_keep(p: PathBuf) -> Option<(PathBuf, Option<PathBuf>)> {
    if p.is_dir() {
        Some((p, None))
    } else {
        p.parent().map(|d| (d.to_path_buf(), Some(p.clone())))
    }
}

/// Nome do arquivo sem as extensões de compactado ("fotos.tar.gz" → "fotos").
fn folder_name(p: &Path) -> String {
    let name = ops::name(p);
    let lower = name.to_lowercase();
    for ext in [".tar.gz", ".tar.xz", ".tgz", ".txz", ".tar", ".zip", ".7z", ".rar", ".iso"] {
        if lower.ends_with(ext) && name.len() > ext.len() {
            return name[..name.len() - ext.len()].to_string();
        }
    }
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(name)
}

const ARCHIVE_READ_ONLY: &str = "Dentro de um compactado é só leitura: use Extrair (Ctrl+E)";

/// `sources` como membros de um mesmo compactado a extrair em `dest`; `None` se forem arquivos comuns.
fn extract_op(sources: &[PathBuf], dest: &Path) -> Option<Op> {
    let inside: Vec<_> =
        sources.iter().map(|p| archive::split(p).filter(|(_, inner)| !inner.as_os_str().is_empty())).collect::<Option<_>>()?;
    let file = inside.first()?.0.clone();
    let same = inside.iter().all(|(f, _)| *f == file);
    same.then(|| Op::Extract { archive: file, members: inside.into_iter().map(|(_, m)| m).collect(), dest: dest.to_path_buf() })
}

/// Uma pasta para cada compactado. As extrações rodam juntas e a pasta ainda não existe: sem lembrar as já escolhidas,
/// `fotos.zip` e `fotos.7z` iriam para a mesma e um sobrescreveria os arquivos do outro.
fn extract_dests(dir: &Path, archives: &[PathBuf]) -> Vec<PathBuf> {
    archives.iter().fold(Vec::with_capacity(archives.len()), |mut taken, file| {
        taken.push(ops::unique_dest_where(dir, &folder_name(file), &taken));
        taken
    })
}

/// Novo caminho na pasta do próprio item, que numa busca ou na visão plana não é a pasta da aba.
fn renamed(from: &Path, name: &str) -> PathBuf {
    from.with_file_name(name)
}

/// `arbor arquivo.txt` abre a pasta do arquivo em vez de tentar listar um arquivo.
fn start_dir(p: PathBuf) -> Option<PathBuf> {
    if p.is_dir() {
        Some(p)
    } else {
        p.parent().map(Path::to_path_buf)
    }
}

fn scan_trash() -> Task<Message> {
    Task::perform(async { tokio::task::spawn_blocking(trashbin::list).await.unwrap_or_else(|e| Err(e.to_string())) }, Message::TrashListed)
}

/// Quanto esperar pelos outros arquivos do mesmo arrasto: chegam em sequência, no mesmo instante.
const DROP_WINDOW: Duration = Duration::from_millis(120);

/// Pendrive entrou ou saiu: o Explorer percebe em segundos, sem F5.
const DRIVES_EVERY: Duration = Duration::from_secs(4);

/// Coluna que um comando "Coluna …" mostra ou oculta.
/// `Some(None)` é "nenhum"; `None` quando o comando não é de agrupar.
pub fn group_of(cmd: Cmd) -> Option<Option<GroupBy>> {
    match cmd {
        Cmd::GroupNone => Some(None),
        Cmd::GroupKind => Some(Some(GroupBy::Kind)),
        Cmd::GroupModified => Some(Some(GroupBy::Modified)),
        Cmd::GroupSize => Some(Some(GroupBy::Size)),
        _ => None,
    }
}

pub fn column_of(cmd: Cmd) -> Option<crate::columns::Col> {
    use crate::columns::Col;
    match cmd {
        Cmd::ColKind => Some(Col::Kind),
        Cmd::ColSize => Some(Col::Size),
        Cmd::ColModified => Some(Col::Modified),
        Cmd::ColCreated => Some(Col::Created),
        Cmd::ColDims => Some(Col::Dims),
        _ => None,
    }
}

fn scan_drives() -> Task<Message> {
    Task::perform(async { tokio::task::spawn_blocking(computer::drives).await.unwrap_or_default() }, Message::Places)
}

/// Uma leitura que falhou (ex.: montagem de compartilhamento): a aba deixa de "carregar" e mostra o erro.
#[cfg(target_os = "linux")]
fn fail_load(tab: &mut Tab, msg: &str) {
    tab.loading = false;
    tab.error = Some(msg.to_string());
}

/// Comprimento em caracteres do nome sem a extensão (para seleção inicial ao renomear).
/// Pastas e arquivos ocultos sem outra extensão (ex.: `.gitignore`) selecionam tudo.
pub(crate) fn rename_stem_len(name: &str, is_dir: bool) -> usize {
    if is_dir {
        return name.chars().count();
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[..dot].chars().count(),
        _ => name.chars().count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn falha_ao_montar_destrava_a_aba() {
        // Antes, a aba ficava em "lendo…" para sempre: o refresh pulava abas em carregamento.
        let mut tab = Tab::new(0, PathBuf::from(r"\\srv\share"));
        tab.loading = true;
        fail_load(&mut tab, "credenciais recusadas");
        assert!(!tab.loading);
        assert_eq!(tab.error.as_deref(), Some("credenciais recusadas"));
    }

    fn entry(name: &str) -> Entry {
        Entry::synthetic(name, false, 0)
    }

    #[test]
    fn trocar_entradas_mantem_cursor_e_nao_estoura() {
        let mut tab = Tab::new(0, PathBuf::from("/"));
        tab.edit_entries(false, |e| *e = ["a", "b", "c", "d", "e"].map(entry).to_vec().into());
        tab.cursor = 4;
        // Atualização com menos itens (um arquivo apagado): antes isso estourava o índice.
        tab.edit_entries(false, |e| *e = ["a", "e"].map(entry).to_vec().into());
        assert_eq!(tab.current().unwrap().name, "e");
        tab.edit_entries(false, |e| *e = vec![entry("a")].into());
        assert_eq!(tab.cursor, 0);
    }

    #[test]
    fn a_soma_da_barra_acompanha_a_selecao_e_o_filtro() {
        let mut tab = Tab::new(0, PathBuf::from("/"));
        let sized = |n: &str, size| Entry::synthetic(n, false, size);
        tab.edit_entries(false, |e| *e = vec![sized(".oculto", 1), sized("a", 10), sized("b", 200), sized("c", 3000)].into());
        tab.selected = ["b"].map(PathBuf::from).into();
        tab.cursor = tab.position(Path::new("b")).unwrap();
        tab.retally();
        assert_eq!(tab.tally.selected_bytes, 200);
        // o cursor em outro item não entra na soma
        tab.cursor = tab.position(Path::new("c")).unwrap();
        tab.retally();
        assert_eq!(tab.tally.selected_bytes, 200);
        // um selecionado que já não existe na pasta não conta nem trava a soma
        tab.selected = ["a", "c", "apagado"].map(PathBuf::from).into();
        tab.retally();
        assert_eq!((tab.tally.selected_bytes, tab.tally.hidden), (3010, 0));
        tab.filter = "a".into();
        tab.retally();
        assert_eq!(tab.tally.hidden, 1, "ocultos só interessam ao filtro");
    }

    #[test]
    fn localizar_devolve_a_posicao_do_primeiro_pedido() {
        let mut tab = Tab::new(0, PathBuf::from("/"));
        tab.edit_entries(false, |e| *e = ["a", "b", "c", "d"].map(entry).to_vec().into());
        let wanted = ["d", "nao-existe", "b"].map(PathBuf::from);
        let (at, found) = tab.locate(&wanted).unwrap();
        assert_eq!((at, found), (3, ["b", "d"].map(PathBuf::from).into()), "a ordem é a de quem pediu, não a da lista");
        assert!(tab.locate(&["x"].map(PathBuf::from)).is_none() && tab.locate(&[]).is_none());
    }

    #[test]
    fn abrir_pasta_grande_deixa_o_cursor_no_primeiro_item() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let _in_runtime = runtime.enter();
        let mut app = App::boot().0;
        let (id, generation) = (app.tab().id, app.tab().generation);
        app.tab_mut().path = std::env::temp_dir();
        let snap = |names: &[&str], complete| Snapshot {
            entries: names.iter().map(|n| entry(n)).collect::<Vec<_>>().into(),
            complete,
            elapsed: Duration::ZERO,
            error: None,
        };
        // o primeiro trecho vem na ordem do disco: "m" não é o primeiro da pasta
        let _ = app.on_listed(id, generation, snap(&["m", "z"], false));
        app.tab_mut().cursor = 0;
        let _ = app.on_listed(id, generation, snap(&["a", "b", "m", "z"], true));
        assert_eq!(app.tab().current().unwrap().name, "a");
        // já com a pasta lida, atualizar respeita onde a pessoa está
        app.tab_mut().cursor = 2;
        app.tab_mut().refreshing = true;
        let _ = app.on_listed(id, generation, snap(&["a", "b", "c", "m", "z"], true));
        assert_eq!(app.tab().current().unwrap().name, "m");
    }

    #[test]
    fn argumento_arquivo_abre_a_pasta_dele() {
        let dir = std::env::temp_dir();
        let file = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(start_dir(dir.clone()), Some(dir));
        assert_eq!(start_dir(file.clone()), file.parent().map(Path::to_path_buf));
    }

    #[test]
    fn dragging_out_of_an_archive_extracts_and_plain_files_still_copy() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("a.zip");
        std::fs::write(&zip, b"").unwrap();
        let out = dir.path().join("fora");
        match extract_op(&[zip.join("x.txt"), zip.join("sub/y.txt")], &out) {
            Some(Op::Extract { archive, members, dest }) => {
                assert_eq!((archive, dest), (zip.clone(), out.clone()));
                assert_eq!(members, [PathBuf::from("x.txt"), PathBuf::from("sub/y.txt")]);
            }
            other => panic!("{other:?}"),
        }
        assert!(extract_op(std::slice::from_ref(&zip), &out).is_none(), "o próprio zip é um arquivo comum");
        assert!(extract_op(&[zip.join("x.txt"), dir.path().join("b.txt")], &out).is_none());
    }

    #[test]
    fn going_to_the_folder_where_the_search_started_leaves_the_results() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let _in_runtime = runtime.enter();
        let mut app = App::boot().0;
        let pane = app.active;
        let path = std::env::temp_dir();
        app.tab_mut().path = path.clone();
        app.tab_mut().search = Some(("a.txt".into(), false));
        let _ = app.navigate(pane, path.clone());
        assert!(app.tab().search.is_none() && app.tab().path == path && app.tab().back.is_empty());
    }

    #[test]
    fn the_enter_that_ran_a_palette_command_does_not_close_its_dialog() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let _in_runtime = runtime.enter();
        let mut app = App::boot().0;
        app.overlay = Overlay::DiskUsage { dir: PathBuf::from("/qa"), nodes: None };
        let _ = app.on_key(Key::Named(Named::Enter), Modifiers::default(), None, true);
        assert!(matches!(app.overlay, Overlay::DiskUsage { .. }));
        let _ = app.on_key(Key::Named(Named::Enter), Modifiers::default(), None, false);
        assert!(matches!(app.overlay, Overlay::None), "um Enter novo ainda fecha");
    }

    #[test]
    fn files_dropped_together_become_one_operation() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let _in_runtime = runtime.enter();
        let mut app = App::boot().0;
        app.tab_mut().path = dir.path().to_path_buf();
        for p in ["/fora/a", "/fora/b"].map(PathBuf::from).into_iter().chain([dir.path().join("ja-esta-aqui")]) {
            let _ = app.handle(Message::Dropped(p));
        }
        assert!(app.jobs.is_empty(), "espera o resto do gesto");
        let _ = app.handle(Message::DropEnded);
        assert_eq!(app.jobs.len(), 1);
        match &app.jobs[0].op {
            Op::Copy { sources, .. } => assert_eq!(sources, &["/fora/a", "/fora/b"].map(PathBuf::from)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn each_archive_extracts_to_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let files = ["fotos.zip", "fotos.7z", "fotos.tar.gz", "outro.zip"].map(|n| dir.path().join(n));
        let names: Vec<_> = extract_dests(dir.path(), &files).iter().map(|p| ops::name(p)).collect();
        assert_eq!(names, ["fotos", "fotos (2)", "fotos (3)", "outro"]);
    }

    #[test]
    fn renaming_a_search_result_keeps_it_in_its_own_folder() {
        // a aba está em /qa; o item achado mora em /qa/sub
        assert_eq!(renamed(Path::new("/qa/sub/a.txt"), "b.txt"), Path::new("/qa/sub/b.txt"));
    }

    #[test]
    fn nome_da_pasta_de_extracao() {
        assert_eq!(folder_name(Path::new("/x/fotos.tar.gz")), "fotos");
        assert_eq!(folder_name(Path::new("/x/Pacote.ZIP")), "Pacote");
        assert_eq!(folder_name(Path::new("/x/notas.txt")), "notas");
    }

    #[test]
    fn filtro_fuzzy_na_aba() {
        let mut tab = Tab::new(0, PathBuf::from("/"));
        tab.edit_entries(false, |e| *e = ["Cargo.toml", "README.md", "src"].map(entry).to_vec().into());
        tab.filter = "rdm".into();
        tab.rebuild(false);
        assert_eq!(tab.view.len(), 1);
        assert_eq!(tab.current().unwrap().name, "README.md");
    }

    #[test]
    fn filtro_com_curinga_nao_reaproveita_resultado_anterior() {
        let mut tab = Tab::new(0, PathBuf::from("/"));
        tab.edit_entries(false, |e| *e = ["a", "ab.rs", "b.rs", "c.txt"].map(entry).to_vec().into());
        tab.filter = "a".into();
        tab.rebuild(false);
        tab.filter = "*.rs;c*".into();
        tab.rebuild(false);
        let mut names: Vec<_> = tab.view.iter().map(|&i| tab.entries[i].name.clone()).collect();
        names.sort();
        assert_eq!(names, ["ab.rs", "b.rs", "c.txt"]);
    }

    #[test]
    fn selecao_ao_renomear_ignora_extensao() {
        assert_eq!(rename_stem_len("relatório.pdf", false), 9);
        assert_eq!(rename_stem_len("arquivo.tar.gz", false), 11);
        assert_eq!(rename_stem_len(".gitignore", false), 10);
        assert_eq!(rename_stem_len("README", false), 6);
        assert_eq!(rename_stem_len("v1.2.3", true), 6);
    }

    #[test]
    fn altura_da_linha_segue_o_compacto_de_cada_app() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let _in_runtime = runtime.enter();
        let mut a = App::boot().0;
        let mut b = App::boot().0;
        a.compact = true;
        b.compact = false;
        assert_eq!(a.row_h(), ROW_H_COMPACT);
        assert_eq!(b.row_h(), ROW_H_NORMAL);
        a.compact = false;
        assert_eq!(a.row_h(), ROW_H_NORMAL);
    }
}
