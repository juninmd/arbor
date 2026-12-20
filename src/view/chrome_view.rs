//! Moldura da janela: barra de título própria com as abas (estilo Explorer do Windows 11), abas
//! verticais, bordas de redimensionar e o cartão de avisos que substituiu a doca de baixo.

use super::{kbd, shorten};
use crate::app::{App, MenuKind, Message, Pane, WindowAction};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::mouse::Interaction;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, row, scrollable, space, text, tooltip, Column, Row};
use iced::window::Direction;
use iced::{Alignment, Element, Fill, Length, Padding, Theme};
use std::time::Instant;

/// Faz o item crescer até o tamanho inteiro: `frac` de 0 a 1 revela o conteúdo sem refluxo dele.
pub fn reveal<'a>(e: impl Into<Element<'a, Message>>, frac: f32, full: f32, horizontal: bool) -> Element<'a, Message> {
    if frac >= 1.0 {
        return e.into();
    }
    let c = container(e).clip(true);
    if horizontal {
        c.width((full * frac).max(0.1)).into()
    } else {
        c.height((full * frac).max(0.1)).into()
    }
}

/// Fantasma de uma aba que acabou de fechar: só o título, encolhendo até sumir.
pub fn ghost<'a>(title: &str, frac: f32, full: f32, h: f32) -> Element<'a, Message> {
    let label =
        container(text(shorten(title, 26)).size(theme::TEXT_BODY).wrapping(Wrapping::None)).padding(Padding::from([0, 12])).center_y(h);
    reveal(label, frac, full, true)
}

pub const TITLE_H: f32 = 46.0;
const TAB_H: f32 = 34.0;
const TAB_W: f32 = 210.0;
const TAB_GAP: f32 = 4.0;
const EDGE: f32 = 5.0;
/// Menor largura de uma aba antes de a faixa passar a rolar.
const TAB_MIN: f32 = 96.0;
/// Abaixo disto só a aba ativa mantém o botão de fechar.
const TAB_CLOSE_MIN: f32 = 130.0;
const ADD_W: f32 = 38.0;
/// Trecho da barra sempre livre para arrastar a janela.
const DRAG_W: f32 = 72.0;
/// Botão do menu do arbor: selo com logo e setinha.
const LOGO_W: f32 = 52.0;
const SEARCH_W: f32 = 38.0;
const GRIP_W: f32 = 34.0;
const BAR_PAD_X: f32 = 10.0;

fn tab_icon<'a>(p: &Pane, i: usize, selected: bool) -> Element<'a, Message> {
    let path = &p.tabs[i].path;
    let k = theme::now();
    // travada mostra o cadeado; dentro de um repositório git, o ramo em coral do tema
    if !p.tabs[i].locked && p.tabs[i].git.is_some() {
        return icon(Icon::Branch, 14.0, k.hues.coral);
    }
    let ic = if p.tabs[i].locked {
        Icon::Lock
    } else if crate::computer::is(path) {
        Icon::Computer
    } else if crate::discovery::is(path) {
        Icon::Network
    } else if crate::home::is(path) {
        Icon::Home
    } else if crate::trashbin::is(path) {
        Icon::Trash
    } else {
        Icon::Folder
    };
    let color = if selected { k.accent } else { k.ink3 };
    icon(ic, 15.0, color)
}

/// Largura de cada aba: todas encolhem juntas para caber, como nos navegadores.
fn tab_width(room: f32, count: usize) -> f32 {
    // espaço entre abas flutuantes arredondadas
    let gaps = TAB_GAP * count.saturating_sub(1) as f32;
    ((room - gaps) / count.max(1) as f32).clamp(TAB_MIN, TAB_W)
}

/// Passo entre o início de duas abas vizinhas (largura + vão), para converter arrasto em posição.
pub fn tab_step(app: &App, count: usize) -> f32 {
    tab_width(tabs_room(app), count) + TAB_GAP
}

/// Espaço das abas: o que sobra do logo, do "+", da alça, da área de arrasto, da busca e dos botões da janela.
fn tabs_room(app: &App) -> f32 {
    let custom = crate::window_chrome::custom();
    let caption = match (custom, crate::platform::mac()) {
        (false, _) => 0.0,
        (true, false) => 128.0 + GRIP_W,
        (true, true) => 74.0 + GRIP_W,
    };
    (app.window.width - BAR_PAD_X * 2.0 - LOGO_W - ADD_W - DRAG_W - SEARCH_W - caption - 24.0).max(TAB_MIN)
}

/// Abas flutuantes arredondadas na barra de título: a ativa recebe borda suave e indicador animado na cor do tema.
fn title_tabs(app: &App) -> Element<'_, Message> {
    let pane = app.active;
    let p = &app.panes[pane];
    let mut r = Row::new().spacing(TAB_GAP).align_y(Alignment::Center);
    let now = Instant::now();
    let room = tabs_room(app);
    let width = tab_width(room, p.tabs.len());
    let ind_t = app.motion.tab_indicator(now);
    let k = theme::now();
    for (i, tab) in p.tabs.iter().enumerate() {
        for (title, frac) in app.motion.closing_at(pane, i, now) {
            r = r.push(ghost(title, frac, width, TAB_H));
        }
        let selected = i == p.active;
        let close =
            button(icon(Icon::WinClose, 11.0, k.ink3)).padding(5).on_press(Message::CloseTabAt { pane, index: i }).style(theme::ghost);
        let name = container(text(shorten(&tab.title(), 26)).size(theme::TEXT_BODY).wrapping(Wrapping::None)).width(Fill).clip(true);
        let close = (selected || width >= TAB_CLOSE_MIN).then_some(close);
        let label = row![tab_icon(p, i, selected), name, close].spacing(8).align_y(Alignment::Center);
        // o botão só dispara ao soltar: o `mouse_area` por dentro pega o aperto, que começa o arrasto da aba
        let label = mouse_area(container(label).center_y(Fill)).on_press(Message::TabPress { pane, index: i });
        let b = button(label)
            .width(width)
            .height(TAB_H)
            .padding(Padding::from([0, 4]).left(11.0))
            .on_press(Message::SelectTab { pane, index: i })
            .style(move |t: &Theme, s| theme::win_tab(t, s, selected));
        let tab_el: Element<'_, Message> = if selected {
            let ind_w = (32.0 * ind_t).max(8.0);
            let indicator = container(space().width(ind_w).height(2.5)).style(|t: &Theme| container::Style {
                background: Some(theme::tokens(t).accent.into()),
                border: iced::border::rounded(2),
                ..Default::default()
            });
            iced::widget::stack![
                b,
                container(indicator)
                    .width(width)
                    .height(TAB_H)
                    .padding(Padding::new(0.0).bottom(1.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::End)
            ]
            .into()
        } else {
            b.into()
        };
        let item =
            mouse_area(tab_el).on_middle_press(Message::CloseTabAt { pane, index: i }).on_right_press(Message::TabMenu { pane, index: i });
        r = r.push(reveal(item, app.motion.tab_open(tab.id, now), width, true));
    }
    let add = button(container(icon(Icon::Plus, 15.0, k.ink2)).center(Fill))
        .width(32)
        .height(32)
        .on_press(Message::NewTabIn(pane))
        .style(theme::ghost);
    for (title, frac) in app.motion.closing_at(pane, p.tabs.len(), now) {
        r = r.push(ghost(title, frac, width, TAB_H));
    }
    // o "+" fica fora da rolagem: continua à mão com qualquer número de abas
    let tabs = container(scrollable(r).direction(super::thin_horizontal()).style(theme::scrollbar)).max_width(room);
    row![tabs, container(add).padding(Padding::new(0.0).left(6.0))].align_y(Alignment::Center).into()
}

/// Alça de pontos junto à busca: mostra onde pegar a janela. O arrasto é da barra toda.
fn drag_handle<'a>() -> Element<'a, Message> {
    let dots = container(icon(Icon::Grip, 14.0, theme::now().ink3)).center_x(28).center_y(28).style(|t: &Theme| container::Style {
        background: Some(theme::alpha(theme::tokens(t).ink, 0.055).into()),
        border: iced::border::rounded(10),
        ..Default::default()
    });
    tooltip(dots, text(tr("Arraste para mover a janela · duplo clique maximiza")).size(theme::TEXT_SM), tooltip::Position::Bottom)
        .padding(8)
        .style(theme::tooltip)
        .into()
}

fn chrome_button<'a>(ic: Icon, msg: Message, tip: &'a str) -> Element<'a, Message> {
    let b = button(container(icon(ic, 15.0, theme::now().ink2)).center(Fill)).width(34).height(32).on_press(msg).style(theme::ghost);
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
}

/// Botões da janela no estilo do macOS: três bolinhas à esquerda (fechar, minimizar, zoom).
fn traffic_lights<'a>() -> Element<'a, Message> {
    let dot = |color: u32, action: WindowAction| -> Element<'a, Message> {
        button(space().width(12).height(12))
            .padding(0)
            .on_press(Message::Window(action))
            .style(move |_: &Theme, s| {
                let hot = matches!(s, button::Status::Hovered | button::Status::Pressed);
                let c = theme::rgb(color);
                button::Style {
                    background: Some(iced::Color { a: if hot { 1.0 } else { 0.9 }, ..c }.into()),
                    border: iced::Border { color: theme::alpha(iced::Color::BLACK, 0.2), width: 1.0, radius: 6.0.into() },
                    ..Default::default()
                }
            })
            .into()
    };
    container(
        row![dot(0xff5f57, WindowAction::Close), dot(0xfebc2e, WindowAction::Minimize), dot(0x28c840, WindowAction::ToggleMaximize)]
            .spacing(8),
    )
    .padding(Padding::new(0.0).left(6.0).right(8.0))
    .center_y(TITLE_H)
    .into()
}

fn window_button<'a>(ic: Icon, action: WindowAction, close: bool, tip: &'a str) -> Element<'a, Message> {
    let b = button(container(icon(ic, 12.0, theme::now().ink2)).center(Fill))
        .width(38)
        .height(30)
        .on_press(Message::Window(action))
        .style(move |t: &Theme, s| theme::window_button(t, s, close));
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
}

/// Abas verticais e um painel só: endereço e comandos de navegação dividem a barra de título.
pub fn merged(app: &App) -> bool {
    app.vertical_tabs && !app.dual
}

/// Espaço que logo, busca e botões da janela tiram do endereço quando ele mora na barra de título.
pub const MERGED_CHROME_W: f32 = 360.0;

pub fn titlebar(app: &App) -> Element<'_, Message> {
    // o logo abre o menu de tema e abas; agora em selo arredondado na cor de acento do tema
    let mac = crate::platform::mac();
    let k = theme::now();
    let menu_open = matches!(&app.overlay, crate::app::Overlay::Menu(m) if m.kind == MenuKind::App);
    let chev = if menu_open { Icon::Up } else { Icon::Down };
    let mark = row![icon(Icon::Logo, 18.0, k.accent), icon(chev, 10.0, if menu_open { k.accent } else { k.ink3 })]
        .spacing(4)
        .align_y(Alignment::Center);
    let logo = tooltip(
        button(container(mark).center_x(LOGO_W).center_y(TAB_H))
            .padding(0)
            .on_press(Message::OpenMenu(MenuKind::App))
            .style(move |t: &Theme, s| theme::logo_badge(t, s, menu_open)),
        text(tr("Menu do arbor")).size(theme::TEXT_SM),
        tooltip::Position::Bottom,
    )
    .padding(8)
    .style(theme::tooltip);
    // abas verticais com um painel só: a barra de endereço sobe para a barra de título e o espaço de cima volta para os arquivos
    let tabs: Element<_> = if merged(app) {
        super::toolbar(app, app.tab())
    } else if app.vertical_tabs || app.dual {
        container(text(app.title()).size(theme::TEXT_BODY).style(theme::ink2).wrapping(Wrapping::None))
            .padding(Padding::new(0.0).left(8.0))
            .center_y(TITLE_H)
            .into()
    } else {
        container(title_tabs(app)).padding(Padding::new(0.0).left(8.0)).height(TITLE_H).center_y(TITLE_H).into()
    };
    // a barra inteira arrasta a janela (o mouse_area de fora só recebe o clique que nenhum botão ou campo tratou); duplo clique maximiza
    let grip_w = if merged(app) { Length::Fixed(DRAG_W) } else { Fill };
    let handle = crate::window_chrome::custom().then(drag_handle);
    let grip = container(row![handle].padding(Padding::new(0.0).right(6.0))).width(grip_w).align_right(grip_w).center_y(TITLE_H);
    let tabs_w = if merged(app) { Length::Fill } else { Length::Shrink };
    let mut bar = Row::new();
    if mac && crate::window_chrome::custom() {
        bar = bar.push(traffic_lights());
    }
    bar = bar.push(logo);
    let mut bar = bar.push(container(tabs).width(tabs_w)).push(grip).align_y(Alignment::Center).push(chrome_button(
        Icon::Search,
        Message::Run(Cmd::Palette),
        tr("Comandos  Ctrl+Shift+P"),
    ));
    if !mac && crate::window_chrome::custom() {
        let (max_ic, max_tip) = if app.maximized { (Icon::WinRestore, tr("Restaurar")) } else { (Icon::WinMax, tr("Maximizar")) };
        let controls = row![
            window_button(Icon::WinMin, WindowAction::Minimize, false, tr("Minimizar")),
            window_button(max_ic, WindowAction::ToggleMaximize, false, max_tip),
            window_button(Icon::WinClose, WindowAction::Close, true, tr("Fechar")),
        ]
        .spacing(2)
        .align_y(Alignment::Center);
        bar = bar.push(container(controls).padding(Padding::new(0.0).left(6.0)));
    }
    let bar = container(bar).padding(Padding::from([0.0, BAR_PAD_X])).height(TITLE_H).width(Fill).style(theme::titlebar);
    // cursor de mão no vazio da barra e botão direito com o menu da janela, como no Windows
    mouse_area(bar)
        .interaction(Interaction::Grab)
        .on_press(Message::Window(WindowAction::Drag))
        .on_double_click(Message::Window(WindowAction::ToggleMaximize))
        .on_right_press(Message::OpenMenu(MenuKind::Window))
        .into()
}

/// Abas verticais: uma linha por aba do painel ativo, como nos navegadores; `full` mostra o título e o fechar.
pub fn tab_rows(app: &App, full: bool) -> Column<'_, Message> {
    let pane = app.active;
    let p = &app.panes[pane];
    let mut col = Column::new().spacing(2);
    for (i, tab) in p.tabs.iter().enumerate() {
        let selected = i == p.active;
        let b: Element<_> = if full {
            let close = button(icon(Icon::WinClose, 11.0, theme::now().ink3))
                .padding(5)
                .on_press(Message::CloseTabAt { pane, index: i })
                .style(theme::ghost);
            let label =
                row![tab_icon(p, i, selected), text(tab.title()).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None), close]
                    .spacing(9)
                    .align_y(Alignment::Center);
            button(label)
                .width(Fill)
                .padding(Padding::from([4, 4]).left(10.0))
                .on_press(Message::SelectTab { pane, index: i })
                .style(move |t: &Theme, s| theme::side_tab(t, s, selected))
                .into()
        } else {
            let b = button(container(tab_icon(p, i, selected)).center_x(Fill))
                .width(Fill)
                .padding([7, 0])
                .on_press(Message::SelectTab { pane, index: i })
                .style(move |t: &Theme, s| theme::side_tab(t, s, selected));
            tooltip(b, text(tab.title()).size(theme::TEXT_SM), tooltip::Position::Right).padding(8).style(theme::tooltip).into()
        };
        let item =
            mouse_area(b).on_middle_press(Message::CloseTabAt { pane, index: i }).on_right_press(Message::TabMenu { pane, index: i });
        col = col.push(reveal(item, app.motion.tab_open(tab.id, Instant::now()), 32.0, false));
    }
    col
}

/// "Nova aba" da barra lateral (só o ícone na faixa recolhida).
pub fn new_tab_button(app: &App, full: bool) -> Element<'_, Message> {
    let pane = app.active;
    if !full {
        let b = button(container(icon(Icon::Plus, 14.0, theme::now().ink2)).center_x(Fill))
            .width(Fill)
            .padding([7, 0])
            .on_press(Message::NewTabIn(pane))
            .style(theme::ghost);
        return tooltip(b, text(tr("Nova aba")).size(theme::TEXT_SM), tooltip::Position::Right).padding(8).style(theme::tooltip).into();
    }
    button(
        row![
            icon(Icon::Plus, 14.0, theme::now().ink2),
            text(tr("Nova aba")).size(theme::TEXT_BODY),
            space().width(Fill),
            kbd(Cmd::NewTab.shortcut())
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([7, 10])
    .on_press(Message::NewTabIn(pane))
    .style(theme::ghost)
    .into()
}

/// Contorno de 1 px da janela sem moldura: separa o arbor do que está atrás (outra janela escura,
/// o papel de parede). Fica por cima de tudo e não recebe cliques; maximizada, some.
pub fn window_outline<'a>() -> Element<'a, Message> {
    container(space().width(Fill).height(Fill))
        .style(|t: &Theme| container::Style { border: theme::window_border(t), ..Default::default() })
        .into()
}

/// Bordas finas por cima de tudo: puxar redimensiona a janela (sem moldura do sistema não há outra borda).
pub fn resize_edges<'a>() -> Element<'a, Message> {
    let edge = |dir: Direction, w: Length, h: Length, cursor: Interaction| -> Element<'a, Message> {
        mouse_area(container(space()).width(w).height(h)).on_press(Message::Window(WindowAction::Resize(dir))).interaction(cursor).into()
    };
    let (e, f) = (Length::Fixed(EDGE), Fill);
    column![
        row![
            edge(Direction::NorthWest, e, e, Interaction::ResizingDiagonallyDown),
            edge(Direction::North, f, e, Interaction::ResizingVertically),
            edge(Direction::NorthEast, e, e, Interaction::ResizingDiagonallyUp),
        ],
        row![
            edge(Direction::West, e, f, Interaction::ResizingHorizontally),
            space().width(Fill),
            edge(Direction::East, e, f, Interaction::ResizingHorizontally),
        ]
        .height(Fill),
        row![
            edge(Direction::SouthWest, e, e, Interaction::ResizingDiagonallyUp),
            edge(Direction::South, f, e, Interaction::ResizingVertically),
            edge(Direction::SouthEast, e, e, Interaction::ResizingDiagonallyDown),
        ],
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::{tab_width, TAB_MIN, TAB_W};

    #[test]
    fn tabs_shrink_together_and_stop_at_the_minimum() {
        assert_eq!(tab_width(800.0, 1), TAB_W);
        assert_eq!(tab_width(800.0, 5), 156.8);
        assert_eq!(tab_width(800.0, 30), TAB_MIN);
        assert_eq!(tab_width(800.0, 0), TAB_W);
    }
}
