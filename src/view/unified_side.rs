//! Barra lateral unificada das abas verticais (como no Firefox): abas em cima e locais embaixo, numa
//! coluna só. Com "ocultar automaticamente" ela vira uma faixa de ícones e abre por cima ao passar o mouse.

use super::{chrome_view, place_icon, sidebar_view};
use crate::app::{App, Message, RAIL_W};
use crate::commands::Cmd;
use crate::computer;
use crate::theme::{self, icon, Icon};
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, tooltip, Column};
use iced::{Alignment, Color, Element, Fill, Length, Shadow, Theme, Vector};
use std::path::Path;

fn toggle(app: &App, full: bool) -> Element<'_, Message> {
    let on = app.sidebar_hide;
    let color = if on { theme::tokens(&super::theme(app)).accent } else { theme::now().ink2 };
    let b = button(container(icon(Icon::Sidebar, 15.0, color)).center(Fill))
        .width(if full { Length::Fixed(32.0) } else { Fill })
        .height(30)
        .on_press(Message::Run(Cmd::SidebarAutoHide))
        .style(theme::ghost);
    let tip = if on { "Fixar barra lateral" } else { "Ocultar barra lateral automaticamente" };
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Right).padding(8).style(theme::tooltip).into()
}

fn rail_place<'a>(app: &'a App, label: &str, path: &Path, ic: Icon, color: Color) -> Element<'a, Message> {
    let active = app.tab().path == path;
    let b = button(container(icon(ic, 16.0, color)).center_x(Fill))
        .width(Fill)
        .padding([7, 0])
        .on_press(Message::Navigate(path.to_path_buf()))
        .style(move |t: &Theme, s| theme::place(t, s, active));
    tooltip(b, text(crate::i18n::tr(label).to_owned()).size(theme::TEXT_SM), tooltip::Position::Right)
        .padding(8)
        .style(theme::tooltip)
        .into()
}

fn rail_places(app: &App) -> Column<'_, Message> {
    let hues = theme::now().hues;
    let mut col = Column::new().spacing(1).push(rail_place(app, crate::home::TITLE, &app.home, Icon::Home, hues.ice));
    for (label, path) in &app.places {
        let (ic, color) = place_icon(label);
        col = col.push(rail_place(app, label, path, ic, color));
    }
    col = col.push(rail_place(app, computer::TITLE, &app.computer, Icon::Computer, hues.ice));
    if crate::trashbin::SUPPORTED {
        col = col.push(rail_place(app, crate::trashbin::TITLE, &app.trash, Icon::Trash, hues.steel));
    }
    col
}

/// Coluna completa: cabeçalho com o botão de ocultar, abas recolhíveis e a árvore de grupos recolhíveis.
fn full(app: &App) -> Element<'_, Message> {
    use crate::app::SidebarGroup;
    let tabs_count = app.panes[app.active].tabs.len();
    let head = row![sidebar_view::group_header(app, SidebarGroup::Tabs, Some(tabs_count)), toggle(app, true)].align_y(Alignment::Center);
    let mut content = Column::new().spacing(4).push(head);
    if !app.sidebar.is_collapsed(SidebarGroup::Tabs) {
        content = content.push(chrome_view::tab_rows(app, true)).push(chrome_view::new_tab_button(app, true));
    }
    content = content.push(container(super::separator()).padding([6, 10])).push(sidebar_view::tree(app));
    container(scrollable(content).direction(theme::side_scrollbar()).height(Fill).style(theme::side_scrollbar_style))
        .padding([10, 6])
        .width(app.open_side_w())
        .height(Fill)
        .into()
}

fn rail(app: &App) -> Element<'_, Message> {
    let content = column![
        toggle(app, false),
        chrome_view::tab_rows(app, false),
        chrome_view::new_tab_button(app, false),
        container(super::separator()).padding([6, 8]),
        rail_places(app),
    ]
    .spacing(4);
    container(scrollable(content).direction(theme::side_scrollbar()).height(Fill).style(theme::side_scrollbar_style))
        .padding([10, 6])
        .width(RAIL_W)
        .height(Fill)
        .into()
}

/// A barra que ocupa lugar no layout: inteira, ou a faixa de ícones (que abre ao entrar o mouse).
pub fn slot(app: &App) -> Element<'_, Message> {
    let glass = |e| container(e).height(Fill).style(|t| theme::glass(t, false));
    if !app.sidebar_hide {
        return glass(full(app)).into();
    }
    let r = glass(rail(app));
    if app.sidebar_hover {
        return r.into();
    }
    mouse_area(r).on_enter(Message::SidebarHover(true)).into()
}

/// Versão aberta por cima do conteúdo; some quando o mouse sai. Cresce a partir da própria faixa, com o
/// mesmo fundo dela (vidro sobre o fundo da janela), para parecer a barra se alargando e não outro painel.
pub fn flyout(app: &App) -> Option<Element<'_, Message>> {
    let open = app.motion.sidebar(std::time::Instant::now());
    if !app.sidebar_hide || !(app.sidebar_hover || open > 0.0) {
        return None;
    }
    let full_w = app.open_side_w();
    let w = RAIL_W + (full_w - RAIL_W).max(0.0) * open;
    let panel = container(full(app)).width(Fill).height(Fill).style(|t| theme::glass(t, false));
    // conteúdo já na largura final (sem refluxo), cortado na largura atual
    let body = super::chrome_view::reveal(panel, w / full_w.max(1.0), full_w, true);
    let shade = 0.35 * open;
    let card = container(body).width(w).height(Fill).clip(true).style(move |t: &Theme| container::Style {
        background: Some(theme::tokens(t).void.into()),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, shade), offset: Vector::new(4.0 * open, 0.0), blur_radius: 14.0 * open },
        ..Default::default()
    });
    // só a parte visível recebe o mouse; enquanto fecha, sair já não reabre
    Some(mouse_area(card).on_exit(Message::SidebarHover(false)).into())
}
