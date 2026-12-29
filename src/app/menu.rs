//! Menus flutuantes: botão direito num item, na área vazia e na barra lateral, e os botões
//! "Classificar" e "Visualizar" da barra de comandos. Itens são `Cmd`s; `None` é um separador.

use super::{App, Message, Overlay};
use crate::commands::Cmd;
use crate::pointer;
use crate::{computer, launch};
use iced::keyboard::key::Named;
use iced::{Point, Task};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Item {
        dir: bool,
    },
    Background,
    Sidebar,
    Sort,
    View,
    New,
    /// Botão direito no cabeçalho da lista.
    Columns,
    /// Logo na barra de título: o menu do aplicativo.
    App,
    /// Botão direito na barra de título.
    Window,
    /// Submenu "Tema".
    Themes,
    /// Submenu "Copiar como".
    CopyAs,
    /// Botão direito numa aba.
    Tab,
    /// Botão direito na barra de endereço: o alvo é o degrau clicado ou a pasta aberta.
    Address,
}

pub struct Menu {
    pub kind: MenuKind,
    pub at: Point,
    pub items: Vec<Option<Cmd>>,
    /// Pasta ou item sobre o qual o menu foi aberto (fixar, abrir em nova aba).
    pub target: Option<PathBuf>,
    pub selected: Option<usize>,
    /// Submenu aberto ao lado, como no Explorer.
    pub sub: Option<Sub>,
    /// Muda a cada movimento sobre o menu: um fechamento agendado só vale se nada aconteceu depois.
    pub intent: u64,
}

pub struct Sub {
    /// Índice, no menu pai, do item que o abriu.
    pub parent: usize,
    pub items: Vec<Option<Cmd>>,
    pub selected: Option<usize>,
}

/// Tempo para o mouse cruzar os vizinhos a caminho do submenu sem que ele feche.
const SUB_GRACE: std::time::Duration = std::time::Duration::from_millis(280);

/// Comandos que abrem um submenu, e qual.
pub fn submenu_of(cmd: Cmd) -> Option<MenuKind> {
    Some(match cmd {
        Cmd::NewMenu => MenuKind::New,
        Cmd::SortMenu => MenuKind::Sort,
        Cmd::ViewMenu => MenuKind::View,
        Cmd::ThemeMenu => MenuKind::Themes,
        Cmd::CopyAsMenu => MenuKind::CopyAs,
        _ => return None,
    })
}

pub fn items(kind: MenuKind, here_virtual: bool) -> Vec<Option<Cmd>> {
    use Cmd::*;
    let v: Vec<Option<Cmd>> = match kind {
        MenuKind::Item { dir } => {
            // abrir | área de transferência e nome | compactar | caminho e atalhos | outro painel | sistema
            let mut v = vec![Some(Open)];
            if dir {
                v.push(Some(OpenInNewTab));
            }
            v.extend([
                Some(OpenDefault),
                Some(OpenWith),
                Some(RunAsAdmin),
                Some(Preview),
                Some(CompareFiles),
                Some(RotateRight),
                Some(RotateLeft),
                Some(SetWallpaper),
                None,
            ]);
            v.extend([Some(Cut), Some(Copy), Some(Rename), None, Some(Trash), Some(DeleteNow), None]);
            v.extend([Some(Compress), Some(Extract), None]);
            v.extend([Some(CopyPath), Some(CopyAsMenu), Some(OpenInEditor), Some(CreateShortcut), Some(AddToShelf)]);
            if dir {
                v.extend([Some(Pin), Some(Terminal)]);
            }
            v.extend([Some(Reveal), None, Some(CopyToOther), Some(MoveToOther), None, Some(Eject), Some(Properties)]);
            v
        }
        // Classificar e visualizar viram submenus: a lista fica curta e cada coisa tem um lugar só.
        MenuKind::Background => vec![
            Some(NewMenu),
            None,
            Some(Paste),
            Some(Undo),
            None,
            Some(SelectAll),
            Some(InvertSelection),
            Some(SelectMask),
            None,
            Some(SortMenu),
            Some(ViewMenu),
            Some(Refresh),
            None,
            Some(Terminal),
            Some(OpenInEditor),
            Some(CopyAsMenu),
            Some(Pin),
            Some(MapDrive),
            None,
            Some(Settings),
        ],
        MenuKind::Sidebar => vec![Some(OpenInNewTab), Some(Pin)],
        MenuKind::Tab => vec![
            Some(DuplicateTab),
            Some(LockTab),
            None,
            Some(CloseTab),
            Some(CloseOtherTabs),
            Some(CloseTabsLeft),
            Some(CloseTabsRight),
            None,
            Some(ReopenTab),
        ],
        // copiar e editar o endereço primeiro, como no Explorer; depois o que se faz com a pasta
        MenuKind::Address => vec![
            Some(CopyAddress),
            Some(GoTo),
            None,
            Some(OpenInNewTab),
            Some(Terminal),
            Some(OpenInEditor),
            Some(Pin),
            None,
            Some(Properties),
        ],
        MenuKind::New => vec![Some(NewFolder), Some(NewTextFile), Some(NewZip)],
        MenuKind::Sort => vec![
            Some(SortName),
            Some(SortSize),
            Some(SortModified),
            Some(SortKind),
            None,
            Some(GroupNone),
            Some(GroupKind),
            Some(GroupModified),
            Some(GroupSize),
        ],
        MenuKind::View => vec![
            Some(ToggleGrid),
            Some(ZoomIn),
            Some(ZoomOut),
            None,
            Some(ToggleHidden),
            Some(ToggleExtensions),
            None,
            Some(ColKind),
            Some(ColSize),
            Some(ColModified),
            Some(ColCreated),
            Some(ColDims),
            None,
            Some(Details),
            Some(ToggleDual),
            Some(VerticalTabs),
            Some(SidebarAutoHide),
            None,
            Some(ToggleTheme),
        ],
        MenuKind::Themes => {
            let mut v: Vec<Option<Cmd>> = Vec::new();
            for (i, p) in crate::palettes::ALL.iter().enumerate() {
                if i > 0 && crate::palettes::ALL[i - 1].family() != p.family() {
                    v.push(None);
                }
                v.push(Some(p.cmd()));
            }
            v
        }
        // o que o menu de sistema do Windows oferece, mais o essencial do arbor
        MenuKind::Window => {
            vec![Some(WindowMaximize), Some(WindowMinimize), None, Some(NewTab), Some(Settings), None, Some(WindowClose)]
        }
        // abrir | aparência da janela | ajuda | configurações por último, como no "…" do Explorer
        MenuKind::App => vec![
            Some(NewTab),
            Some(NewWindow),
            None,
            Some(ThemeMenu),
            Some(VerticalTabs),
            Some(SidebarAutoHide),
            Some(ToggleDual),
            None,
            Some(Palette),
            Some(ShortcutList),
            Some(CheckUpdates),
            None,
            Some(Settings),
        ],
        MenuKind::CopyAs => {
            vec![
                Some(CopyPath),
                Some(CopyName),
                Some(CopyStem),
                None,
                Some(CopyQuoted),
                Some(CopyDir),
                Some(CopyRelative),
                Some(CopyUrl),
                None,
                Some(CopyListing),
            ]
        }
        MenuKind::Columns => vec![Some(ColKind), Some(ColSize), Some(ColModified), Some(ColCreated), Some(ColDims)],
    };
    // Em "Este Computador" não há pasta real para fixar, colar ou abrir terminal.
    let hide = |c: &Cmd| {
        // Mapear unidade é do Windows e, como no Explorer, aparece em "Este Computador".
        (*c == Cmd::MapDrive && (!cfg!(windows) || !here_virtual))
            || (*c == Cmd::RunAsAdmin && !cfg!(windows))
            || here_virtual && kind == MenuKind::Address && !matches!(c, Cmd::GoTo | Cmd::OpenInNewTab)
            || here_virtual
                && matches!(kind, MenuKind::Background)
                && matches!(c, Cmd::Pin | Cmd::Terminal | Cmd::CopyPath | Cmd::CopyAsMenu | Cmd::OpenInEditor)
    };
    let mut out: Vec<Option<Cmd>> = Vec::new();
    for c in v.into_iter().filter(|c| !c.as_ref().is_some_and(hide)) {
        // Sem separador no começo, no fim ou repetido depois de esconder itens.
        if c.is_none() && out.last().is_none_or(Option::is_none) {
            continue;
        }
        out.push(c);
    }
    if out.last() == Some(&None) {
        out.pop();
    }
    out
}

impl App {
    /// Comandos que não fariam nada agora aparecem apagados, como no Explorer.
    /// Itens liga/desliga do menu que estão ligados (mostram ✓).
    pub fn checked(&self, cmd: Cmd) -> bool {
        if let Some(p) = crate::palettes::Palette::of_cmd(cmd) {
            return self.palette == p;
        }
        if cmd == Cmd::VerticalTabs {
            return self.vertical_tabs;
        }
        if cmd == Cmd::ToggleDual {
            return self.dual;
        }
        if cmd == Cmd::SidebarAutoHide {
            return self.sidebar_hide;
        }
        if let Some(by) = super::group_of(cmd) {
            return self.tab().group == by;
        }
        super::column_of(cmd).is_some_and(|c| self.columns.shown(c))
    }

    pub fn enabled(&self, cmd: Cmd) -> bool {
        let here = computer::is_virtual(&self.tab().path);
        let in_trash = crate::trashbin::is(&self.tab().path);
        let has_target = self.tab().current().is_some();
        if self.in_archive().is_some() {
            match cmd {
                Cmd::Extract => return true,
                cmd if cmd.writes_here() => return false,
                _ => {}
            }
        }
        match cmd {
            // A área do sistema pode ter arquivos de outro app; lê-la a cada quadro custaria caro.
            Cmd::Paste => !here,
            Cmd::MapDrive => cfg!(windows),
            Cmd::CopyAddress => !here,
            Cmd::CopyRelative => self.tab().git.is_some(),
            Cmd::OpenRemote => self.tab().git.as_ref().is_some_and(|g| g.remote.is_some()),
            Cmd::Undo => !self.undo.is_empty(),
            Cmd::Restore | Cmd::Purge => in_trash && has_target,
            Cmd::Eject => self.tab().current().is_some_and(|e| self.drives.iter().any(|d| d.path == e.path && d.removable())),
            Cmd::DeleteNow => has_target && (!here || in_trash),
            Cmd::Copy | Cmd::CopyToOther | Cmd::Open | Cmd::OpenDefault | Cmd::OpenWith | Cmd::Preview if in_trash => false,
            Cmd::Cut | Cmd::Rename | Cmd::Trash | Cmd::MoveToOther => has_target && !here,
            Cmd::NewFolder | Cmd::NewTextFile | Cmd::NewZip => !here,
            Cmd::CreateShortcut => has_target && !here,
            Cmd::Compress => has_target && !here && !in_trash,
            Cmd::Extract => !in_trash && self.tab().targets().iter().any(|p| arbor_core::archive::is_archive(p) && p.is_file()),
            Cmd::CompareFiles => !in_trash && self.compare_pair().is_some(),
            Cmd::RotateRight | Cmd::RotateLeft => {
                !in_trash && self.tab().current().is_some_and(|e| !e.is_dir && crate::image_actions::is_rotatable(&e.path))
            }
            Cmd::SetWallpaper => !in_trash && self.tab().current().is_some_and(|e| !e.is_dir && crate::image_actions::is_image(&e.path)),
            Cmd::RunAsAdmin => cfg!(windows) && self.tab().current().is_some_and(|e| launch::elevatable(&e.path)),
            Cmd::Copy | Cmd::CopyToOther | Cmd::Open | Cmd::OpenDefault | Cmd::Preview => has_target,
            Cmd::OpenWith => self.tab().current().is_some_and(|e| !e.is_dir && !computer::is_virtual(&e.path)),
            _ => true,
        }
    }

    pub(super) fn open_menu(&mut self, kind: MenuKind, target: Option<PathBuf>) -> Task<Message> {
        // na barra de endereço o que conta é o degrau clicado, não a pasta aberta
        let here = match (&target, kind) {
            (Some(t), MenuKind::Address) => computer::is_virtual(t),
            _ => computer::is_virtual(&self.tab().path),
        };
        let items = if crate::trashbin::is(&self.tab().path) {
            match kind {
                MenuKind::Address => items(kind, true),
                MenuKind::Item { .. } => vec![Some(Cmd::Restore), Some(Cmd::Purge), None, Some(Cmd::Properties)],
                MenuKind::Background => vec![Some(Cmd::EmptyTrash), Some(Cmd::Refresh), Some(Cmd::SelectAll)],
                k => items(k, here),
            }
        } else {
            items(kind, here)
        };
        let items = items
            .into_iter()
            .filter(|c| {
                !matches!(c, Some(Cmd::Eject | Cmd::Extract | Cmd::CompareFiles | Cmd::RotateRight | Cmd::RotateLeft | Cmd::SetWallpaper))
                    || c.is_some_and(|c| self.enabled(c))
            })
            .collect();
        self.overlay = Overlay::Menu(Menu { kind, at: pointer::get(), items, target, selected: None, sub: None, intent: 0 });
        Task::none()
    }

    /// Abre o submenu do item `index` (ou fecha o aberto, se o item não tiver um).
    fn show_submenu(&mut self, index: usize) {
        let here = computer::is_virtual(&self.tab().path);
        let Overlay::Menu(m) = &self.overlay else { return };
        let kind = m.items.get(index).copied().flatten().filter(|c| self.enabled(*c)).and_then(submenu_of);
        let sub = kind.map(|k| Sub { parent: index, items: items(k, here), selected: None });
        if let Overlay::Menu(m) = &mut self.overlay {
            m.sub = sub;
        }
    }

    /// O mouse passou sobre o item `i` do menu.
    pub(super) fn menu_hover(&mut self, i: usize) -> Task<Message> {
        let Overlay::Menu(m) = &mut self.overlay else { return Task::none() };
        m.selected = Some(i);
        m.intent += 1;
        match &m.sub {
            // nada aberto: o submenu abre na hora
            None => self.show_submenu(i),
            Some(sub) if sub.parent == i => {}
            // outro submenu aberto: espera, porque o mouse pode só estar a caminho dele
            Some(_) => {
                let intent = m.intent;
                // o relógio nasce dentro do futuro, já no executor
                return Task::perform(async { tokio::time::sleep(SUB_GRACE).await }, move |()| Message::MenuIntent(intent));
            }
        }
        Task::none()
    }

    /// O mouse entrou no submenu: cancela o fechamento e mantém o item pai aceso.
    pub(super) fn submenu_hover(&mut self, i: usize) -> Task<Message> {
        if let Overlay::Menu(m) = &mut self.overlay {
            m.intent += 1;
            if let Some(sub) = &mut m.sub {
                sub.selected = Some(i);
                m.selected = Some(sub.parent);
            }
        }
        Task::none()
    }

    /// Passou o tempo de tolerância e o mouse continua em outro item.
    pub(super) fn menu_intent(&mut self, intent: u64) -> Task<Message> {
        let Overlay::Menu(m) = &self.overlay else { return Task::none() };
        if let (true, Some(i)) = (m.intent == intent, m.selected) {
            self.show_submenu(i);
        }
        Task::none()
    }

    pub(super) fn run_from_menu(&mut self, cmd: Cmd) -> Task<Message> {
        // clicar num item com submenu só o abre: o menu continua onde está
        if submenu_of(cmd).is_some() {
            if let Overlay::Menu(m) = &self.overlay {
                if let Some(i) = m.items.iter().position(|c| *c == Some(cmd)) {
                    self.show_submenu(i);
                    return Task::none();
                }
            }
        }
        let target = match std::mem::replace(&mut self.overlay, Overlay::None) {
            Overlay::Menu(m) => m.target,
            _ => None,
        };
        if !self.enabled(cmd) {
            return Task::none();
        }
        self.menu_target = target;
        let task = self.run(cmd);
        self.menu_target = None;
        task
    }

    /// Onde o item sob o cursor está na janela.
    fn cursor_point(&self) -> Point {
        let tab = self.tab();
        // a lista vai até o fim da janela; só o mini player pode ficar embaixo dela
        let dock = if self.playing.as_ref().is_some_and(|p| p.docked) { crate::view::DOCK_H } else { 0.0 };
        let top = self.window.height - dock - tab.viewport_h;
        let pane = if self.dual && self.active == 1 { self.list_width() + 1.0 } else { 0.0 };
        let left = self.side_total() + pane;
        let (x, y, h) = if tab.grid {
            let cols = self.grid_cols();
            ((tab.cursor % cols) as f32 * self.cell_w() + 40.0, (tab.cursor / cols) as f32 * self.cell_h(), self.cell_h())
        } else {
            let row_h = self.row_h();
            (64.0, tab.row_of(tab.cursor) as f32 * row_h, row_h)
        };
        // item rolado para fora da vista: o menu abre na beirada mais próxima dele
        let y = (y - tab.scroll_y + h * 0.6).clamp(0.0, tab.viewport_h.max(0.0));
        Point::new(left + x, top + y)
    }

    /// Tecla Menu ou Shift+F10: menu do item sob o cursor (ou da pasta, se estiver vazia).
    pub(super) fn keyboard_menu(&mut self) -> Task<Message> {
        let at = self.cursor_point();
        match self.tab().current().map(|e| (e.is_dir, e.path.clone())) {
            Some((dir, path)) => {
                let task = self.open_menu(MenuKind::Item { dir }, Some(path));
                // o mouse pode estar em qualquer canto: pelo teclado o menu sai do item
                if let Overlay::Menu(m) = &mut self.overlay {
                    m.at = at;
                }
                task
            }
            None => {
                let path = self.tab().path.clone();
                self.open_menu(MenuKind::Background, Some(path))
            }
        }
    }

    /// Setas e Enter navegam no menu aberto; → entra no submenu, ← e Esc voltam; Esc no menu fecha.
    pub(super) fn menu_key(&mut self, named: Option<Named>) -> Task<Message> {
        let Overlay::Menu(m) = &self.overlay else { return Task::none() };
        // o teclado está no submenu quando algo nele está marcado
        let inside = m.sub.as_ref().is_some_and(|s| s.selected.is_some());
        let (list, selected) = match &m.sub {
            Some(sub) if inside => (&sub.items, sub.selected),
            _ => (&m.items, m.selected),
        };
        let enabled: Vec<bool> = list.iter().map(|c| c.is_some_and(|c| self.enabled(c))).collect();
        let current = selected.and_then(|i| list.get(i).copied().flatten());
        let n = enabled.len();
        let step = |from: Option<usize>, down: bool| -> Option<usize> {
            let mut i = from.unwrap_or(if down { n - 1 } else { 0 });
            for _ in 0..n {
                i = if down { (i + 1) % n } else { (i + n - 1) % n };
                if enabled[i] {
                    return Some(i);
                }
            }
            None
        };
        let moved = match named {
            Some(Named::ArrowDown) => Some(step(selected, true)),
            Some(Named::ArrowUp) => Some(step(selected, false)),
            _ => None,
        };
        let enter_sub = matches!(named, Some(Named::ArrowRight | Named::Enter)) && !inside && current.and_then(submenu_of).is_some();
        if let (true, Some(i)) = (enter_sub, selected) {
            self.show_submenu(i);
            if let Overlay::Menu(Menu { sub: Some(sub), .. }) = &mut self.overlay {
                sub.selected = sub.items.iter().position(Option::is_some);
            }
            return Task::none();
        }
        if named == Some(Named::Enter) {
            return current.map_or_else(Task::none, |cmd| self.run_from_menu(cmd));
        }
        let Overlay::Menu(m) = &mut self.overlay else { return Task::none() };
        m.intent += 1;
        match (named, moved) {
            (_, Some(next)) => match &mut m.sub {
                Some(sub) if inside => sub.selected = next,
                _ => {
                    m.selected = next;
                    m.sub = None;
                }
            },
            (Some(Named::Escape | Named::ArrowLeft), _) if m.sub.is_some() => m.sub = None,
            (Some(Named::Escape), _) => self.overlay = Overlay::None,
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_de_arquivo_nao_oferece_fixar_nem_nova_aba() {
        let file = items(MenuKind::Item { dir: false }, false);
        assert!(!file.contains(&Some(Cmd::Pin)) && !file.contains(&Some(Cmd::OpenInNewTab)));
        let dir = items(MenuKind::Item { dir: true }, false);
        assert!(dir.contains(&Some(Cmd::Pin)) && dir.contains(&Some(Cmd::OpenInNewTab)));
    }

    #[test]
    fn este_computador_esconde_acoes_de_pasta_real() {
        let bg = items(MenuKind::Background, true);
        assert!(!bg.contains(&Some(Cmd::Pin)) && !bg.contains(&Some(Cmd::Terminal)));
        assert!(items(MenuKind::Background, false).contains(&Some(Cmd::Pin)));
        assert_ne!(bg.last(), Some(&None), "sem separador sobrando no fim");
    }

    #[test]
    fn menu_da_area_vazia_agrupa_em_submenus_sem_repetir_comandos() {
        let bg = items(MenuKind::Background, false);
        assert!(bg.contains(&Some(Cmd::SortMenu)) && bg.contains(&Some(Cmd::ViewMenu)) && bg.contains(&Some(Cmd::NewMenu)));
        assert!(!bg.contains(&Some(Cmd::SortName)) && !bg.contains(&Some(Cmd::ToggleGrid)), "ficam nos submenus");
        assert!(bg.len() <= 20, "menu curto: {}", bg.len());
        for kind in [
            MenuKind::Background,
            MenuKind::Address,
            MenuKind::View,
            MenuKind::Sort,
            MenuKind::Item { dir: true },
            MenuKind::Item { dir: false },
        ] {
            let v = items(kind, false);
            let cmds: Vec<_> = v.iter().flatten().collect();
            let repeated = cmds.iter().enumerate().any(|(i, c)| cmds[..i].contains(c));
            assert!(!repeated, "comando repetido em {kind:?}");
            assert!(v.first() != Some(&None) && v.last() != Some(&None), "separador na ponta de {kind:?}");
            assert!(!v.windows(2).any(|w| w == [None, None]), "separador duplo em {kind:?}");
        }
    }

    #[test]
    fn menu_do_endereco_copia_o_endereco_e_some_com_acoes_de_pasta_real_em_local_virtual() {
        let real = items(MenuKind::Address, false);
        assert_eq!(real.first(), Some(&Some(Cmd::CopyAddress)), "copiar o endereço vem primeiro");
        assert!(real.contains(&Some(Cmd::GoTo)) && real.contains(&Some(Cmd::Terminal)) && real.contains(&Some(Cmd::Properties)));
        let virt = items(MenuKind::Address, true);
        assert_eq!(virt, vec![Some(Cmd::GoTo), None, Some(Cmd::OpenInNewTab)]);
    }

    #[test]
    fn menu_de_item_leva_compactar_e_abrir_fora_do_windows_nao_oferece_admin() {
        let file = items(MenuKind::Item { dir: false }, false);
        assert!(file.contains(&Some(Cmd::Compress)) && file.contains(&Some(Cmd::Extract)));
        assert_eq!(file.contains(&Some(Cmd::RunAsAdmin)), cfg!(windows));
    }
}

#[cfg(test)]
mod submenu_tests {
    use super::*;

    #[test]
    fn every_submenu_command_opens_a_list_with_items() {
        for cmd in [Cmd::NewMenu, Cmd::SortMenu, Cmd::ViewMenu, Cmd::ThemeMenu, Cmd::CopyAsMenu] {
            let kind = submenu_of(cmd).expect("tem submenu");
            assert!(items(kind, false).iter().any(Option::is_some), "{cmd:?}");
        }
        assert!(submenu_of(Cmd::Copy).is_none());
    }
}
