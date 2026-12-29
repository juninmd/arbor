//! Interface. A lista é virtualizada: só as linhas visíveis (mais uma margem) viram widgets,
//! então uma pasta com 200 mil arquivos custa o mesmo que uma com 50.
//!
//! O visual segue o protótipo "arbor Glass" (tokens em `theme.rs`): aurora ao fundo, cartões de vidro,
//! ficha de cor por tipo, pílula de seleção e velocidade visível ("N itens em X ms").

use crate::app::{App, JumpKind, Message, Overlay, Pane, PromptKind, Tab, UpdateState, JUMP_INPUT, PALETTE_INPUT, PROMPT_INPUT};
use crate::columns::Col;
use crate::commands::Cmd;
use crate::computer::{self, Drive, Media};
use crate::i18n::{tr, trf};
use crate::media::Preview;
use crate::theme::{self, icon, Icon};
use crate::update::{self, Progress};
use crate::view_modes::Shape;
use arbor_core::{human_count, human_size, human_time, Entry, SortKey};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, center, column, container, image, mouse_area, opaque, progress_bar, row, scrollable, sensor, space, stack, text, text_input,
    tooltip, Column, Container, MouseArea, Row,
};
use iced::{Alignment, Color, ContentFit, Element, Fill, Length, Padding, Theme};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

mod bar_fit;
mod chrome_view;
use bar_fit::BarFit;
pub use chrome_view::{tab_step, TITLE_H};
mod commands_view;
mod computer_view;
mod crumbs;
mod details_view;
mod diff_view;
mod disk_view;
mod filmstrip_view;
mod git_view;
mod home_view;
mod menu_style;
mod menu_view;
mod mini_player;
pub use mini_player::DOCK_H;
mod preview_style;
mod preview_view;
mod sidebar_view;
mod unified_side;

mod props_view;
mod settings_view;

pub const OVERSCAN: usize = 8;
/// Alça entre a área de arquivos e o painel de detalhes: 1 px visível, 7 px para pegar com o mouse.
pub const SPLIT_W: f32 = 7.0;
/// Janela mais estreita que isto: os botões com rótulo da barra viram só ícone.
const COMPACT_WINDOW: f32 = 980.0;
/// Largura média de um caractere do nome na grade (Manrope 12 px), usada para decidir onde cortar.
const GRID_CHAR_W: f32 = 6.8;

pub fn view(app: &App) -> Element<'_, Message> {
    let panes: Element<_> = if app.dual { row![pane(app, 0), separator_v(), pane(app, 1)].into() } else { pane(app, app.active) };
    let mut body = Row::new().height(Fill);
    let side = if app.vertical_tabs { unified_side::slot(app) } else { sidebar_view::sidebar(app) };
    let side_div: Element<_> = if app.vertical_tabs && app.sidebar_hide { separator_v() } else { split(Message::SidebarResizeStart) };
    body = body.push(side).push(side_div).push(container(panes).width(Fill).height(Fill));
    // o painel desliza: largura cresce de 0 até a escolhida, com o conteúdo já na largura final (sem refluxo)
    let open = app.motion.details(Instant::now());
    if app.details_on || open > 0.0 {
        let w = (app.details_w * open).round();
        body = body.push(split(Message::DetailsResizeStart)).push(container(details_view::panel(app)).width(w).height(Fill).clip(true));
    }
    // faixa da cor da aba ativa: endereço (quando há um painel só) e a barra de comandos
    let mut band = Column::new();
    if !app.dual && !chrome_view::merged(app) {
        band = band.push(toolbar(app, app.tab()));
    }
    let band = container(band.push(commands_view::bar(app))).width(Fill).style(theme::surface);
    // barra lateral recolhida: a versão aberta flutua sobre os arquivos, sem empurrá-los
    // sempre em stack: embrulhar o corpo só quando ela abre recriaria a lista e perderia a rolagem
    let mut body = stack![body].width(Fill).height(Fill);
    if let Some(fly) = app.vertical_tabs.then(|| unified_side::flyout(app)).flatten() {
        body = body.push(container(fly).align_left(Fill));
    }
    let mut main = column![chrome_view::titlebar(app), band, separator(), body].width(Fill).height(Fill);
    if let Some(p) = app.playing.as_ref().filter(|p| p.docked) {
        main = main.push(separator()).push(mini_player::bar(p, app.playlist_open));
    }
    // a aurora fica atrás de tudo; os cartões de vidro deixam ela (e o vidro do sistema) aparecer
    let aurora = image(app.aurora.clone()).width(Fill).height(Fill).content_fit(ContentFit::Fill);
    let mut layers = stack![aurora, main];
    if crate::window_chrome::custom() {
        if !app.maximized {
            layers = layers.push(chrome_view::window_outline());
        }
        layers = layers.push(chrome_view::resize_edges());
    }
    // aviso curto é resposta ao que está em foco: com um diálogo aberto fica por cima do véu; o resto fica atrás.
    // A camada de baixo existe sempre, para o diálogo não mudar de posição (e perder o foco) quando algo aparece.
    let (below, above) =
        if app.toast.is_some() && !matches!(app.overlay, Overlay::None) { (None, notices(app)) } else { (notices(app), None) };
    layers = layers.push(below.unwrap_or_else(|| space().into()));
    if let Some(o) = overlay(app) {
        layers = layers.push(o);
    }
    if let Some(g) = drag_ghost(app) {
        layers = layers.push(g);
    }
    if let Some(n) = above {
        layers = layers.push(n);
    }
    layers.into()
}

pub fn theme(app: &App) -> Theme {
    theme::theme(app.palette)
}

/// Com vidro nativo o fundo da janela é transparente: quem pinta é a aurora translúcida sobre o sistema.
pub fn style(app: &App, t: &Theme) -> iced::theme::Style {
    let k = theme::tokens(t);
    iced::theme::Style { background_color: if app.glass { Color::TRANSPARENT } else { k.void }, text_color: k.ink }
}

// ---------- barra lateral ----------

fn place_icon(label: &str) -> (Icon, Color) {
    match label {
        "Pasta pessoal" => (Icon::Folder, theme::now().hues.ice),
        "Imagens" => (Icon::Image, theme::now().hues.rose),
        "Documentos" => (Icon::Doc, theme::now().hues.iris),
        "Downloads" => (Icon::Download, theme::now().hues.steel),
        "Músicas" | "Música" => (Icon::Audio, theme::now().hues.amber),
        "Vídeos" => (Icon::Video, theme::now().hues.coral),
        "Mesa" | "Área de trabalho" => (Icon::Desktop, theme::now().hues.mint),
        _ => (Icon::Folder, theme::now().hues.ice),
    }
}

fn heading(label: &str) -> Element<'_, Message> {
    container(text(label).font(theme::UI_BOLD).size(theme::TEXT_SM).style(theme::ink3)).padding(Padding::new(4.0).left(10.0)).into()
}

// ---------- painel ----------

fn pane(app: &App, index: usize) -> Element<'_, Message> {
    let p = &app.panes[index];
    let tab = p.tab();
    let is_active = app.active == index;
    let mut body = mouse_area(body(app, tab, is_active)).on_right_press(Message::ContextMenu { tab: tab.id, index: None });
    if app.dragging().is_some() {
        body = body.on_enter(Message::DragOver(Some(tab.path.clone())));
    }
    // com dois painéis cada um tem as próprias abas (se não estiverem na coluna) e o próprio endereço
    let mut content = Column::new();
    if app.dual {
        if !app.vertical_tabs {
            content = content.push(tabs_bar(app, p, index, is_active));
        }
        content = content.push(toolbar(app, tab));
    }
    // a aba que entra surge do fundo: uma película da cor do painel some em 140 ms
    let veil = 1.0 - app.motion.content(Instant::now());
    // sempre em stack: trocar a estrutura no fim da animação perderia a rolagem da lista
    let film = container(space()).width(Fill).height(Fill).style(move |t: &Theme| container::Style {
        background: (veil > 0.0).then(|| theme::alpha(theme::tokens(t).surface, 0.6 * veil).into()),
        ..Default::default()
    });
    let content: Element<_> = stack![content.push(body), film].into();
    let framed = container(content).width(Fill).height(Fill).clip(true).style(move |t: &Theme| theme::glass(t, is_active && app.dual));
    mouse_area(framed).on_press(Message::FocusPane(index)).into()
}

fn tabs_bar<'a>(app: &App, p: &'a Pane, pane: usize, pane_active: bool) -> Element<'a, Message> {
    let mut r = Row::new().spacing(4).align_y(Alignment::Center);
    let now = Instant::now();
    let k = theme::now();
    for (i, tab) in p.tabs.iter().enumerate() {
        for (title, frac) in app.motion.closing_at(pane, i, now) {
            r = r.push(chrome_view::ghost(title, frac, 140.0, 30.0));
        }
        let selected = i == p.active;
        let color = if selected { k.accent } else { k.ink3 };
        let ic = if tab.locked { Icon::Lock } else { Icon::Folder };
        let mut label = row![icon(ic, 14.0, color), text(shorten(&tab.title(), 24)).size(theme::TEXT_SM).wrapping(Wrapping::None)]
            .spacing(7)
            .align_y(Alignment::Center);
        if p.tabs.len() > 1 {
            label = label.push(
                button(icon(Icon::WinClose, 10.0, k.ink3)).padding(3).on_press(Message::CloseTabAt { pane, index: i }).style(theme::ghost),
            );
        }
        let b = button(label)
            .padding([6, 11])
            .on_press(Message::SelectTab { pane, index: i })
            .style(move |t: &Theme, s| theme::tab(t, s, selected, pane_active));
        let item = mouse_area(b).on_right_press(Message::TabMenu { pane, index: i });
        r = r.push(chrome_view::reveal(item, app.motion.tab_open(tab.id, now), 140.0, true));
    }
    // o "+" fica fora da rolagem, como na barra de título: continua à mão com muitas abas ou painel estreito
    let room = (address_width(app) - 16.0 - 34.0).max(60.0);
    let tabs = container(scrollable(r).direction(thin_horizontal()).style(theme::scrollbar)).max_width(room);
    let add = icon_button(Icon::Plus, Cmd::NewTab, Message::NewTabIn(pane));
    row![tabs, add].spacing(4).align_y(Alignment::Center).padding(Padding::new(8.0).bottom(2.0)).into()
}

fn toolbar<'a>(app: &'a App, tab: &'a Tab) -> Element<'a, Message> {
    let id = tab.id;
    let has_filter = !tab.filter.is_empty();
    let fit = BarFit::new(address_width(app), has_filter);
    let nav_btns = row![
        mouse_area(icon_button(Icon::Left, Cmd::Back, Message::Run(Cmd::Back)))
            .on_right_press(Message::JumpOpen { kind: JumpKind::Back, dir: None }),
        fit.forward.then(|| mouse_area(icon_button(Icon::Right, Cmd::Forward, Message::Run(Cmd::Forward)))
            .on_right_press(Message::JumpOpen { kind: JumpKind::Forward, dir: None })),
        fit.up.then(|| icon_button(Icon::Up, Cmd::Up, Message::Run(Cmd::Up))),
        fit.terminal.then(|| icon_button(Icon::Terminal, Cmd::Terminal, Message::Run(Cmd::Terminal))),
    ]
    .spacing(1)
    .align_y(Alignment::Center);
    let nav = container(nav_btns).padding([2, 3]).height(34).center_y(34).style(theme::bar_group);
    let filter_pad_right = if has_filter {
        28.0
    } else if fit.hint {
        54.0
    } else if fit.icon_only() {
        2.0
    } else {
        10.0
    };
    let filter = text_input(if fit.icon_only() { "" } else { tr("Filtrar") }, &tab.filter)
        .id(tab.filter_id())
        .on_input(move |value| Message::FilterChanged { tab: id, value })
        .on_submit(Message::FilterSubmit)
        .size(theme::TEXT_BODY)
        .padding(Padding::from([7, 10]).left(32.0).right(filter_pad_right))
        .width(fit.filter)
        .style(theme::search_input);
    let search_ic = container(icon(Icon::Search, 13.0, theme::now().ink3)).padding(Padding::new(0.0).left(11.0)).center_y(Fill);
    let trailing: Element<'a, Message> = if has_filter {
        let clear = button(icon(Icon::WinClose, 10.0, theme::now().ink3))
            .padding(4)
            .on_press(Message::FilterChanged { tab: id, value: String::new() })
            .style(theme::ghost);
        container(
            tooltip(clear, text(tr("Limpar filtro")).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip),
        )
        .align_right(Fill)
        .center_y(Fill)
        .padding(Padding::new(0.0).right(6.0))
        .into()
    } else if fit.hint {
        let sc = if crate::platform::mac() { "⌘F" } else { "Ctrl+F" };
        container(container(text(sc).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3)).padding([2, 5]).style(theme::kbd))
            .align_right(Fill)
            .center_y(Fill)
            .padding(Padding::new(0.0).right(7.0))
            .into()
    } else {
        space().width(0).into()
    };
    let filter = container(stack![filter, search_ic, trailing]).height(34);
    let bar = row![nav, breadcrumbs(app, tab)].spacing(8).align_y(Alignment::Center);
    bar.push(filter).push(fit.switch.then(|| view_switch(app, tab))).padding([7, 10]).into()
}

/// Largura que o painel da aba tem para o endereço.
fn address_width(app: &App) -> f32 {
    if chrome_view::merged(app) {
        app.window.width - chrome_view::MERGED_CHROME_W
    } else if app.dual {
        let details = if app.details_on { app.details_w + SPLIT_W } else { 0.0 };
        (app.window.width - app.side_total() - 1.0 - details) / 2.0
    } else {
        app.window.width
    }
}

/// "100.000 itens · 38 ms": quanto custou listar e ordenar esta pasta. Fica âmbar acima de 150 ms.
fn latency_label(tab: &Tab) -> Option<(String, bool)> {
    let (n, elapsed) = tab.listed?;
    let ms = elapsed.as_secs_f64() * 1000.0;
    Some((format!("{} · {}", human_count(n), fmt_ms(ms)), ms > 150.0))
}

fn latency_badge<'a>(label: String, slow: bool) -> Element<'a, Message> {
    let badge = container(text(label).font(theme::MONO).size(theme::TEXT_XS).wrapping(Wrapping::None))
        .padding([3, 8])
        .style(move |t: &Theme| theme::latency(t, slow));
    tooltip(badge, text(tr("Tempo para listar e ordenar esta pasta")).size(theme::TEXT_SM), tooltip::Position::Bottom)
        .padding(8)
        .style(theme::tooltip)
        .into()
}

fn view_switch<'a>(app: &'a App, tab: &'a Tab) -> Element<'a, Message> {
    let pulse = app.motion.view_pulse(Instant::now());
    let glow = (1.0 - pulse).clamp(0.0, 1.0);
    let seg = |ic: Icon, on: bool| -> Element<'a, Message> {
        let color = if on { theme::now().accent } else { theme::now().ink3 };
        button(icon(ic, 14.0, color))
            .padding([5, 8])
            .on_press_maybe((!on).then_some(Message::Run(Cmd::ToggleGrid)))
            .style(move |t: &Theme, s| {
                let k = theme::tokens(t);
                let mut st = theme::ghost(t, s);
                st.border = iced::border::rounded(9);
                if on {
                    st.background = Some(theme::alpha(k.accent, 0.16 + 0.12 * glow).into());
                    st.border.color = theme::alpha(k.accent, 0.34 + 0.3 * glow);
                    st.border.width = 1.0;
                }
                st
            })
            .into()
    };
    container(row![seg(Icon::List, !tab.grid), seg(Icon::Grid, tab.grid)].spacing(2))
        .padding(3)
        .height(34)
        .center_y(34)
        .style(theme::bar_group)
        .into()
}

fn breadcrumbs<'a>(app: &App, tab: &'a Tab) -> Element<'a, Message> {
    let pulse = app.motion.nav_pulse(Instant::now());
    let mut acc = PathBuf::new();
    let mut segments: Vec<(String, PathBuf)> = Vec::new();
    let mut fixed = Row::new().spacing(1).align_y(Alignment::Center);
    let mut r = Row::new().spacing(1).align_y(Alignment::Center);
    let in_computer = computer::is(&tab.path);
    // Como no Explorer: todo caminho começa em "Este Computador".
    if let Some(title) = [
        (crate::trashbin::is(&tab.path), crate::trashbin::TITLE),
        (crate::home::is(&tab.path), crate::home::TITLE),
        (crate::discovery::is(&tab.path), crate::discovery::TITLE),
    ]
    .into_iter()
    .find_map(|(hit, t)| hit.then_some(t))
    {
        fixed = fixed.push(crumb(tab.id, tr(title).into(), tab.path.clone(), true));
        let pill = container(fixed).width(Fill).height(34).padding([0, 6]).center_y(34).style(move |t| theme::address_bar(t, pulse));
        return address_pill(pill, tab);
    }
    // Caminhos \\servidor começam em "Rede", como no Explorer.
    let unc = crate::network::server_root(&tab.path).is_some() || crate::network::share_parent(&tab.path).is_some();
    let (root_title, root) = if unc { (crate::discovery::TITLE, crate::discovery::path()) } else { (computer::TITLE, computer::path()) };
    let root_title = tr(root_title);
    let parts: Vec<_> = if in_computer { vec![] } else { tab.path.components().collect() };
    for (i, c) in parts.iter().enumerate() {
        acc.push(c.as_os_str());
        let label = match c {
            Component::RootDir if i == 0 => "/".to_string(),
            Component::RootDir => continue,
            Component::Prefix(p) => p.as_os_str().to_string_lossy().into_owned(),
            other => other.as_os_str().to_string_lossy().into_owned(),
        };
        // No Windows "C:" e "\\" formam um só degrau: o "›" vem depois da raiz.
        if matches!(c, Component::Prefix(_)) && matches!(parts.get(i + 1), Some(Component::RootDir)) {
            acc.push(parts[i + 1].as_os_str());
        }
        segments.push((label, acc.clone()));
    }
    // Largura real que sobra para os degraus: desconta cápsula de navegação, filtro, seletor de modo e folgas.
    let width = address_width(app);
    // 12 px são a folga interna da pílula do endereço
    let base_budget = BarFit::new(width, !tab.filter.is_empty()).crumbs(width) - 12.0;
    let root_w = crumbs::crumb_width(root_title) + 18.0;
    let widths: Vec<f32> = segments.iter().map(|(l, _)| crumbs::crumb_width(l)).collect();
    // Painel tão apertado que nem a pasta atual cabe ao lado da raiz: a raiz sai e o "«" leva aos níveis acima.
    let show_root = in_computer || widths.last().is_none_or(|last| *last + root_w <= base_budget);
    let mut avail = base_budget;
    if show_root {
        fixed = fixed.push(crumb(tab.id, root_title.into(), root.clone(), in_computer));
        fixed = fixed.push(chevron(root));
        avail -= root_w;
    }
    let first = crumbs::first_visible(&widths, avail - 30.0);
    if first > 0 {
        let hidden = segments[first - 1].1.clone();
        fixed = fixed.push(
            button(text("«").size(theme::TEXT_BODY).style(theme::ink3))
                .padding([4, 6])
                .on_press(Message::JumpOpen { kind: JumpKind::Ancestors, dir: Some(hidden) })
                .style(theme::ghost),
        );
    }
    let last = segments.len().saturating_sub(1);
    // painel tão apertado que nem a pasta atual cabe: reticências, em vez de perder o começo do nome
    let tight = widths.last().is_some_and(|w| avail < bar_fit::CRUMBS_MIN && *w > avail - 30.0);
    for (i, (label, path)) in segments.into_iter().enumerate().skip(first) {
        let label = if tight { middle_ellipsis(&label, crumbs::chars_in(avail - 30.0 + crumbs::CHEVRON_W)) } else { label };
        r = r.push(crumb(tab.id, label, path.clone(), i == last));
        if !tight {
            r = r.push(chevron(path));
        }
    }
    let scroll = scrollable(r).direction(thin_horizontal()).anchor_right().width(Fill).style(theme::scrollbar);
    let inner = row![fixed, scroll].spacing(1).align_y(Alignment::Center).width(Fill);
    let pill = container(inner).width(Fill).height(34).padding([0, 6]).center_y(34).style(move |t| theme::address_bar(t, pulse));
    address_pill(pill, tab)
}

/// Clique no vazio do endereço passa a digitar, como no Explorer. O cursor de texto também evita
/// que a mão da barra de título apareça ali sem arrastar a janela.
fn address_pill<'a>(pill: Container<'a, Message>, tab: &Tab) -> Element<'a, Message> {
    mouse_area(pill)
        .on_press(Message::Run(Cmd::GoTo))
        .on_right_press(Message::AddressMenu { tab: tab.id, path: tab.path.clone() })
        .interaction(iced::mouse::Interaction::Text)
        .into()
}

fn body<'a>(app: &'a App, tab: &'a Tab, pane_active: bool) -> Element<'a, Message> {
    if let Some(err) = tab.error.as_ref().filter(|e| e.as_str() != "Nenhum arquivo duplicado") {
        return center(
            column![
                emblem(Icon::Lock, theme::now().danger),
                text(tr("Não foi possível abrir a pasta")).font(theme::DISPLAY).size(theme::TEXT_TITLE),
                text(err.as_str()).size(theme::TEXT_SM).style(theme::danger)
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .into();
    }
    if tab.view.is_empty() && !crate::home::is(&tab.path) {
        let hues = theme::now().hues;
        let (ic, color) = if !tab.filter.is_empty() {
            (Icon::Search, hues.steel)
        } else if crate::discovery::is(&tab.path) {
            (Icon::Network, hues.iris)
        } else if tab.hidden > 0 && !app.show_hidden {
            (Icon::Eye, hues.steel)
        } else if tab.error.is_some() {
            (Icon::Copy, hues.mint)
        } else if crate::trashbin::is(&tab.path) {
            (Icon::Trash, hues.steel)
        } else if tab.search.is_some() {
            (Icon::Search, hues.steel)
        } else {
            (Icon::Folder, hues.ice)
        };
        let (title, hint) = if tab.loading {
            ("Lendo a pasta…", "")
        } else if !tab.filter.is_empty() {
            ("Nada corresponde ao filtro", "Esc limpa o filtro")
        } else if crate::discovery::is(&tab.path) {
            ("Nenhum computador encontrado", "Digite \\\\nome na barra de endereço (Ctrl+L) para abrir um servidor")
        } else if tab.hidden > 0 && !app.show_hidden {
            ("Só há itens ocultos aqui", "Ctrl+H ou o botão \"ocultos\" na barra mostra")
        } else if tab.error.is_some() {
            ("Nenhum arquivo duplicado", "Comparei tamanho e conteúdo nesta pasta e nas subpastas")
        } else if crate::trashbin::is(&tab.path) {
            ("A lixeira está vazia", "Os itens excluídos aparecem aqui")
        } else if tab.search.is_some() {
            ("Nada encontrado", "Tente outro termo ou busque a partir de uma pasta acima")
        } else {
            ("Pasta vazia", "F7 cria uma nova pasta aqui")
        };
        // lendo a pasta é passageiro: o desenho só entra quando há o que dizer, para não piscar
        let empty = center(
            column![
                (!tab.loading).then(|| emblem(ic, color)),
                text(tr(title)).font(theme::DISPLAY).size(theme::TEXT_TITLE).style(theme::ink2),
                text(tr(hint)).size(theme::TEXT_SM).style(theme::ink3)
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        );
        return column![if tab.grid { space().into() } else { header(app, tab) }, empty].into();
    }
    if crate::home::is(&tab.path) {
        home_view::body(app, tab, pane_active)
    } else if tab.grid {
        grid(app, tab, pane_active)
    } else if computer::is(&tab.path) {
        computer_view::body(app, tab, pane_active)
    } else {
        column![header(app, tab), list(app, tab, pane_active)].into()
    }
}

/// Desenho dos estados vazios: o ícone num disco tingido.
fn emblem<'a>(ic: Icon, color: Color) -> Element<'a, Message> {
    let disc = container(icon(ic, 30.0, color)).center_x(68).center_y(68).style(move |_| container::Style {
        background: Some(theme::alpha(color, 0.12).into()),
        border: iced::Border { color: theme::alpha(color, 0.22), width: 1.0, radius: 34.0.into() },
        ..Default::default()
    });
    container(disc).padding(Padding::new(0.0).bottom(6.0)).into()
}

fn header<'a>(app: &'a App, tab: &'a Tab) -> Element<'a, Message> {
    let id = tab.id;
    let disks = computer::is(&tab.path);
    let fitted = app.columns.fitted(app.list_width());
    let cols = &fitted;
    let col = |label: &'static str, key: Option<SortKey>, width: Length, right: bool| -> Element<'a, Message> {
        let arrow = match (key.is_some_and(|k| tab.sort.key == k), tab.sort.desc) {
            (true, true) => " ↓",
            (true, false) => " ↑",
            _ => "",
        };
        let on = key.is_some_and(|k| tab.sort.key == k);
        let t = text(format!("{label}{arrow}")).font(theme::UI_BOLD).size(theme::TEXT_SM).style(move |t: &Theme| {
            if on {
                theme::accent(t)
            } else {
                theme::ink3(t)
            }
        });
        let t = if right { t.width(Fill).align_x(Alignment::End) } else { t };
        let b = button(t).padding([3, 0]).width(width).style(theme::ghost);
        match key {
            Some(key) => b.on_press(Message::SortBy { tab: id, key }).into(),
            None => b.into(),
        }
    };
    let modified = if disks {
        tr("Livre")
    } else if crate::trashbin::is(&tab.path) {
        tr("Excluído em")
    } else {
        tr("Modificado")
    };
    let spec = |c: Col| -> (&'static str, Option<SortKey>, bool) {
        match c {
            Col::Kind => (tr("Tipo"), Some(SortKey::Kind), false),
            Col::Size => (if disks { tr("Total") } else { tr("Tamanho") }, Some(SortKey::Size), true),
            Col::Modified => (modified, Some(SortKey::Modified), false),
            Col::Created => (tr("Criado"), None, false),
            Col::Dims => (tr("Dimensões"), None, false),
        }
    };
    let visible: Vec<Col> = cols.order().iter().copied().filter(|&c| cols.shown(c)).collect();
    let mut r = row![space().width(if app.checkboxes { 62.0 } else { 34.0 }), col(tr("Nome"), Some(SortKey::Name), Fill, false)]
        .align_y(Alignment::Center);
    for (idx, c) in visible.iter().copied().enumerate() {
        let (label, key, right) = spec(c);
        // Alça de 10 px entre as colunas (o espaçamento): arrastar muda a largura da coluna à direita.
        let line = container(space().width(1).height(14))
            .style(|t: &Theme| container::Style { background: Some(theme::tokens(t).stroke.into()), ..Default::default() });
        let grip = mouse_area(container(line).width(10).center_x(10))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Message::ColResizeStart(c));
        let mut head = Row::new().spacing(2).align_y(Alignment::Center).width(Length::Fixed(cols.width(c)));
        if idx > 0 {
            head = head.push(
                button(text("‹").size(theme::TEXT_XS).style(theme::ink3))
                    .padding([0, 2])
                    .on_press(Message::ColMove { col: c, left: true })
                    .style(theme::ghost),
            );
        }
        head = head.push(col(label, key, Fill, right));
        if idx + 1 < visible.len() {
            head = head.push(
                button(text("›").size(theme::TEXT_XS).style(theme::ink3))
                    .padding([0, 2])
                    .on_press(Message::ColMove { col: c, left: false })
                    .style(theme::ghost),
            );
        }
        r = r.push(grip).push(head);
    }
    if let Some(spare) = crate::columns::spare(app.list_width()) {
        r = r.push(space().width(spare));
    }
    mouse_area(container(r).padding([2, 18])).on_right_press(Message::HeaderMenu).into()
}

fn list<'a>(app: &'a App, tab: &'a Tab, pane_active: bool) -> Element<'a, Message> {
    let total = tab.row_count();
    let row_h = app.row_h();
    let first = ((tab.scroll_y / row_h).floor() as usize).saturating_sub(OVERSCAN).min(total);
    let end = (first + (tab.viewport_h / row_h).ceil() as usize + 2 * OVERSCAN).min(total);
    let mut col = Column::new().push(space().height(first as f32 * row_h));
    for r in first..end {
        col = col.push(match tab.item_at_row(r) {
            Some(i) => list_row(app, tab, i, pane_active),
            None => group_header(tab, r, row_h),
        });
    }
    col = col.push(space().height((total - end) as f32 * row_h));
    scroller(tab, surface(app, tab, col.padding(Padding::from([0, 8]).bottom(8.0)), total as f32 * row_h + 8.0))
}

/// Nome do grupo no idioma atual: o arbor-core agrupa em português ("Hoje", "Arquivo PDF").
fn group_title(label: &str) -> String {
    match label.strip_prefix("Arquivo ") {
        Some(ext) => tr("Arquivo {}").replace("{}", ext),
        None => tr(label).to_string(),
    }
}

/// Cabeçalho de grupo como no Explorer: rótulo, contagem e um fio até a borda.
fn group_header<'a>(tab: &'a Tab, row: usize, row_h: f32) -> Element<'a, Message> {
    let Some(crate::app::groups::Row::Header { label, count }) = tab.grouped.rows.get(row) else { return space().height(row_h).into() };
    let rule = container(space().height(1))
        .width(Fill)
        .style(|t: &Theme| container::Style { background: Some(theme::alpha(theme::tokens(t).ink, 0.12).into()), ..Default::default() });
    let line = row![
        text(group_title(label)).size(theme::TEXT_BODY).font(theme::UI_BOLD).style(theme::accent),
        text(format!("({count})")).size(theme::TEXT_XS).style(theme::ink3),
        rule
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    container(line).height(row_h).padding([0, 12]).align_y(Alignment::Center).into()
}

/// Tamanho da coluna: vazio até a soma chegar, "?" quando a soma ficou incompleta.
fn folder_size_text(tab: &Tab, e: &arbor_core::Entry) -> String {
    match (e.is_dir, tab.dir_sizes) {
        (true, false) => String::new(),
        (true, true) if tab.unknown_sizes.contains(&e.path) => match e.size {
            0 => "?".to_string(),
            n => format!("≥ {}", human_size(n)),
        },
        _ => human_size(e.size),
    }
}

/// Recuo da árvore e a seta que abre ou fecha a pasta no lugar (reserva o espaço também nos arquivos, para alinhar).
fn nest_lead<'a>(tab: &'a Tab, e: &arbor_core::Entry, i: usize) -> Element<'a, Message> {
    let indent = space().width(tab.depth_of(i) as f32 * 16.0);
    let arrow: Element<_> = if e.is_dir {
        let open = tab.is_expanded(&e.path);
        button(icon(if open { Icon::Down } else { Icon::Right }, 12.0, theme::now().ink3))
            .padding(3)
            .on_press(Message::ToggleExpand { tab: tab.id, path: e.path.clone() })
            .style(theme::ghost)
            .into()
    } else {
        space().width(18).into()
    };
    row![indent, arrow].spacing(0).align_y(Alignment::Center).into()
}

fn list_row<'a>(app: &'a App, tab: &'a Tab, i: usize, pane_active: bool) -> Element<'a, Message> {
    let e = tab.entry_at(i).expect("índice válido");
    let drop_here = e.is_dir && app.dragging().is_some_and(|(_, _, over)| over == Some(e.path.as_path()));
    let drive = drive_of(app, tab, e);
    let (size, when) = match drive {
        Some(d) => d.space.map(|(free, total)| (human_size(total), human_size(free))).unwrap_or_default(),
        None => (folder_size_text(tab, e), human_time(e.modified)),
    };
    let selected = tab.selected.contains(&e.path);
    let cursor = i == tab.cursor;
    let dim = e.hidden;
    let strong = selected || cursor;
    let tint = crate::colors::of(&e.name);
    let name = text(if computer::is(&tab.path) { tr(&e.name) } else { shown_name(app, e) })
        .size(theme::TEXT_BODY)
        .wrapping(Wrapping::None)
        .width(Fill)
        .font(if strong { theme::UI_BOLD } else { theme::UI })
        .style(move |t: &Theme| text::Style {
            color: Some(theme::alpha(tint.unwrap_or(theme::tokens(t).ink), if dim { theme::HIDDEN_ALPHA } else { 1.0 })),
        });
    // Na busca, a pasta de cada resultado (relativa à pasta buscada) vai embaixo do nome.
    // Na busca no computador e na Cesta o item pode estar em qualquer lugar: vai a pasta inteira.
    let global = tab.search.as_ref().is_some_and(|(q, _)| crate::global_search::query_of(q).is_some() || q == crate::shelf::QUERY);
    let place = e.path.parent().and_then(|p| if global { Some(p) } else { p.strip_prefix(&tab.path).ok() });
    let name: Element<_> = if let Some((_, draft)) = app.inline_rename.as_ref().filter(|(p, _)| p == &e.path) {
        text_input("", draft)
            .id(crate::app::INLINE_RENAME_INPUT)
            .on_input(Message::InlineRenameChanged)
            .on_submit(Message::InlineRenameSubmit)
            .size(theme::TEXT_BODY)
            .padding([3, 8])
            .width(Fill)
            .style(theme::search_input)
            .into()
    } else {
        match (&tab.search, place) {
            (Some(_), Some(rel)) if !rel.as_os_str().is_empty() => {
                let rel = rel.to_string_lossy().into_owned();
                column![name, text(rel).size(theme::TEXT_XS).font(theme::MONO).wrapping(Wrapping::None).style(theme::ink3)]
                    .width(Fill)
                    .into()
            }
            _ => name.into(),
        }
    };
    // sem quebra de linha o texto passaria por cima das colunas: o recorte o contém
    let name = container(name).width(Fill).clip(true);
    let fitted = app.columns.fitted(app.list_width());
    let cols = &fitted;
    let repo = e.is_dir && tab.repos.contains(&e.path);
    let mut line = Row::new().spacing(10).align_y(Alignment::Center);
    if tab.nest_ok() {
        line = line.push(nest_lead(tab, e, i));
    }
    if app.checkboxes {
        line = line.push(check_box(tab.id, i, selected));
    }
    line = line.push(entry_chip(entry_kind(e, drive), 24.0, dim, repo)).push(name);
    if e.is_link {
        let badge = container(icon(Icon::Link, 12.0, theme::now().hues.iris)).padding([1, 4]).style(|t: &Theme| container::Style {
            background: Some(theme::alpha(theme::tokens(t).hues.iris, 0.14).into()),
            border: iced::border::rounded(5),
            ..Default::default()
        });
        line = line
            .push(tooltip(badge, text(tr("Link simbólico")).size(theme::TEXT_SM), tooltip::Position::Top).padding(6).style(theme::tooltip));
    }
    line = line.push(git_view::marker(tab, &e.path, e.is_dir));
    let lazy = app.extras.get(&e.path).and_then(Option::as_ref);
    for c in cols.order().iter().copied().filter(|&c| cols.shown(c)) {
        let cell: Element<_> = match c {
            Col::Kind => {
                let kind = if drive.is_some() { tr("Disco").into() } else { kind_label(e) };
                text(kind).size(theme::TEXT_SM).width(cols.width(Col::Kind)).wrapping(Wrapping::None).style(theme::ink3).into()
            }
            Col::Size => text(size.clone())
                .font(theme::MONO)
                .size(theme::TEXT_XS)
                .width(cols.width(Col::Size))
                .align_x(Alignment::End)
                .style(theme::ink3)
                .into(),
            Col::Modified => text(when.clone())
                .font(theme::MONO)
                .size(theme::TEXT_XS)
                .width(cols.width(Col::Modified))
                .wrapping(Wrapping::None)
                .style(theme::ink3)
                .into(),
            Col::Created => {
                let t = lazy.map(|x| human_time(x.created)).unwrap_or_default();
                text(t)
                    .font(theme::MONO)
                    .size(theme::TEXT_XS)
                    .width(cols.width(Col::Created))
                    .wrapping(Wrapping::None)
                    .style(theme::ink3)
                    .into()
            }
            Col::Dims => {
                let t = lazy.map(|x| crate::extra_cols::dims_text(x.dims)).unwrap_or_default();
                text(t)
                    .font(theme::MONO)
                    .size(theme::TEXT_XS)
                    .width(cols.width(Col::Dims))
                    .wrapping(Wrapping::None)
                    .style(theme::ink3)
                    .into()
            }
        };
        line = line.push(cell);
    }
    if let Some(spare) = crate::columns::spare(app.list_width()) {
        // o espaçamento da linha (10 px) já faz parte da sobra
        line = line.push(space().width(spare - 10.0));
    }
    let hot = app.hover == Some((tab.id, i)) && !selected && !cursor && !drop_here;
    let cell = container(line).height(app.row_h()).padding([0, 10]).align_y(Alignment::Center).clip(true).style(move |t: &Theme| {
        let s = theme::row(t, selected || drop_here, cursor || drop_here, pane_active);
        if hot {
            theme::hovered(t, s)
        } else {
            s
        }
    });
    // o arraste troca estes avisos pelos dele (ver `drop_zone`)
    drop_zone(app, tab, e, hover_area(tab.id, i, cell))
        .on_press(Message::PressItem { tab: tab.id, index: i })
        .on_right_press(Message::PressItemRight { tab: tab.id, index: i })
        .into()
}

/// Caixa de seleção da linha (preferência `checkboxes`): marca o item sem `Ctrl` nem `Shift`.
fn check_box<'a>(tab: u64, index: usize, on: bool) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if on { icon(Icon::Check, 12.0, Color::WHITE) } else { space().into() };
    let boxed = container(mark).width(18).height(18).align_x(Alignment::Center).align_y(Alignment::Center).style(move |t: &Theme| {
        let k = theme::tokens(t);
        container::Style {
            background: on.then(|| k.hues.iris.into()),
            border: iced::Border { color: if on { k.hues.iris } else { theme::alpha(k.ink, 0.45) }, width: 1.5, radius: 5.0.into() },
            ..Default::default()
        }
    });
    mouse_area(boxed).on_press(Message::ToggleCheck { tab, index }).into()
}

fn grid<'a>(app: &'a App, tab: &'a Tab, pane_active: bool) -> Element<'a, Message> {
    let cols = app.grid_cols();
    let total = tab.view.len();
    let rows_total = total.div_ceil(cols);
    let cell_h = app.cell_h();
    let first_row = ((tab.scroll_y / cell_h).floor() as usize).saturating_sub(2).min(rows_total);
    let end_row = (first_row + (tab.viewport_h / cell_h).ceil() as usize + 4).min(rows_total);
    let mut col = Column::new().push(space().height(first_row as f32 * cell_h));
    for r in first_row..end_row {
        let mut line = Row::new();
        for i in r * cols..((r + 1) * cols).min(total) {
            line = line.push(grid_cell(app, tab, i, pane_active));
        }
        col = col.push(line);
    }
    col = col.push(space().height((rows_total - end_row) as f32 * cell_h));
    scroller(tab, surface(app, tab, col.padding([4, 10]), rows_total as f32 * cell_h + 8.0))
}

/// Rolagem da lista e da grade, que avisa a altura à mostra também quando tudo cabe: sem isso valiam os 600 px iniciais,
/// e num monitor alto o vazio abaixo dos arquivos não aceitava clique nem o retângulo de seleção.
fn scroller<'a>(tab: &Tab, content: Element<'a, Message>) -> Element<'a, Message> {
    let id = tab.id;
    let scroll = scrollable(content)
        .id(tab.scroll_id())
        .on_scroll(move |viewport| Message::Scrolled { tab: id, viewport })
        .direction(thin_vertical())
        .height(Fill)
        .style(theme::scrollbar);
    let sized = move |size| Message::ListSized { tab: id, size };
    sensor(scroll).key(id).on_show(sized).on_resize(sized).into()
}

/// Conteúdo rolável da lista/grade: área vazia que inicia o retângulo de seleção (preenchendo até o
/// fim da janela, para dar onde clicar) e o retângulo desenhado por cima.
fn surface<'a>(app: &'a App, tab: &'a Tab, col: Column<'a, Message>, height: f32) -> Element<'a, Message> {
    let filler = (tab.viewport_h - height).max(0.0);
    let col = col.push(space().height(filler));
    let id = tab.id;
    let mut layer: Element<_> = col.into();
    if let Some(r) = app.band_rect(id) {
        let band = container(space().width(r.width).height(r.height)).style(theme::band);
        layer = stack![layer, container(band).padding(Padding::new(0.0).left(r.x).top(r.y))].into();
    }
    let area = mouse_area(layer).on_press(Message::PressEmpty(id));
    if app.band_rect(id).is_some() || matches!(app.gesture, crate::app::Gesture::Band { tab, .. } if tab == id) {
        area.on_move(move |at| Message::BandMove { tab: id, at }).into()
    } else {
        area.into()
    }
}

/// Área do item que avisa quando o mouse entra e sai.
fn hover_area<'a>(tab: u64, index: usize, content: impl Into<Element<'a, Message>>) -> MouseArea<'a, Message> {
    mouse_area(content).on_enter(Message::Hover { tab, index, over: true }).on_exit(Message::Hover { tab, index, over: false })
}

/// Durante um arraste, passar por cima de uma pasta a marca como destino; arquivo vale a pasta atual.
fn drop_zone<'a>(app: &App, tab: &Tab, e: &Entry, area: MouseArea<'a, Message>) -> MouseArea<'a, Message> {
    if app.dragging().is_none() {
        return area;
    }
    let target = if e.is_dir { e.path.clone() } else { tab.path.clone() };
    // Ao sair, só volta para a pasta atual se este item ainda era o destino: a próxima linha pode já ter
    // marcado o dela na mesma passada de eventos.
    area.on_enter(Message::DragOver(Some(target.clone()))).on_exit(Message::DragLeave { from: target, back: Some(tab.path.clone()) })
}

/// Nome como aparece na lista: sem a extensão quando o usuário as ocultou.
fn shown_name<'a>(app: &App, e: &'a Entry) -> &'a str {
    if app.hide_ext && !e.is_dir {
        stem(&e.name)
    } else {
        &e.name
    }
}

/// "foto.jpg" vira "foto"; ".bashrc" e "arquivo." ficam inteiros, como no Explorer.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[..i],
        _ => name,
    }
}

fn grid_cell<'a>(app: &'a App, tab: &'a Tab, i: usize, pane_active: bool) -> Element<'a, Message> {
    let e = tab.entry_at(i).expect("índice válido");
    let selected = tab.selected.contains(&e.path);
    let cursor = i == tab.cursor;
    let drive = drive_of(app, tab, e);
    let k = entry_kind(e, drive);
    let color = kind_color(k);
    let (dim, repo) = (e.hidden, e.is_dir && tab.repos.contains(&e.path));
    let mode = app.mode();
    let art = mode.art;
    let thumb: Element<_> = match app.thumbs.get(&e.path) {
        // Ícone de programa aparece inteiro; foto e vídeo preenchem o quadro.
        Some(Some(h)) if mode.shape != Shape::Line => image(h.clone())
            .content_fit(if crate::thumbs::program(&e.path) { ContentFit::Contain } else { ContentFit::Cover })
            .width(if mode.shape == Shape::Icon { Fill } else { art.into() })
            .height(art)
            .border_radius(10)
            .opacity(if dim { theme::HIDDEN_ALPHA } else { 1.0 })
            .into(),
        _ if mode.shape == Shape::Line => entry_chip(k, art, dim, repo),
        // Em Ícones o cartão já é a moldura: um segundo quadro tingido em volta da ficha só duplica o fundo.
        _ => container(entry_chip(k, art * 0.48, dim, repo))
            .center_x(if mode.shape == Shape::Icon { Fill } else { art.into() })
            .center_y(art)
            .style(move |_| container::Style {
                background: (mode.shape != Shape::Icon).then(|| theme::alpha(color, if dim { 0.04 } else { 0.08 }).into()),
                border: iced::border::rounded(10),
                ..Default::default()
            })
            .into(),
    };
    let tint = crate::colors::of(&e.name);
    // espaço do nome: abaixo do ícone vale o cartão todo; ao lado, o que sobra depois dele
    let room = app.cell_w() - if mode.shape == Shape::Icon { 24.0 } else { art + 44.0 };
    let label =
        text(middle_ellipsis(if computer::is(&tab.path) { tr(&e.name) } else { shown_name(app, e) }, (room / GRID_CHAR_W) as usize))
            .size(theme::TEXT_SM)
            .width(Fill)
            .align_x(if mode.shape == Shape::Icon { iced::alignment::Horizontal::Center } else { iced::alignment::Horizontal::Left })
            .wrapping(Wrapping::None)
            .font(if selected { theme::UI_BOLD } else { theme::UI })
            .style(move |t: &Theme| text::Style {
                color: Some(theme::alpha(tint.unwrap_or(theme::tokens(t).ink), if dim { theme::HIDDEN_ALPHA } else { 1.0 })),
            });
    let label =
        row![container(label).width(Fill).clip(true), git_view::marker(tab, &e.path, e.is_dir)].spacing(6).align_y(Alignment::Center);
    // Pasta já é dita pelo ícone: repetir "Pasta" abaixo do nome só polui a grade.
    let meta = match drive.and_then(|d| d.space) {
        Some((free, total)) => Some(computer::free_text(free, total)),
        None if e.is_dir => None,
        None => Some(human_size(e.size)),
    };
    let meta = meta.map(|m| Element::from(text(m).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3)));
    let body: Element<_> = match mode.shape {
        Shape::Line => row![thumb, label].spacing(8).align_y(Alignment::Center).into(),
        Shape::Tile => {
            let mut info = column![label].spacing(3);
            if !e.is_dir || drive.is_some() {
                info = info.push(text(kind_label(e)).size(theme::TEXT_XS).style(theme::ink3));
            }
            row![thumb, info.extend(meta)].spacing(10).align_y(Alignment::Center).into()
        }
        Shape::Icon => column![thumb, label].extend(meta).spacing(4).align_x(Alignment::Center).into(),
        Shape::Content => {
            let kind = text(if drive.is_some() { tr("Disco").into() } else { kind_label(e) }).size(theme::TEXT_XS).style(theme::ink3);
            let when = text(human_time(e.modified)).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3);
            row![thumb, column![label, kind].spacing(3).width(Fill), column![when].extend(meta).spacing(3).align_x(Alignment::End)]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
        }
    };
    let hot = app.hover == Some((tab.id, i)) && !selected && !cursor;
    let (pad, radius) = if mode.shape == Shape::Line { ([2, 6], 9.0) } else { ([6, 6], 15.0) };
    let cell = container(body)
        .width(app.cell_w() - 10.0)
        .height(app.cell_h() - if mode.shape == Shape::Line { 4.0 } else { 10.0 })
        .padding(pad)
        .align_y(Alignment::Center)
        .clip(true)
        .style(move |t: &Theme| {
            let mut s = theme::row(t, selected, cursor, pane_active);
            if !selected && !cursor {
                if mode.shape == Shape::Line {
                    s.background = Some(theme::tokens(t).glass_hi.into());
                } else {
                    s = theme::card_rest(t);
                }
            }
            if hot {
                s = theme::hovered(t, s);
            }
            s.border.radius = radius.into();
            s
        });
    let cell = container(cell).padding(if mode.shape == Shape::Line { [2, 5] } else { [5, 5] });
    drop_zone(app, tab, e, hover_area(tab.id, i, cell))
        .on_press(Message::PressItem { tab: tab.id, index: i })
        .on_right_press(Message::PressItemRight { tab: tab.id, index: i })
        .into()
}

/// Corta no meio, preservando o começo e o fim (com a extensão), como o Finder e o Explorer.
fn middle_ellipsis(s: &str, max: usize) -> String {
    let len = s.chars().count();
    let max = max.max(5);
    if len <= max {
        return s.to_string();
    }
    let tail = (max - 1) / 2;
    let head: String = s.chars().take(max - 1 - tail).collect();
    let end: String = s.chars().skip(len - tail).collect();
    format!("{head}…{end}")
}

/// Resumo à direita da barra de comandos: itens, seleção e o tempo de listagem (a barra de status de baixo saiu).
/// Só entra o que cabe em `room`; a pílula git encurta a branch antes de sumir com o resto.
fn status<'a>(app: &App, tab: &'a Tab, room: f32) -> Element<'a, Message> {
    let show_hidden = app.show_hidden;
    let count = if tab.view.len() == 1 { tr("1 item").to_string() } else { tr("{} itens").replace("{}", &human_count(tab.view.len())) };
    let mut parts = vec![count];
    if !tab.filter.is_empty() {
        let total = tab.entries.len().saturating_sub(if show_hidden { 0 } else { tab.tally.hidden });
        parts[0] = tr("{} de {} itens").replacen("{}", &human_count(tab.view.len()), 1).replacen("{}", &human_count(total), 1);
    }
    if !tab.selected.is_empty() {
        let bytes = tab.tally.selected_bytes;
        parts.push(format!("{}, {}", arbor_core::count_of(tab.selected.len(), tr("selecionado"), tr("selecionados")), human_size(bytes)));
    }
    if tab.loading {
        parts.push(tr("lendo… {}").replace("{}", &human_count(tab.entries.len())));
    }
    // sem o `git` instalado a pílula não aparece; a branch lida do .git/HEAD fica como reserva
    if let (None, Some(b)) = (&tab.git, &tab.branch) {
        parts.push(format!("⎇ {b}"));
    }
    if app.sync_nav && app.dual {
        parts.push(tr("⇄ sincronizado").into());
    }
    // O modo aparece ao trocar com Ctrl+roda, como o Explorer mostra o botão de visualização ativo.
    if tab.grid {
        parts.push(app.mode().name.to_string());
    }
    let summary = parts.join("  ·  ");
    let latency = latency_label(tab);
    // ordem de prioridade: pílula git, ocultos, resumo, latência e por último o link do remoto
    let branch_max = [28, 20, 14].into_iter().find(|&m| git_view::pill_width(tab, m).is_none_or(|w| w + 8.0 <= room)).unwrap_or(10);
    let [_, hidden, summary_on, latency_on, remote] = fit(
        room,
        [
            git_view::pill_width(tab, branch_max),
            git_view::hidden_width(tab),
            Some(text_w(&summary, theme::TEXT_SM, false)),
            latency.as_ref().map(|(l, _)| 16.0 + text_w(l, theme::TEXT_XS, true)),
            git_view::remote_width(tab),
        ],
    );

    let mut r = Row::new().spacing(8).align_y(Alignment::Center);
    r = r.push(git_view::pill(tab, branch_max));
    if remote {
        r = r.push(git_view::remote(tab));
    }
    if hidden {
        r = r.push(git_view::hidden(tab, show_hidden));
    }
    if summary_on {
        r = r.push(text(summary).size(theme::TEXT_SM).style(theme::ink3).wrapping(Wrapping::None));
    }
    if let (true, Some((label, slow))) = (latency_on, latency) {
        r = r.push(latency_badge(label, slow));
    }
    r.into()
}

/// "›" entre os degraus: clicar lista as subpastas daquele nível, como no Explorer.
fn chevron<'a>(dir: PathBuf) -> Element<'a, Message> {
    button(text("›").size(theme::TEXT_SM).style(theme::ink3))
        .padding([4, 4])
        .on_press(Message::JumpOpen { kind: JumpKind::Children, dir: Some(dir) })
        .style(theme::ghost)
        .into()
}

fn crumb<'a>(tab: u64, label: String, path: PathBuf, last: bool) -> Element<'a, Message> {
    let label = text(label).size(theme::TEXT_BODY).wrapping(Wrapping::None).font(if last { theme::UI_BOLD } else { theme::UI });
    let menu = Message::AddressMenu { tab, path: path.clone() };
    let b = button(label).padding([4, 7]).on_press(Message::NavigateIn { tab, path }).style(move |t: &Theme, s| {
        let mut st = theme::ghost(t, s);
        if last {
            st.text_color = theme::tokens(t).ink;
        } else if s == button::Status::Active {
            st.text_color = theme::tokens(t).ink3;
        }
        st
    });
    // botão direito num degrau age sobre aquela pasta, como no Explorer
    mouse_area(b).on_right_press(menu).into()
}

/// Gráfico de velocidade da cópia: uma barra por meio segundo, escala pelo pico.
fn speed_graph(history: &std::collections::VecDeque<f64>) -> Option<Element<'_, Message>> {
    let peak = history.iter().copied().fold(0.0, f64::max);
    if history.len() < 2 || peak <= 0.0 {
        return None;
    }
    const H: f32 = 16.0;
    let bars = history.iter().map(|&v| {
        let h = (v / peak) as f32 * H;
        container(space()).width(2).height(h.max(1.0)).style(|t: &Theme| container::Style {
            background: Some(theme::alpha(theme::tokens(t).accent, 0.7).into()),
            ..Default::default()
        })
    });
    Some(Row::with_children(bars.map(Element::from)).spacing(1).height(H).align_y(Alignment::End).into())
}

// ---------- avisos: operações, atualização, mensagens e fps, num cartão flutuante só quando há algo ----------

fn notices(app: &App) -> Option<Element<'_, Message>> {
    if app.jobs.is_empty()
        && app.cards.items.is_empty()
        && app.toast.is_none()
        && app.fps.is_none()
        && matches!(app.update, UpdateState::Idle)
    {
        return None;
    }
    let mut col = Column::new().spacing(8);
    for job in &app.jobs {
        let pct = if job.total > 0 { job.done as f32 / job.total as f32 } else { 0.0 };
        let detail = if job.queued {
            tr("na fila").to_string()
        } else if job.paused {
            trf("pausado  {}", &[&job.current])
        } else if job.total > 1000 {
            // Como o Explorer: velocidade e tempo restante junto do total.
            let speed = job.rate.per_sec().map(|v| format!("  {}/s", human_size(v as u64))).unwrap_or_default();
            let eta = job.rate.eta(job.done, job.total).map(|d| format!(" · {}", crate::app::rate::human_eta(d))).unwrap_or_default();
            {
                let sizes = trf("{} de {}", &[&human_size(job.done), &human_size(job.total)]);
                format!("{sizes}{speed}{eta}  {}", job.current)
            }
        } else {
            job.current.clone()
        };
        let actions = row![
            speed_graph(&job.rate.history),
            text(detail).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3).width(Fill).wrapping(Wrapping::None),
            (!job.queued).then(|| {
                button(text(if job.paused { tr("Continuar") } else { tr("Pausar") }).size(theme::TEXT_XS))
                    .padding([3, 9])
                    .on_press(Message::PauseJob(job.id))
                    .style(theme::ghost)
            }),
            button(text(if job.queued { tr("Tirar da fila") } else { tr("Cancelar") }).size(theme::TEXT_XS))
                .padding([3, 9])
                .on_press(Message::CancelJob(job.id))
                .style(theme::ghost),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        col = col.push(
            column![
                text(job.label.as_str()).font(theme::UI_BOLD).size(theme::TEXT_SM).wrapping(Wrapping::None),
                progress_bar(0.0..=1.0, pct).length(Fill).girth(5).style(theme::progress),
                actions
            ]
            .spacing(5),
        );
    }
    for c in &app.cards.items {
        let err = c.error;
        let head = text(c.text.as_str())
            .size(theme::TEXT_SM)
            .width(Fill)
            .style(move |th: &Theme| if err { theme::danger(th) } else { theme::ink2(th) });
        let mut line = row![head].spacing(6).align_y(Alignment::Center);
        if c.undo {
            line = line.push(
                button(text(tr("Desfazer")).size(theme::TEXT_XS)).padding([3, 9]).on_press(Message::CardUndo(c.id)).style(theme::ghost),
            );
        }
        line = line.push(button(text("✕").size(theme::TEXT_XS)).padding([3, 7]).on_press(Message::CardDismiss(c.id)).style(theme::ghost));
        let mut card = Column::new().spacing(2).push(line);
        if !c.detail.is_empty() {
            card = card.push(text(c.detail.as_str()).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3));
        }
        col = col.push(card);
    }
    if let Some(u) = update_banner(app) {
        col = col.push(u);
    }
    if let Some(t) = &app.toast {
        let err = t.error;
        col = col.push(
            text(t.text.as_str()).size(theme::TEXT_SM).style(move |th: &Theme| if err { theme::danger(th) } else { theme::ink2(th) }),
        );
    }
    if let Some(fps) = &app.fps {
        let (frames, worst) = fps.stats();
        let slow = worst > 16.7;
        let label = format!("{frames} fps · pior {worst:.1} ms");
        col = col.push(
            container(text(label).font(theme::MONO).size(theme::TEXT_XS)).padding([3, 8]).style(move |t: &Theme| theme::latency(t, slow)),
        );
    }
    let card = opaque(container(col).padding([10, 12]).width(380).style(|t: &Theme| {
        let mut s = theme::glass(t, false);
        s.background = Some(theme::tokens(t).surface.into());
        s.border = iced::Border { color: theme::tokens(t).stroke_hi, width: 1.0, radius: 12.0.into() };
        // cartão flutuante: sombra curta e difusa para destacar do conteúdo por trás
        s.shadow = iced::Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.35), offset: iced::Vector::new(0.0, 10.0), blur_radius: 30.0 };
        s
    }));
    // sobe 12 px ao aparecer
    let rise = 12.0 * (1.0 - app.motion.notices(Instant::now()));
    let place = Padding::new(14.0).bottom(14.0 - rise).top(14.0 + rise);
    Some(container(card).align_right(Fill).align_bottom(Fill).padding(place).into())
}

fn update_banner(app: &App) -> Option<Element<'_, Message>> {
    let content: Element<_> = match &app.update {
        UpdateState::Idle => return None,
        // empilhado: no cartão de 380 px título, versão e os dois botões não cabem numa linha só
        UpdateState::Available(u) => column![
            row![
                icon(Icon::Bolt, 15.0, theme::now().hues.ice),
                column![
                    text(trf("arbor {} disponível", &[&u.version])).font(theme::UI_BOLD).size(theme::TEXT_BODY),
                    text(trf("você usa a {}", &[&update::CURRENT])).size(theme::TEXT_SM).style(theme::ink3),
                ]
                .spacing(1)
                .width(Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                space().width(Fill),
                button(text(tr("Depois")).size(theme::TEXT_SM)).padding([5, 10]).on_press(Message::UpdateDismiss).style(theme::ghost),
                button(text(tr("Atualizar e reiniciar")).font(theme::UI_BOLD).size(theme::TEXT_SM))
                    .padding([5, 12])
                    .on_press(Message::UpdateInstall)
                    .style(theme::primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(6)
        .into(),
        UpdateState::Working(p) => {
            let (label, pct) = match p {
                Progress::Downloading { received, total: Some(t) } => {
                    (trf("Baixando {} de {}", &[&human_size(*received), &human_size(*t)]), *received as f32 / (*t).max(1) as f32)
                }
                Progress::Downloading { received, total: None } => (trf("Baixando {}", &[&human_size(*received)]), 0.0),
                Progress::Verifying => (tr("Conferindo SHA-256…").into(), 1.0),
                Progress::Ready => (tr("Atualização instalada").into(), 1.0),
                Progress::Failed(e) => (e.clone(), 0.0),
            };
            let ready = matches!(p, Progress::Ready);
            let action = if ready {
                button(text(tr("Reiniciar agora")).font(theme::UI_BOLD).size(theme::TEXT_SM))
                    .padding([5, 12])
                    .on_press(Message::UpdateRestart)
                    .style(theme::primary)
            } else {
                button(text(tr("Cancelar")).size(theme::TEXT_SM)).padding([5, 10]).on_press(Message::UpdateDismiss).style(theme::ghost)
            };
            row![
                icon(Icon::Download, 15.0, theme::now().hues.ice),
                text(label).size(theme::TEXT_SM).width(Length::FillPortion(2)),
                progress_bar(0.0..=1.0, pct).length(Length::FillPortion(3)).girth(5).style(theme::progress),
                action
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        }
    };
    Some(
        container(content)
            .padding([6, 10])
            .style(|t: &Theme| {
                let k = theme::tokens(t);
                iced::widget::container::Style {
                    background: Some(theme::alpha(k.accent, 0.07).into()),
                    border: iced::Border { color: theme::alpha(k.accent, 0.3), width: 1.0, radius: 12.0.into() },
                    ..Default::default()
                }
            })
            .into(),
    )
}

// ---------- sobreposições ----------

fn open_with_sheet<'a>(file: &'a Path, apps: Option<&'a [crate::open_with::AppEntry]>) -> Element<'a, Message> {
    let fname = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| file.display().to_string());
    let head = row![
        icon(Icon::Link, 16.0, theme::now().accent),
        column![
            text(tr("Abrir com…")).font(theme::DISPLAY).size(theme::TEXT_TITLE),
            text(fname).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None),
        ]
        .spacing(2)
        .width(Fill),
        close_gap(),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let list: Element<_> = match apps {
        None => container(text(tr("Carregando…")).size(theme::TEXT_BODY).style(theme::ink3)).padding([12, 4]).into(),
        Some([]) => container(text(tr("Nenhum aplicativo encontrado")).size(theme::TEXT_BODY).style(theme::ink3)).padding([12, 4]).into(),
        Some(items) => {
            let mut col = Column::new().spacing(2);
            for a in items {
                let mut r = row![
                    icon(Icon::File, 14.0, if a.mime_match { theme::now().accent } else { theme::now().ink2 }),
                    text(a.name.as_str()).size(theme::TEXT_BODY).wrapping(Wrapping::None).width(Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center);
                if a.mime_match {
                    r = r.push(container(text(tr("Recomendado")).size(theme::TEXT_XS).style(theme::accent)).padding([1, 6]).style(
                        |t: &Theme| container::Style {
                            background: Some(theme::alpha(theme::tokens(t).accent, 0.14).into()),
                            border: iced::border::rounded(5),
                            ..Default::default()
                        },
                    ));
                }
                let btn = button(r)
                    .width(Fill)
                    .padding([6, 10])
                    .on_press(Message::OpenWithRun { file: file.to_path_buf(), exec: a.exec.clone() })
                    .style(|t: &Theme, s| theme::place(t, s, false));
                col = col.push(btn);
            }
            container(scrollable(col).style(theme::scrollbar)).max_height(280.0).into()
        }
    };

    let footer = row![
        button(text(tr("Digitar comando…")).size(theme::TEXT_SM)).on_press(Message::OpenWithManual).padding([6, 12]).style(theme::ghost),
        space().width(Fill),
        button(text(tr("Cancelar")).size(theme::TEXT_SM)).on_press(Message::CloseOverlay).padding([6, 12]).style(theme::ghost),
    ]
    .align_y(Alignment::Center);

    sheet(column![head, separator(), list, separator(), footer].spacing(12), 480.0)
}

fn overlay(app: &App) -> Option<Element<'_, Message>> {
    // entrada: o véu escurece e o cartão sobe alguns pixels até o lugar
    let t = app.motion.overlay(Instant::now());
    let lift = 14.0 * (1.0 - t);
    let card: Element<_> = match &app.overlay {
        Overlay::None => return None,
        Overlay::Palette { query, selected } => {
            let card = palette(app, query, *selected);
            return Some(
                stack![
                    scrim(t),
                    container(opaque(card)).center_x(Fill).padding(Padding::new(0.0).top(finder_top(app.window.height) + lift))
                ]
                .into(),
            );
        }
        Overlay::Frecent { query, selected } => {
            let card = jump(app, query, *selected);
            return Some(
                stack![
                    scrim(t),
                    container(opaque(card)).center_x(Fill).padding(Padding::new(0.0).top(finder_top(app.window.height) + lift))
                ]
                .into(),
            );
        }
        Overlay::DiskUsage { dir, nodes } => disk_view::sheet(dir, nodes.as_deref()),
        Overlay::Settings { tab } => settings_view::sheet(*tab, app.window),
        Overlay::Properties { path, props, preview } => props_view::sheet(path, props.as_deref(), preview.as_ref()),
        Overlay::Git => git_view::sheet(app),
        Overlay::OpenWith { file, apps } => open_with_sheet(file, apps.as_deref()),
        Overlay::Prompt { kind, value } => {
            let input = text_input("", value)
                .id(PROMPT_INPUT)
                .on_input(Message::PromptChanged)
                .on_submit(Message::PromptSubmit)
                .padding(10)
                .size(theme::TEXT_BODY)
                .style(theme::input);
            let suggestions = suggestions(app, *kind);
            let hint: Option<Element<_>> = match kind {
                PromptKind::BatchRename => Some(batch_hint(app, value)),
                PromptKind::GoTo => Some(verb_hint(value)),
                _ => None,
            };
            sheet(
                column![
                    row![text(tr(kind.title())).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill), close_gap()],
                    input,
                    suggestions,
                    hint,
                    row![
                        kbd("Enter".into()),
                        text(tr("confirma")).size(theme::TEXT_SM).style(theme::ink3),
                        kbd("Tab".into()),
                        text(tr("completa")).size(theme::TEXT_SM).style(theme::ink3),
                        kbd("Esc".into()),
                        text(tr("cancela")).size(theme::TEXT_SM).style(theme::ink3)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                ]
                .spacing(12),
                460.0,
            )
        }
        Overlay::Preview { path, content, raw } => preview(app, path, content.as_ref(), *raw),
        Overlay::Diff(pair) => diff_view::sheet(app, pair),
        Overlay::Conflict { clashes, .. } => conflict_sheet(clashes),
        Overlay::Menu(m) => return Some(menu_view::menu(app, m)),
        Overlay::Jump(j) => return Some(menu_view::jump(app, j)),
        Overlay::DropChoice { paths, dest } => {
            let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dest.display().to_string());
            let choice = |label: &'static str, action: crate::app::DropAction, primary: bool| {
                button(text(tr(label)).size(theme::TEXT_BODY).width(Fill))
                    .padding([8, 14])
                    .width(Fill)
                    .on_press(Message::DropChoose(action))
                    .style(if primary { theme::primary } else { theme::ghost })
            };
            sheet(
                column![
                    row![text(tr("Soltar aqui")).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill), close_gap()],
                    text(format!("{} → {name}", paths.len())).size(theme::TEXT_SM).style(theme::ink3),
                    choice("Copiar aqui", crate::app::DropAction::Copy, true),
                    choice("Mover aqui", crate::app::DropAction::Move, false),
                    choice("Criar atalho aqui", crate::app::DropAction::Shortcut, false),
                    row![
                        space().width(Fill),
                        button(text(tr("Cancelar")).size(theme::TEXT_BODY))
                            .padding([7, 14])
                            .on_press(Message::CloseOverlay)
                            .style(theme::ghost)
                    ],
                ]
                .spacing(8),
                380.0,
            )
        }
        Overlay::Confirm { text: question, action } => sheet(
            column![
                row![text(tr("Confirmar")).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill), close_gap()],
                text(question.as_str()).size(theme::TEXT_BODY),
                row![
                    space().width(Fill),
                    button(text(tr("Cancelar")).size(theme::TEXT_BODY))
                        .padding([7, 14])
                        .on_press(Message::CloseOverlay)
                        .style(theme::ghost),
                    button(text(tr(action.verb())).size(theme::TEXT_BODY))
                        .padding([7, 14])
                        .on_press(Message::Confirmed)
                        .style(if action.destroys() { theme::destructive } else { theme::primary }),
                ]
                .spacing(8)
            ]
            .spacing(14),
            420.0,
        ),
    };
    Some(stack![scrim(t), center(opaque(card)).padding(Padding::new(40.0).top(40.0 + 2.0 * lift))].into())
}

/// Espaço que o cabeçalho de um modal deixa livre para o botão de fechar.
fn close_gap<'a>() -> Element<'a, Message> {
    space().width(28).into()
}

/// Já existe item com o mesmo nome no destino: compara os dois lados e o usuário escolhe uma regra para todos.
fn conflict_sheet(clashes: &[crate::clash::Clash]) -> Element<'_, Message> {
    let n = clashes.len();
    let title = match clashes {
        [one] => trf("\"{}\" já existe no destino", &[&shorten(&one.name, 40)]),
        _ => trf("{} itens já existem no destino", &[&n]),
    };
    let side = |label: &'static str, info: String| {
        row![
            text(tr(label)).size(theme::TEXT_SM).style(theme::ink3).width(58),
            text(info).size(theme::TEXT_SM).font(theme::MONO).style(theme::ink2)
        ]
        .spacing(6)
    };
    let shown: Vec<Element<_>> = clashes
        .iter()
        .take(4)
        .map(|c| {
            let newer = c.source_newer();
            let older = !newer && !c.same() && c.source.modified.is_some() && c.dest.modified.is_some();
            let same = c.same().then(|| text(tr("mesmo tamanho e data")).size(theme::TEXT_XS).style(theme::ink3));
            column![
                row![text(shorten(&c.name, 52)).size(theme::TEXT_BODY), same].spacing(8).align_y(Alignment::Center),
                side("De", crate::clash::describe(&c.source, newer)),
                side("Para", crate::clash::describe(&c.dest, older)),
            ]
            .spacing(1)
            .into()
        })
        .collect();
    let more = (n > 4).then(|| text(trf("… e mais {}", &[&(n - 4)])).size(theme::TEXT_SM).style(theme::ink3));
    let choice = |label: &'static str, key: &'static str, msg: Message| {
        button(row![kbd(key.to_string()), text(tr(label)).size(theme::TEXT_BODY)].spacing(8).align_y(Alignment::Center))
            .padding([6, 12])
            .on_press(msg)
            .style(theme::ghost)
    };
    use arbor_core::ops::Conflict;
    sheet(
        column![
            row![text(title).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill), close_gap()],
            column(shown).spacing(8),
            more,
            text(tr("Substituir manda o que já existe para a lixeira. Manter os dois cria \"nome (2)\". Só os mais novos substitui onde a origem é mais recente e pula o resto."))
                .size(theme::TEXT_SM)
                .style(theme::ink3),
            // Em alemão e francês as quatro escolhas não cabem numa linha: elas quebram, e o Cancelar fica no canto.
            row![
                row![
                choice("Substituir", "S", Message::ResolveConflict(Some(Conflict::Replace))),
                choice("Pular", "P", Message::ResolveConflict(Some(Conflict::Skip))),
                choice("Manter os dois", "M", Message::ResolveConflict(Some(Conflict::KeepBoth))),
                choice("Só os mais novos", "N", Message::KeepNewer),
                ]
                .spacing(4)
                .width(Fill)
                .wrap()
                .vertical_spacing(4),
                choice("Cancelar", "Esc", Message::ResolveConflict(None)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
        ]
        .spacing(12),
        660.0,
    )
}

/// Abaixo do "Ir para": o que o Enter fará se o texto começa com um prefixo, ou a lista de prefixos se ainda é um caminho.
fn verb_hint(value: &str) -> Element<'_, Message> {
    let best = value.trim().strip_prefix('>').and_then(|q| App::palette_items(q.trim()).first().map(|c| c.label()));
    let line = crate::address_verbs::hint(value, best).unwrap_or_else(|| tr(crate::address_verbs::HELP).to_string());
    text(line).size(theme::TEXT_SM).style(theme::ink3).into()
}

/// Pastas sugeridas abaixo da caixa "Ir para"; clique ou Tab completa.
fn suggestions(app: &App, kind: PromptKind) -> Element<'_, Message> {
    if kind != PromptKind::GoTo || app.suggest.items.is_empty() {
        return space().height(0).into();
    }
    let mut col = Column::new().spacing(1);
    for (i, p) in app.suggest.items.iter().enumerate() {
        let hot = app.suggest.selected == Some(i);
        let label = row![
            icon(Icon::Folder, 14.0, theme::now().hues.ice),
            text(p.to_string_lossy().into_owned()).size(theme::TEXT_BODY).wrapping(Wrapping::None)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        col = col.push(
            button(label)
                .width(Fill)
                .padding([5, 8])
                .on_press(Message::SuggestPick(i))
                .style(move |t: &Theme, s| theme::place(t, if hot { button::Status::Hovered } else { s }, hot)),
        );
    }
    col.into()
}

/// Etiqueta que segue o mouse no arraste: quantos itens e o que vai acontecer ao soltar.
fn drag_ghost(app: &App) -> Option<Element<'_, Message>> {
    let (paths, at, over) = app.dragging()?;
    let what = if paths.len() == 1 { shorten(&paths[0].file_name()?.to_string_lossy(), 28) } else { crate::i18n::items(paths.len()) };
    let action = match over {
        Some(dest) if crate::pins::is_drop(dest) => tr("Fixar na barra lateral").to_string(),
        Some(dest) if crate::app::drag_valid(paths, dest) => {
            let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dest.display().to_string());
            trf(if app.drag_copies(paths, dest) { "Copiar para {}" } else { "Mover para {}" }, &[&name])
        }
        _ => tr("Solte numa pasta").to_string(),
    };
    let tag = container(
        column![text(what).size(theme::TEXT_BODY).font(theme::UI_BOLD), text(action).size(theme::TEXT_SM).style(theme::ink2)].spacing(2),
    )
    .padding([6, 10])
    .style(theme::tooltip);
    Some(container(tag).padding(Padding::new(0.0).left(at.x + 14.0).top(at.y + 14.0)).into())
}

/// Ajuda e prévia ao vivo da renomeação em lote.
fn batch_hint<'a>(app: &'a App, value: &str) -> Element<'a, Message> {
    let help = text(tr("{name} nome · {n} ou {n:3} contador · {ext} extensão · {date} data · {upper} {lower} · antigo => novo"))
        .size(theme::TEXT_SM)
        .style(theme::ink3);
    let preview: Element<_> = match app.batch_preview(value) {
        Ok((n, pairs)) => {
            let rows = pairs.into_iter().map(|(from, to)| {
                row![
                    text(shorten(&from, 28)).size(theme::TEXT_SM).font(theme::MONO).style(theme::ink3).width(Fill),
                    text("→").size(theme::TEXT_SM).style(theme::ink3),
                    text(shorten(&to, 28)).size(theme::TEXT_SM).font(theme::MONO).width(Fill)
                ]
                .spacing(8)
                .into()
            });
            let more = (n > 6).then(|| text(trf("… e mais {}", &[&(n - 6)])).size(theme::TEXT_SM).style(theme::ink3));
            column![
                text(if n == 1 { tr("1 item muda de nome").to_string() } else { trf("{} itens mudam de nome", &[&n]) })
                    .size(theme::TEXT_SM),
                column(rows).spacing(3),
                more
            ]
            .spacing(6)
            .into()
        }
        Err(e) => text(e).size(theme::TEXT_SM).style(theme::danger).into(),
    };
    column![help, preview].spacing(8).into()
}

fn scrim<'a>(t: f32) -> Element<'a, Message> {
    mouse_area(container(space()).width(Fill).height(Fill).style(move |th: &Theme| theme::scrim(th, t)))
        .on_press(Message::CloseOverlay)
        .into()
}

/// Filete entre dois painéis; puxar redimensiona. A alça tem o vidro dos vizinhos, senão o fundo escuro
/// da janela aparece dos dois lados do filete e ele vira uma faixa grossa.
fn split<'a>(on_press: Message) -> Element<'a, Message> {
    let line = container(space().width(1).height(Fill)).style(theme::split_line);
    mouse_area(container(line).center_x(SPLIT_W).height(Fill).style(|t| theme::glass(t, false)))
        .on_press(on_press)
        .interaction(iced::mouse::Interaction::ResizingHorizontally)
        .into()
}

/// Distância do topo da paleta e do Ctrl+K: menor em janela baixa, onde cada linha conta.
fn finder_top(window_h: f32) -> f32 {
    (window_h * 0.15).clamp(24.0, 90.0)
}

/// Linhas da paleta e do Ctrl+K que cabem com o campo e o rodapé à mostra (12 numa janela normal).
fn finder_rows(window_h: f32) -> usize {
    const ROW: f32 = 36.0;
    /// Campo, dois filetes, rodapé, espaços entre eles, borda do cartão e um respiro até o fim da janela.
    const CHROME: f32 = 172.0;
    (((window_h - finder_top(window_h) - CHROME) / ROW).floor() as usize).clamp(3, 12)
}

/// Ctrl+K: pastas frequentes, filtradas pelo que se digita.
fn jump<'a>(app: &'a App, query: &'a str, selected: usize) -> Element<'a, Message> {
    let input = text_input(tr("Parte do nome de uma pasta que você já visitou…"), query)
        .id(JUMP_INPUT)
        .on_input(Message::JumpQuery)
        .on_submit(Message::JumpRun(usize::MAX))
        .padding(Padding::from([12, 14]).left(42.0))
        .size(theme::TEXT_TITLE)
        .style(|t, s| {
            let mut st = theme::input(t, s);
            st.border.width = 0.0;
            st
        });
    let input =
        stack![input, container(icon(Icon::Folder, 18.0, theme::now().hues.ice)).padding(Padding::new(0.0).left(14.0)).center_y(Fill)];
    let items = app.jump_view();
    let mut list = Column::new().spacing(2);
    if items.is_empty() {
        list = list
            .push(container(text(tr("Nenhuma pasta visitada combina ainda")).size(theme::TEXT_BODY).style(theme::ink3)).padding([8, 12]));
    }
    let rows = finder_rows(app.window.height);
    for (i, dir) in items.into_iter().enumerate().skip(selected.saturating_sub(rows - 1)).take(rows) {
        let active = i == selected;
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.to_string_lossy().into_owned());
        let parent = dir.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let line = row![
            text(name).size(theme::TEXT_BODY),
            text(shorten(&parent, 60)).size(theme::TEXT_XS).font(theme::MONO).style(theme::ink3).width(Fill).wrapping(Wrapping::None)
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        list = list.push(
            button(line).width(Fill).padding([8, 12]).on_press(Message::JumpRun(i)).style(move |t: &Theme, s| theme::place(t, s, active)),
        );
    }
    let foot = row![
        kbd("↑".into()),
        kbd("↓".into()),
        text(tr("navegar")).size(theme::TEXT_XS).style(theme::ink3),
        kbd("Enter".into()),
        text(tr("abrir")).size(theme::TEXT_XS).style(theme::ink3),
        kbd("Esc".into()),
        text(tr("fechar")).size(theme::TEXT_XS).style(theme::ink3)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    sheet(column![container(input).height(48).padding(Padding::ZERO.right(30.0)), separator(), list, separator(), foot].spacing(10), 640.0)
}

fn palette<'a>(app: &'a App, query: &'a str, selected: usize) -> Element<'a, Message> {
    let input = text_input(tr("Comando, ação ou atalho…"), query)
        .id(PALETTE_INPUT)
        .on_input(Message::PaletteQuery)
        .on_submit(Message::PaletteRun(usize::MAX))
        .padding(Padding::from([12, 14]).left(42.0))
        .size(theme::TEXT_TITLE)
        .style(|t, s| {
            let mut st = theme::input(t, s);
            st.border.width = 0.0;
            st
        });
    let input =
        stack![input, container(icon(Icon::Bolt, 18.0, theme::now().hues.ice)).padding(Padding::new(0.0).left(14.0)).center_y(Fill)];
    let mut list = Column::new().spacing(2);
    let rows = finder_rows(app.window.height);
    let start = selected.saturating_sub(rows - 1);
    for (i, cmd) in app.palette_view().into_iter().enumerate().skip(start).take(rows) {
        let active = i == selected;
        let sc = cmd.shortcut();
        let mut line = row![text(cmd.label()).size(theme::TEXT_BODY).width(Fill)].align_y(Alignment::Center);
        if !sc.is_empty() {
            line = line.push(kbd(sc));
        }
        // Um destaque só: passar o mouse move a seleção (como as setas), em vez de pintar uma segunda linha.
        let b = button(line).width(Fill).padding([8, 12]).on_press(Message::PaletteRun(i)).style(move |t: &Theme, s| {
            let s = if s == button::Status::Hovered { button::Status::Active } else { s };
            theme::place(t, s, active)
        });
        list = list.push(mouse_area(b).on_enter(Message::PaletteHover(i)));
    }
    let foot = row![
        kbd("↑".into()),
        kbd("↓".into()),
        text(tr("navegar")).size(theme::TEXT_XS).style(theme::ink3),
        kbd("Enter".into()),
        text(tr("executar")).size(theme::TEXT_XS).style(theme::ink3),
        kbd("Esc".into()),
        text(tr("fechar")).size(theme::TEXT_XS).style(theme::ink3)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    sheet(column![container(input).height(48).padding(Padding::ZERO.right(30.0)), separator(), list, separator(), foot].spacing(10), 640.0)
}

fn preview<'a>(app: &'a App, path: &'a Path, content: Option<&'a Preview>, raw: bool) -> Element<'a, Message> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let max_h = (app.window.height - 160.0).max(200.0);
    // margem de 80 px de cada lado, ou só a do modal (40 px) em janela estreita
    let max_w = (app.window.width - 160.0).max((app.window.width - 80.0).min(640.0)).clamp(300.0, 1400.0);
    // cabeçalho de duas linhas, rodapé de atalhos e os respiros entre eles
    let chrome_h = 112.0;
    // janela baixa demais: a tira roubaria o espaço da própria prévia
    let strip = filmstrip_view::view(app).filter(|_| max_h - chrome_h - filmstrip_view::HEIGHT >= 240.0);
    let body_h = max_h - chrome_h - if strip.is_some() { filmstrip_view::HEIGHT + 14.0 } else { 0.0 };
    // o mini player pode estar tocando outro arquivo: a prévia só mostra o que é dela
    let playing = app.playing.as_ref().filter(|p| p.path == path);
    let body = preview_view::body(content, body_h, &theme(app), playing);
    let tab = app.tab();
    let entry = tab.current().filter(|e| e.path == path);
    let chip = entry.map(|e| entry_chip(entry_kind(e, None), 38.0, false, false));
    let sub = entry.map_or_else(String::new, |e| {
        let mut parts = vec![kind_label(e)];
        if !e.is_dir {
            parts.push(human_size(e.size));
        }
        if tab.view.len() > 1 {
            parts.push(format!("{} / {}", tab.cursor + 1, tab.view.len()));
        }
        parts.join("  ·  ")
    });
    let mut c = column![preview_view::title(chip, name, sub, raw, content), body].spacing(14);
    if let Some(strip) = strip {
        c = c.push(strip);
    }
    sheet(c.push(preview_view::hints()), max_w)
}

/// Cartão de modal, sempre com o botão de fechar no canto superior direito.
fn sheet<'a>(content: impl Into<Element<'a, Message>>, width: f32) -> Element<'a, Message> {
    let x = button(icon(Icon::WinClose, 12.0, theme::now().ink2)).padding(6).on_press(Message::CloseOverlay).style(theme::ghost);
    let x = tooltip(x, text(tr("Fechar")).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip);
    let content = stack![content.into(), container(x).align_right(Fill).padding(Padding::ZERO.top(-6.0).right(-6.0))];
    container(content).padding(18).max_width(width).style(theme::sheet).into()
}

fn separator<'a>() -> Element<'a, Message> {
    container(space())
        .width(Fill)
        .height(1)
        .style(|t: &Theme| iced::widget::container::Style { background: Some(theme::tokens(t).stroke.into()), ..Default::default() })
        .into()
}

fn separator_v<'a>() -> Element<'a, Message> {
    container(space())
        .width(1)
        .height(18)
        .style(|t: &Theme| iced::widget::container::Style { background: Some(theme::tokens(t).stroke.into()), ..Default::default() })
        .into()
}

// ---------- peças pequenas ----------

fn thin_horizontal() -> scrollable::Direction {
    scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(2).scroller_width(2))
}

fn thin_vertical() -> scrollable::Direction {
    scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(6).scroller_width(6).margin(2))
}

fn kbd<'a>(label: String) -> Element<'a, Message> {
    container(text(label).font(theme::MONO).size(theme::TEXT_XS)).padding([1, 6]).style(theme::kbd).into()
}

fn icon_button<'a>(ic: Icon, cmd: Cmd, msg: Message) -> Element<'a, Message> {
    let b = button(icon(ic, 15.0, theme::now().ink2)).padding([5, 7]).on_press(msg).style(theme::ghost);
    let sc = cmd.shortcut();
    let tip = if sc.is_empty() { cmd.label().to_string() } else { format!("{}  {sc}", cmd.label()) };
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
}

fn fmt_ms(ms: f64) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// Em "Este Computador", as entradas que são discos (e só elas) ganham ícone e colunas de disco.
fn drive_of<'a>(app: &'a App, tab: &Tab, e: &Entry) -> Option<&'a Drive> {
    computer::is(&tab.path).then(|| app.drives.iter().find(|d| d.path == e.path)).flatten()
}

fn entry_kind(e: &Entry, drive: Option<&Drive>) -> Kind {
    drive.map_or_else(|| kind(e), |d| Kind::Drive(d.media))
}

/// Ícone e cor de cada tipo de unidade, como o Explorer distingue sistema, USB, DVD e rede.
pub(crate) fn drive_look(m: Media) -> (Icon, Color) {
    match m {
        Media::System => (Icon::DriveSystem, theme::now().hues.ice),
        Media::Fixed => (Icon::Drive, theme::now().hues.steel),
        Media::Usb => (Icon::Usb, theme::now().hues.amber),
        Media::Optical => (Icon::Disc, theme::now().hues.rose),
        Media::Network => (Icon::Network, theme::now().hues.iris),
    }
}

pub fn kind_label(e: &Entry) -> String {
    if e.is_link {
        if e.is_dir {
            tr("Link · Pasta").into()
        } else if e.ext.is_empty() {
            tr("Link simbólico").into()
        } else {
            format!("Link · {}", e.ext.to_uppercase())
        }
    } else if e.is_dir {
        tr("Pasta").into()
    } else if e.ext.is_empty() {
        tr("Arquivo").into()
    } else {
        e.ext.to_uppercase()
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Folder,
    Drive(Media),
    Image,
    Code,
    Archive,
    Doc,
    Audio,
    Video,
    Other,
}

fn kind(e: &Entry) -> Kind {
    kind_for(e.is_dir, e.ext.as_str(), &e.path)
}

fn kind_for(is_dir: bool, ext: &str, path: &Path) -> Kind {
    if is_dir {
        return Kind::Folder;
    }
    match ext {
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "go" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt" | "swift" | "rb" | "php"
        | "sh" | "ps1" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "css" | "lua" | "sql" | "lock" => Kind::Code,
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" | "iso" | "dmg" => Kind::Archive,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "txt" | "rtf" | "epub" | "md" => Kind::Doc,
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "opus" | "aac" => Kind::Audio,
        "mp4" | "mkv" | "mov" | "avi" | "webm" => Kind::Video,
        _ if crate::media::is_image(path) => Kind::Image,
        _ => Kind::Other,
    }
}

/// Uma cor por tipo, a mesma do protótipo.
fn kind_color(k: Kind) -> Color {
    match k {
        Kind::Folder => theme::now().hues.ice,
        Kind::Drive(m) => drive_look(m).1,
        Kind::Image => theme::now().hues.rose,
        Kind::Code => theme::now().hues.mint,
        Kind::Doc => theme::now().hues.iris,
        Kind::Audio => theme::now().hues.amber,
        Kind::Video => theme::now().hues.coral,
        Kind::Archive | Kind::Other => theme::now().hues.steel,
    }
}

fn kind_icon(k: Kind) -> Icon {
    match k {
        Kind::Folder => Icon::Folder,
        Kind::Drive(m) => drive_look(m).0,
        Kind::Image => Icon::Image,
        Kind::Code => Icon::Code,
        Kind::Doc => Icon::Doc,
        Kind::Audio => Icon::Audio,
        Kind::Video => Icon::Video,
        Kind::Archive => Icon::Archive,
        Kind::Other => Icon::File,
    }
}

/// Ficha de ícone: quadrado arredondado tingido com a cor do tipo.
fn chip<'a>(k: Kind, size: f32) -> Element<'a, Message> {
    entry_chip(k, size, false, false)
}

/// Ficha de um item: oculto sai translúcido; pasta que é repositório git troca para a pasta com o
/// losango do git, em coral (legível até no tamanho da lista, onde um selo sumiria).
fn entry_chip<'a>(k: Kind, size: f32, hidden: bool, repo: bool) -> Element<'a, Message> {
    let strength = if hidden { theme::HIDDEN_ALPHA } else { 1.0 };
    let (ic, color) = if repo { (Icon::FolderGit, theme::now().hues.coral) } else { (kind_icon(k), kind_color(k)) };
    container(icon(ic, size * 0.58, theme::alpha(color, strength)))
        .center_x(size)
        .center_y(size)
        .style(theme::chip_soft(color, strength))
        .into()
}

/// Em ordem de prioridade, quais peças (com 8 px de espaço entre elas) cabem em `room`; uma que não
/// cabe é pulada e as menores depois dela ainda podem entrar.
fn fit<const N: usize>(room: f32, widths: [Option<f32>; N]) -> [bool; N] {
    let mut left = room;
    widths.map(|w| match w {
        Some(w) if w + 8.0 <= left => {
            left -= w + 8.0;
            true
        }
        _ => false,
    })
}

/// Largura aproximada de um texto de uma linha, para decidir o que cabe sem medir.
fn text_w(s: &str, size: f32, mono: bool) -> f32 {
    s.chars().count() as f32 * size * if mono { 0.62 } else { 0.6 }
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max - 1).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::{finder_rows, finder_top, fit, middle_ellipsis, stem};

    #[test]
    fn barra_estreita_tira_o_que_nao_cabe_sem_empurrar_o_resto() {
        // a peça larga sai, a pequena depois dela ainda entra; ausentes nunca contam
        assert_eq!(fit(200.0, [Some(100.0), Some(150.0), None, Some(60.0)]), [true, false, false, true]);
        assert_eq!(fit(0.0, [Some(1.0)]), [false]);
        assert_eq!(fit(108.0, [Some(100.0)]), [true]);
    }

    /// Numa tela baixa a lista passava do fim da janela: as setas marcavam um comando que ninguém via.
    #[test]
    fn paleta_cabe_em_janela_baixa_e_mostra_doze_linhas_nas_normais() {
        for h in [420.0, 480.0, 512.0, 600.0, 768.0] {
            assert!(finder_top(h) + 172.0 + finder_rows(h) as f32 * 36.0 <= h, "{h}");
        }
        assert_eq!(finder_rows(840.0), 12);
    }

    #[test]
    fn long_names_keep_start_and_extension() {
        assert_eq!(middle_ellipsis("foto.jpg", 20), "foto.jpg");
        assert_eq!(middle_ellipsis("relatorio-anual.pdf", 11), "relat…l.pdf");
        assert_eq!(middle_ellipsis("ação-ção.txt", 7), "açã…txt");
        assert_eq!(middle_ellipsis("abcdefgh", 0), "ab…gh");
    }

    #[test]
    fn hiding_extensions_keeps_dotfiles_and_trailing_dots_whole() {
        assert_eq!(stem("foto.tar.gz"), "foto.tar");
        assert_eq!(stem("foto.jpg"), "foto");
        assert_eq!(stem(".bashrc"), ".bashrc");
        assert_eq!(stem("arquivo."), "arquivo.");
        assert_eq!(stem("LEIAME"), "LEIAME");
    }
}
