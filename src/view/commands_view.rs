//! Barra de comandos (Novo, recortar, copiar, colar, renomear, excluir, Classificar, Visualizar, …) e o
//! menu flutuante usado pelo botão direito e pelos botões da barra.

use super::{separator, separator_v};
use crate::app::{submenu_of, App, Jump, Menu, MenuKind, Message, Sub};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, mouse_area, opaque, row, scrollable, space, stack, text, tooltip, Column};
use iced::{Alignment, Element, Fill, Padding, Theme};

const MENU_W: f32 = 300.0;
const ITEM_H: f32 = 30.0;
const SEP_H: f32 = 9.0;
const CARD_PAD: f32 = 6.0;

pub fn icon_of(cmd: Cmd) -> Option<Icon> {
    Some(match cmd {
        Cmd::NewFolder => Icon::Folder,
        Cmd::NewTextFile => Icon::Doc,
        Cmd::NewZip | Cmd::Compress => Icon::Archive,
        Cmd::Extract => Icon::Extract,
        Cmd::AddToShelf => Icon::Basket,
        Cmd::CopyToOther => Icon::Copy,
        Cmd::MoveToOther => Icon::MoveTo,
        Cmd::Eject => Icon::Eject,
        Cmd::MapDrive => Icon::Network,
        Cmd::SelectAll => Icon::SelectAll,
        Cmd::InvertSelection => Icon::Invert,
        Cmd::SelectMask => Icon::Asterisk,
        Cmd::ZoomIn => Icon::ZoomIn,
        Cmd::ZoomOut => Icon::ZoomOut,
        Cmd::ToggleTheme => Icon::Palette,
        Cmd::CreateShortcut => Icon::Link,
        Cmd::RunAsAdmin => Icon::Shield,
        Cmd::Cut => Icon::Cut,
        Cmd::Copy | Cmd::CopyPath | Cmd::CopyAddress | Cmd::CopyAsMenu => Icon::Copy,
        Cmd::OpenInEditor => Icon::Code,
        Cmd::Paste => Icon::Paste,
        Cmd::Rename => Icon::Rename,
        Cmd::Trash | Cmd::DeleteNow | Cmd::Purge | Cmd::EmptyTrash => Icon::Trash,
        Cmd::Restore | Cmd::Undo => Icon::Undo,
        Cmd::Redo => Icon::Redo,
        Cmd::SortName | Cmd::SortSize | Cmd::SortModified | Cmd::SortKind => Icon::Sort,
        Cmd::GroupNone | Cmd::GroupKind | Cmd::GroupModified | Cmd::GroupSize => Icon::Layers,
        Cmd::ToggleGrid => Icon::Grid,
        Cmd::ToggleHidden | Cmd::ToggleExtensions | Cmd::Preview => Icon::Eye,
        Cmd::Details => Icon::PanelRight,
        Cmd::Properties => Icon::Info,
        Cmd::DiskUsage => Icon::Pie,
        Cmd::Pin => Icon::Pin,
        Cmd::Terminal => Icon::Terminal,
        Cmd::OpenRemote | Cmd::OpenDefault => Icon::ExternalLink,
        Cmd::OpenWith => Icon::Apps,
        Cmd::Reveal => Icon::FolderOpen,
        Cmd::Open | Cmd::OpenInNewTab => Icon::Folder,
        Cmd::Up => Icon::Up,
        Cmd::Refresh => Icon::Refresh,
        Cmd::Palette => Icon::Bolt,
        Cmd::NewMenu => Icon::Plus,
        Cmd::SortMenu => Icon::Sort,
        Cmd::ViewMenu => Icon::Eye,
        Cmd::ThemeMenu => Icon::Palette,
        Cmd::ShortcutList => Icon::Keyboard,
        Cmd::Settings => Icon::Gear,
        Cmd::NewTab => Icon::Plus,
        Cmd::NewWindow => Icon::WinRestore,
        Cmd::CheckUpdates => Icon::Download,
        Cmd::WindowMinimize => Icon::WinMin,
        Cmd::WindowMaximize => Icon::WinMax,
        Cmd::WindowClose => Icon::WinClose,
        _ => return None,
    })
}

pub fn bar(app: &App) -> Element<'_, Message> {
    if crate::trashbin::is(&app.tab().path) {
        return trash_bar(app);
    }
    let open_menu = match &app.overlay {
        crate::app::Overlay::Menu(m) => Some(m.kind),
        _ => None,
    };
    let action = |cmd: Cmd| -> Element<'_, Message> {
        let ic = icon_of(cmd).expect("ícone do comando");
        let on = app.enabled(cmd);
        let color = if on { theme::now().ink2 } else { theme::alpha(theme::now().ink3, 0.45) };
        let b = button(icon(ic, 14.0, color)).padding([5, 7]).on_press_maybe(on.then_some(Message::Run(cmd))).style(theme::ghost);
        let sc = cmd.shortcut();
        let tip = if sc.is_empty() { cmd.label().to_string() } else { format!("{}  {sc}", cmd.label()) };
        tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
    };
    // em janela estreita o rótulo vira dica: os botões continuam todos visíveis
    let compact = app.window.width < super::COMPACT_WINDOW;
    let labeled = |ic: Icon, label: &'static str, msg: Option<Message>, active: bool| -> Element<'_, Message> {
        let k = theme::now();
        let ic_color = if active { k.accent } else { k.ink2 };
        let mut content = row![icon(ic, 14.0, ic_color)].spacing(6).align_y(Alignment::Center);
        if !compact {
            content = content.push(text(label).size(theme::TEXT_BODY).wrapping(Wrapping::None));
        }
        // como no Explorer: a setinha avisa que o botão abre um menu (e vira para cima quando aberto)
        if matches!(msg, Some(Message::OpenMenu(_))) && !compact {
            let chev = if active { Icon::Up } else { Icon::Down };
            content = content.push(icon(chev, 10.0, if active { k.accent } else { k.ink3 }));
        }
        let b = button(content).padding([5, 10]).on_press_maybe(msg).style(move |t: &Theme, s| theme::place(t, s, active));
        if compact {
            tooltip(b, text(label).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
        } else {
            b.into()
        }
    };
    let new = labeled(
        Icon::Plus,
        tr("Novo"),
        app.enabled(Cmd::NewFolder).then_some(Message::OpenMenu(MenuKind::New)),
        open_menu == Some(MenuKind::New),
    );
    let quick_actions = container(
        row![action(Cmd::Cut), action(Cmd::Copy), action(Cmd::Paste), action(Cmd::Rename), action(Cmd::Trash)]
            .spacing(1)
            .align_y(Alignment::Center),
    )
    .padding([2, 3])
    .style(theme::bar_group);
    let more_open = open_menu == Some(MenuKind::Background);
    let more = button(icon(Icon::More, 15.0, if more_open { theme::now().accent } else { theme::now().ink2 }))
        .padding([5, 8])
        .on_press(Message::OpenMenu(MenuKind::Background))
        .style(move |t: &Theme, s| theme::place(t, s, more_open));
    row![
        new,
        quick_actions,
        labeled(Icon::Sort, tr("Classificar"), Some(Message::OpenMenu(MenuKind::Sort)), open_menu == Some(MenuKind::Sort)),
        labeled(Icon::Eye, tr("Visualizar"), Some(Message::OpenMenu(MenuKind::View)), open_menu == Some(MenuKind::View)),
        more,
        space().width(Fill),
        super::status(app, app.tab()),
        labeled(Icon::PanelRight, tr("Detalhes"), Some(Message::Run(Cmd::Details)), app.details_on),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding(Padding::from([0, 10]).bottom(7.0))
    .into()
}

/// Ações rápidas no topo do menu de item, como no Windows 11: só ícones, com dica de nome e atalho.
const QUICK: [Cmd; 5] = [Cmd::Cut, Cmd::Copy, Cmd::Paste, Cmd::Rename, Cmd::Trash];
const QUICK_H: f32 = 38.0;

fn is_danger(cmd: Cmd) -> bool {
    matches!(cmd, Cmd::Trash | Cmd::DeleteNow | Cmd::Purge | Cmd::EmptyTrash)
}

fn quick_row<'a>(app: &'a App, m: &'a Menu) -> Element<'a, Message> {
    let mut r = row![].spacing(2);
    for (i, item) in m.items.iter().enumerate() {
        let Some(cmd) = item.filter(|c| QUICK.contains(c)) else { continue };
        let on = app.enabled(cmd);
        let hot = m.selected == Some(i);
        let k = theme::now();
        let color = match (on, is_danger(cmd)) {
            (false, _) => theme::alpha(k.ink3, 0.6),
            (true, true) => k.danger,
            (true, false) => k.ink,
        };
        let b = button(container(icon(icon_of(cmd).unwrap_or(Icon::Doc), 17.0, color)).center_x(Fill))
            .height(QUICK_H - 6.0)
            .width(Fill)
            .padding([7, 0])
            .on_press_maybe(on.then_some(Message::MenuRun(cmd)))
            .style(move |t: &Theme, s| theme::place(t, if hot { button::Status::Hovered } else { s }, false));
        let sc = cmd.shortcut();
        let tip = if sc.is_empty() { cmd.label().to_string() } else { format!("{}  {sc}", cmd.label()) };
        let tipped = tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Top).padding(8).style(theme::tooltip);
        r = r.push(mouse_area(tipped).on_enter(Message::MenuHover(i)));
    }
    container(r).padding([2, 0]).into()
}

/// Nome no menu. Os temas ficam sob "Tema", então o prefixo "Tema:" de cada um é redundante ali
/// (na paleta de comandos ele continua, para a busca).
fn menu_label(cmd: Cmd) -> &'static str {
    let label = cmd.label();
    if !format!("{cmd:?}").starts_with("Theme") {
        return label;
    }
    label.split_once([':', '：']).map_or(label, |(_, name)| name.trim_start())
}

/// Cartão de um menu (o principal ou o submenu): o conteúdo e a altura, e onde cada item começa.
fn menu_card<'a>(app: &'a App, m: &'a Menu, sub: Option<&'a Sub>) -> (Element<'a, Message>, f32, Vec<(usize, f32)>) {
    let (list, selected) = match sub {
        Some(s) => (&s.items, s.selected),
        None => (&m.items, m.selected),
    };
    let hover = if sub.is_some() { Message::SubmenuHover } else { Message::MenuHover };
    let mut col = Column::new().spacing(0);
    let mut offsets = Vec::new();
    // O menu de item ganha a fileira de ícones; nos outros os comandos ficam na lista.
    let quick = sub.is_none() && list.iter().flatten().filter(|c| QUICK.contains(c)).count() >= 3;
    let mut h = 0.0_f32;
    let mut after_sep = true;
    if quick {
        col = col.push(quick_row(app, m)).push(container(separator()).padding([4, 6]));
        h += QUICK_H + SEP_H;
    }
    for (i, item) in list.iter().enumerate() {
        let Some(cmd) = *item else {
            if !after_sep {
                col = col.push(container(separator()).padding([4, 6]));
                h += SEP_H;
                after_sep = true;
            }
            continue;
        };
        if quick && QUICK.contains(&cmd) {
            continue;
        }
        after_sep = false;
        offsets.push((i, h));
        h += ITEM_H;
        let on = app.enabled(cmd);
        let hot = selected == Some(i);
        let danger = is_danger(cmd);
        let ic: Element<_> = match icon_of(cmd) {
            _ if app.checked(cmd) => text("✓").size(theme::TEXT_BODY).width(14).style(theme::accent).into(),
            Some(ic) => {
                let c = if !on {
                    theme::alpha(theme::now().ink3, 0.5)
                } else if danger {
                    theme::now().danger
                } else {
                    theme::now().ink2
                };
                icon(ic, 14.0, c)
            }
            None => space().width(14).into(),
        };
        let label = text(menu_label(cmd)).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None).style(move |t: &Theme| {
            if !on {
                theme::ink3(t)
            } else if danger {
                theme::danger(t)
            } else {
                text::Style { color: Some(theme::tokens(t).ink) }
            }
        });
        let sc: Element<_> = if submenu_of(cmd).is_some() {
            icon(Icon::Right, 11.0, theme::now().ink3)
        } else {
            text(cmd.shortcut()).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3).into()
        };
        let content = row![ic, label, sc].spacing(10).align_y(Alignment::Center);
        let b = button(content)
            .height(ITEM_H)
            .width(Fill)
            .padding([6, 10])
            .on_press_maybe(on.then_some(Message::MenuRun(cmd)))
            .style(move |t: &Theme, s| theme::place(t, if hot { button::Status::Hovered } else { s }, false));
        col = col.push(mouse_area(b).on_enter(hover(i)));
    }
    (col.into(), h + 2.0 * CARD_PAD, offsets)
}

pub fn menu<'a>(app: &'a App, m: &'a Menu) -> Element<'a, Message> {
    let (content, h, offsets) = menu_card(app, m, None);
    let (x, y) = place(app, m.at, h);
    let mut layers = stack![catcher(), card(app, content, x, y, h)];
    if let Some(sub) = &m.sub {
        let (content, sub_h, _) = menu_card(app, m, Some(sub));
        let row = offsets.iter().find(|(i, _)| *i == sub.parent).map_or(0.0, |(_, top)| *top);
        // à direita do pai; sem espaço, à esquerda. Alinhado com o item, sem sair pela base da janela
        let right = x + MENU_W - 4.0;
        let sub_x = if right + MENU_W + 8.0 <= app.window.width { right } else { (x - MENU_W + 4.0).max(0.0) };
        let sub_y = (y + row).min(app.window.height - 8.0 - sub_h).max(0.0);
        layers = layers.push(card(app, content, sub_x, sub_y, sub_h));
    }
    layers.into()
}

/// Clique fora fecha.
fn catcher<'a>() -> Element<'a, Message> {
    mouse_area(container(space()).width(Fill).height(Fill)).on_press(Message::CloseOverlay).on_right_press(Message::CloseOverlay).into()
}

/// Canto do cartão a partir do clique, sem passar da borda da janela.
fn place(app: &App, at: iced::Point, h: f32) -> (f32, f32) {
    let x = at.x.min(app.window.width - MENU_W - 8.0).max(0.0);
    let room = app.window.height - 8.0;
    // sem espaço abaixo nem acima do clique, encosta no rodapé em vez de colar no topo
    let y = if at.y + h <= room {
        at.y
    } else if at.y >= h {
        at.y - h
    } else {
        (room - h).max(0.0)
    };
    (x, y)
}

fn card<'a>(app: &App, content: Element<'a, Message>, x: f32, y: f32, h: f32) -> Element<'a, Message> {
    // abre desdobrando: altura e posição chegam ao lugar com a mesma curva dos diálogos
    let t = app.motion.overlay(std::time::Instant::now());
    // mais alto que a janela (muitos temas numa janela baixa): rola em vez de cortar
    let room = app.window.height - 8.0;
    let content: Element<_> =
        if h > room { scrollable(content).height(room - 2.0 * CARD_PAD).style(theme::scrollbar).into() } else { content };
    let mut card = container(content).width(MENU_W).padding(CARD_PAD).style(theme::tooltip);
    if t < 1.0 {
        card = card.height(h.min(room) * (0.82 + 0.18 * t)).clip(true);
    }
    container(opaque(card)).padding(Padding::new(0.0).left(x).top(y + 6.0 * (1.0 - t))).into()
}

fn floating<'a>(app: &App, content: Element<'a, Message>, at: iced::Point, h: f32) -> Element<'a, Message> {
    let (x, y) = place(app, at, h);
    stack![catcher(), card(app, content, x, y, h)].into()
}

/// Até onde a lista de salto cresce antes de rolar.
const JUMP_ROWS: usize = 14;

/// Subpastas do "›" ou histórico de Voltar/Avançar.
pub fn jump<'a>(app: &'a App, j: &'a Jump) -> Element<'a, Message> {
    let Some(items) = &j.items else {
        return floating(
            app,
            container(text(tr("Lendo…")).size(theme::TEXT_BODY).style(theme::ink3)).padding([6, 10]).into(),
            j.at,
            ITEM_H + 12.0,
        );
    };
    if items.is_empty() {
        return floating(
            app,
            container(text(tr("Sem subpastas")).size(theme::TEXT_BODY).style(theme::ink3)).padding([6, 10]).into(),
            j.at,
            ITEM_H + 12.0,
        );
    }
    let current = &app.tab().path;
    let mut col = Column::new().spacing(0);
    for (i, (label, path)) in items.iter().enumerate() {
        let hot = j.selected == Some(i);
        let here = path == current;
        let content = row![
            icon(Icon::Folder, 14.0, theme::now().hues.ice),
            text(label.as_str()).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None)
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let b = button(content)
            .height(ITEM_H)
            .width(Fill)
            .padding([6, 10])
            .on_press(Message::JumpPick(i))
            .style(move |t: &Theme, s| theme::place(t, if hot { button::Status::Hovered } else { s }, here));
        col = col.push(mouse_area(b).on_enter(Message::JumpHover(i)));
    }
    let rows = items.len().min(JUMP_ROWS) as f32;
    let list = scrollable(col).height(rows * ITEM_H).style(theme::scrollbar);
    floating(app, list.into(), j.at, rows * ITEM_H + 12.0)
}

/// Na Lixeira a barra troca para o que faz sentido ali, como no Explorer.
fn trash_bar(app: &App) -> Element<'_, Message> {
    let b = |ic: Icon, cmd: Cmd| -> Element<'_, Message> {
        let content =
            row![icon(ic, 14.0, theme::now().ink2), text(cmd.label()).size(theme::TEXT_BODY)].spacing(6).align_y(Alignment::Center);
        button(content).padding([5, 10]).on_press_maybe(app.enabled(cmd).then_some(Message::Run(cmd))).style(theme::ghost).into()
    };
    row![b(Icon::Undo, Cmd::Restore), b(Icon::Trash, Cmd::Purge), separator_v(), b(Icon::Trash, Cmd::EmptyTrash)]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding(Padding::from([0, 10]).bottom(7.0))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um menu com ícone em metade das linhas parece quebrado: arquivo, pasta e área vazia levam todos.
    #[test]
    fn context_menus_have_an_icon_on_every_line() {
        for kind in [MenuKind::Item { dir: true }, MenuKind::Item { dir: false }, MenuKind::Background] {
            for here_virtual in [false, true] {
                for cmd in crate::app::menu_items(kind, here_virtual).into_iter().flatten() {
                    assert!(icon_of(cmd).is_some(), "{cmd:?} sem ícone em {kind:?}");
                }
            }
        }
    }

    /// Atualizar não é "executar" e restaurar não é "subir": cada ação tem o seu desenho.
    #[test]
    fn distinct_actions_do_not_share_a_misleading_icon() {
        assert_ne!(icon_of(Cmd::Refresh), icon_of(Cmd::RunAsAdmin));
        assert_ne!(icon_of(Cmd::Restore), icon_of(Cmd::Up));
        assert_ne!(icon_of(Cmd::Properties), icon_of(Cmd::NewTextFile));
        assert_ne!(icon_of(Cmd::Details), icon_of(Cmd::NewTextFile));
        assert_ne!(icon_of(Cmd::GroupKind), icon_of(Cmd::SortKind));
    }
}
