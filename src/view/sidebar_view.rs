//! Barra lateral no jeito do painel de navegação do Explorer: Início, locais e fixados, Este Computador
//! com os discos dentro (e o quanto estão cheios) e a Lixeira. Toda pasta se expande pela seta.

use super::place_icon;
use crate::app::{App, Message};
use crate::computer::{self, Drive};
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use arbor_core::human_size;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, progress_bar, row, scrollable, space, text, Column};
use iced::{Alignment, Color, Element, Fill, Padding, Theme};
use std::path::{Path, PathBuf};

const INDENT: f32 = 14.0;
/// Limite de profundidade desenhada: protege contra laços de links simbólicos abertos à mão.
const MAX_DEPTH: usize = 24;

/// `detail` vai abaixo do nome, dentro do botão: seleção e hover cobrem o item inteiro.
fn node<'a>(
    app: &'a App,
    label: String,
    path: &Path,
    ic: Icon,
    color: Color,
    depth: usize,
    detail: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let active = app.tab().path == path;
    let open = app.tree.open.contains(path);
    // Este Computador é virtual mas abre: dentro dele ficam os discos
    let chevron: Element<_> = if computer::is_virtual(path) && !computer::is(path) {
        space().width(16).into()
    } else {
        button(icon(if open { Icon::Down } else { Icon::Right }, 12.0, theme::now().ink3))
            .padding(2)
            .on_press(Message::TreeToggle(path.to_path_buf()))
            .style(theme::ghost)
            .into()
    };
    let head =
        row![icon(ic, 16.0, color), text(label).size(theme::TEXT_BODY).wrapping(Wrapping::None)].spacing(10).align_y(Alignment::Center);
    let content: Element<_> = match detail {
        Some(d) => column![head, container(d).padding(Padding::new(0.0).left(26.0))].spacing(4).into(),
        None => head.into(),
    };
    let b = button(content)
        .on_press(Message::Navigate(path.to_path_buf()))
        .width(Fill)
        .padding([7, 8])
        .style(move |t: &Theme, s| theme::place(t, s, active));
    let mark = container(space().width(3).height(16)).style(move |t: &Theme| container::Style {
        background: active.then(|| theme::tokens(t).accent.into()),
        border: iced::border::rounded(2),
        ..Default::default()
    });
    let line = row![mark, space().width(depth as f32 * INDENT), chevron, b].spacing(2).align_y(Alignment::Center);
    let p = path.to_path_buf();
    let area = mouse_area(line).on_right_press(Message::SidebarMenu(p.clone()));
    if app.dragging().is_some() {
        area.on_enter(Message::DragOver(Some(p.clone()))).on_exit(Message::DragLeave { from: p, back: None }).into()
    } else {
        area.into()
    }
}

/// Busca salva: um clique refaz a consulta numa aba nova; o "×" a tira da lista.
fn saved_search(i: usize, s: &crate::saved_searches::Saved) -> Element<'_, Message> {
    let content = row![icon(Icon::Search, 16.0, theme::now().hues.iris), text(&s.name).size(theme::TEXT_BODY).wrapping(Wrapping::None)]
        .spacing(10)
        .align_y(Alignment::Center);
    let open =
        button(content).on_press(Message::OpenSearch(i)).width(Fill).padding([7, 8]).style(|t: &Theme, st| theme::place(t, st, false));
    let remove = button(icon(Icon::WinClose, 12.0, theme::now().ink3)).padding(4).on_press(Message::RemoveSearch(i)).style(theme::ghost);
    row![space().width(3), space().width(18), open, remove].spacing(2).align_y(Alignment::Center).into()
}

/// Área que aparece durante um arrasto: soltar pastas aqui as fixa.
fn pin_drop<'a>(hot: bool) -> Element<'a, Message> {
    let content = row![icon(Icon::Pin, 14.0, theme::now().hues.ice), text(tr("Solte para fixar")).size(theme::TEXT_SM)]
        .spacing(10)
        .align_y(Alignment::Center);
    let zone = container(content).width(Fill).padding([7, 10]).style(move |t: &Theme| theme::drop_zone(t, hot));
    let p = crate::pins::drop_target();
    mouse_area(zone).on_enter(Message::DragOver(Some(p.clone()))).on_exit(Message::DragLeave { from: p, back: None }).into()
}

/// O nó e, se aberto, suas subpastas (recursivo).
fn branch<'a>(
    col: Column<'a, Message>,
    app: &'a App,
    label: String,
    path: &'a PathBuf,
    ic: Icon,
    color: Color,
    depth: usize,
) -> Column<'a, Message> {
    subtree(col.push(node(app, label, path, ic, color, depth, None)), app, path, depth)
}

/// Subpastas de um nó aberto, abaixo dele.
fn subtree<'a>(mut col: Column<'a, Message>, app: &'a App, path: &'a PathBuf, depth: usize) -> Column<'a, Message> {
    if depth >= MAX_DEPTH || !app.tree.open.contains(path) {
        return col;
    }
    match app.tree.children.get(path) {
        None => col.push(
            container(text("…").size(theme::TEXT_SM).style(theme::ink3)).padding(Padding::new(2.0).left((depth + 2) as f32 * INDENT)),
        ),
        Some(children) => {
            for child in children {
                let name = child.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                col = branch(col, app, name, child, Icon::Folder, theme::now().hues.ice, depth + 1);
            }
            col
        }
    }
}

/// Disco dentro de Este Computador: nome e, quando o volume responde, a barra de uso.
fn drive<'a>(col: Column<'a, Message>, app: &'a App, d: &'a Drive) -> Column<'a, Message> {
    let (ic, color) = super::drive_look(d.media);
    let usage = d.space.filter(|(_, t)| *t > 0).map(|(free, total)| usage(app, free, total));
    subtree(col.push(node(app, tr(&d.label).to_string(), &d.path, ic, color, 1, usage)), app, &d.path, 1)
}

/// Barra de uso e espaço livre de um disco.
fn usage<'a>(app: &App, free: u64, total: u64) -> Element<'a, Message> {
    let used = 1.0 - free as f32 / total as f32;
    let full = used > 0.9;
    // barra estreita: o total sai para a linha caber inteira
    let space_left = if app.open_side_w() < crate::app::SIDEBAR_W {
        tr("{} livres").replace("{}", &human_size(free))
    } else {
        computer::free_text(free, total)
    };
    column![
        progress_bar(0.0..=1.0, used).length(Fill).girth(3).style(if full { theme::progress_full } else { theme::progress }),
        text(space_left).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None),
    ]
    .spacing(3)
    .into()
}

fn rule<'a>() -> Element<'a, Message> {
    container(super::separator()).padding([6, 10]).into()
}

/// Cabeçalho clicável que recolhe ou expande um grupo da barra lateral.
pub(super) fn group_header<'a>(app: &'a App, group: crate::app::SidebarGroup, count: Option<usize>) -> Element<'a, Message> {
    let collapsed = app.sidebar.is_collapsed(group);
    let chev = icon(if collapsed { Icon::Right } else { Icon::Down }, 10.0, theme::now().ink3);
    let label = text(tr(group.label())).font(theme::UI_BOLD).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None);
    let mut r = row![chev, label].spacing(6).align_y(Alignment::Center);
    if let Some(n) = count.filter(|&n| n > 0 && collapsed) {
        r = r.push(space().width(Fill)).push(text(n.to_string()).size(theme::TEXT_XS).style(theme::ink3));
    }
    button(r).on_press(Message::SidebarToggle(group)).width(Fill).padding([5, 8]).style(theme::ghost).into()
}

/// Locais, fixados, buscas salvas, Este Computador e Lixeira, todos recolhíveis.
pub fn tree(app: &App) -> Column<'_, Message> {
    use crate::app::SidebarGroup;
    let mut col = Column::new().spacing(1);

    // Acesso rápido / Favoritos
    let places_count = 1 + app.places.len();
    col = col.push(group_header(app, SidebarGroup::Places, Some(places_count)));
    if !app.sidebar.is_collapsed(SidebarGroup::Places) {
        col = col.push(node(app, tr(crate::home::TITLE).into(), &app.home, Icon::Home, theme::now().hues.ice, 0, None));
        for (label, path) in &app.places {
            let (ic, color) = place_icon(label);
            col = branch(col, app, tr(label).to_string(), path, ic, color, 0);
        }
    }

    // Fixados (aparece quando há itens fixados ou durante arrasto)
    let dragging = app.dragging().is_some();
    if !app.pins.is_empty() || dragging {
        col = col.push(rule()).push(group_header(app, SidebarGroup::Pins, Some(app.pins.len())));
        if !app.sidebar.is_collapsed(SidebarGroup::Pins) || dragging {
            for path in &app.pins {
                let label = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
                col = branch(col, app, label, path, Icon::Pin, theme::now().hues.ice, 0);
            }
            if let Some((_, _, over)) = app.dragging() {
                col = col.push(pin_drop(over.is_some_and(crate::pins::is_drop)));
            }
        }
    }

    // Buscas salvas
    if !app.searches.is_empty() {
        col = col.push(rule()).push(group_header(app, SidebarGroup::Searches, Some(app.searches.len())));
        if !app.sidebar.is_collapsed(SidebarGroup::Searches) {
            for (i, s) in app.searches.iter().enumerate() {
                col = col.push(saved_search(i, s));
            }
        }
    }

    // Este Computador / Locais (drives)
    col = col.push(rule()).push(group_header(app, SidebarGroup::Computer, Some(app.drives.len())));
    if !app.sidebar.is_collapsed(SidebarGroup::Computer) {
        col = col.push(node(app, tr(computer::TITLE).into(), &app.computer, Icon::Computer, theme::now().hues.ice, 0, None));
        if app.tree.open.contains(&app.computer) {
            for d in &app.drives {
                col = drive(col, app, d);
            }
        }
    }

    // Rede e sistema (Rede + Lixeira)
    let sys_count = 1 + usize::from(crate::trashbin::SUPPORTED);
    col = col.push(rule()).push(group_header(app, SidebarGroup::System, Some(sys_count)));
    if !app.sidebar.is_collapsed(SidebarGroup::System) {
        col = col.push(node(app, tr(crate::discovery::TITLE).into(), &app.network, Icon::Network, theme::now().hues.iris, 0, None));
        if crate::trashbin::SUPPORTED {
            col = col.push(node(app, tr(crate::trashbin::TITLE).into(), &app.trash, Icon::Trash, theme::now().hues.steel, 0, None));
        }
    }
    col
}

pub fn sidebar(app: &App) -> Element<'_, Message> {
    let content = scrollable(tree(app)).direction(theme::side_scrollbar()).height(Fill).style(theme::side_scrollbar_style);
    container(content).padding([10, 6]).width(app.open_side_w()).height(Fill).style(|t| theme::glass(t, false)).into()
}
