//! Barra de comandos (Novo, recortar, copiar, colar, renomear, excluir, Classificar, Visualizar, …) e o
//! menu flutuante usado pelo botão direito e pelos botões da barra.

use super::{separator, separator_v};
use crate::app::{App, Jump, Menu, MenuKind, Message};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, mouse_area, opaque, row, scrollable, space, stack, text, tooltip, Column};
use iced::{Alignment, Element, Fill, Padding, Theme};

const MENU_W: f32 = 300.0;
const ITEM_H: f32 = 30.0;
const SEP_H: f32 = 9.0;

pub fn icon_of(cmd: Cmd) -> Option<Icon> {
    Some(match cmd {
        Cmd::NewFolder => Icon::Folder,
        Cmd::NewTextFile => Icon::Doc,
        Cmd::NewZip => Icon::Archive,
        Cmd::CreateShortcut => Icon::Link,
        Cmd::RunAsAdmin => Icon::Bolt,
        Cmd::Cut => Icon::Cut,
        Cmd::Copy | Cmd::CopyPath => Icon::Copy,
        Cmd::Paste => Icon::Paste,
        Cmd::Rename => Icon::Rename,
        Cmd::Trash | Cmd::DeleteNow | Cmd::Purge | Cmd::EmptyTrash => Icon::Trash,
        Cmd::Restore => Icon::Up,
        Cmd::SortName | Cmd::SortSize | Cmd::SortModified | Cmd::SortKind => Icon::Sort,
        Cmd::GroupNone | Cmd::GroupKind | Cmd::GroupModified | Cmd::GroupSize => Icon::Sort,
        Cmd::ToggleGrid => Icon::Grid,
        Cmd::ToggleHidden | Cmd::ToggleExtensions | Cmd::Preview => Icon::Eye,
        Cmd::Details | Cmd::Properties | Cmd::DiskUsage => Icon::Doc,
        Cmd::Pin => Icon::Pin,
        Cmd::Terminal => Icon::Terminal,
        Cmd::OpenRemote => Icon::Link,
        Cmd::Open | Cmd::OpenInNewTab => Icon::Folder,
        Cmd::Up => Icon::Up,
        Cmd::Refresh => Icon::Bolt,
        Cmd::Palette => Icon::Search,
        Cmd::NewMenu => Icon::Plus,
        Cmd::SortMenu => Icon::Sort,
        Cmd::ViewMenu => Icon::Eye,
        Cmd::ThemeMenu => Icon::Palette,
        Cmd::ShortcutList => Icon::Keyboard,
        Cmd::Settings => Icon::Gear,
        Cmd::NewTab => Icon::Plus,
        Cmd::NewWindow => Icon::WinMax,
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
    let action = |cmd: Cmd| -> Element<'_, Message> {
        let ic = icon_of(cmd).expect("ícone do comando");
        let on = app.enabled(cmd);
        let color = if on { theme::now().ink2 } else { theme::alpha(theme::now().ink3, 0.5) };
        let b = button(icon(ic, 15.0, color)).padding([5, 8]).on_press_maybe(on.then_some(Message::Run(cmd))).style(theme::ghost);
        let sc = cmd.shortcut();
        let tip = if sc.is_empty() { cmd.label().to_string() } else { format!("{}  {sc}", cmd.label()) };
        tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
    };
    // em janela estreita o rótulo vira dica: os botões continuam todos visíveis
    let compact = app.window.width < super::COMPACT_WINDOW;
    let labeled = |ic: Icon, label: &'static str, msg: Option<Message>| -> Element<'_, Message> {
        let mut content = row![icon(ic, 14.0, theme::now().ink2)].spacing(6).align_y(Alignment::Center);
        if !compact {
            content = content.push(text(label).size(theme::TEXT_BODY).wrapping(Wrapping::None));
        }
        // como no Explorer: a setinha avisa que o botão abre um menu
        if matches!(msg, Some(Message::OpenMenu(_))) && !compact {
            content = content.push(icon(Icon::Down, 10.0, theme::now().ink3));
        }
        let b = button(content).padding([5, 9]).on_press_maybe(msg).style(theme::ghost);
        if compact {
            tooltip(b, text(label).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
        } else {
            b.into()
        }
    };
    let new = labeled(Icon::Plus, tr("Novo"), app.enabled(Cmd::NewFolder).then_some(Message::OpenMenu(MenuKind::New)));
    row![
        new,
        separator_v(),
        action(Cmd::Cut),
        action(Cmd::Copy),
        action(Cmd::Paste),
        action(Cmd::Rename),
        action(Cmd::Trash),
        separator_v(),
        labeled(Icon::Sort, tr("Classificar"), Some(Message::OpenMenu(MenuKind::Sort))),
        labeled(Icon::Eye, tr("Visualizar"), Some(Message::OpenMenu(MenuKind::View))),
        separator_v(),
        button(icon(Icon::More, 15.0, theme::now().ink2))
            .padding([5, 8])
            .on_press(Message::OpenMenu(MenuKind::Background))
            .style(theme::ghost),
        space().width(Fill),
        super::status(app, app.tab()),
        labeled(Icon::Doc, tr("Detalhes"), Some(Message::Run(Cmd::Details))),
    ]
    .spacing(2)
    .align_y(Alignment::Center)
    .padding(Padding::from([0, 10]).bottom(4.0))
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

pub fn menu<'a>(app: &'a App, m: &'a Menu) -> Element<'a, Message> {
    let mut col = Column::new().spacing(0);
    // O menu de item ganha a fileira de ícones; nos outros os comandos ficam na lista.
    let quick = m.items.iter().flatten().filter(|c| QUICK.contains(c)).count() >= 3;
    let (mut rows, mut seps) = (0.0_f32, 0.0_f32);
    let mut after_sep = true;
    if quick {
        col = col.push(quick_row(app, m)).push(container(separator()).padding([4, 6]));
        seps += 1.0;
        rows += QUICK_H / ITEM_H;
    }
    for (i, item) in m.items.iter().enumerate() {
        let Some(cmd) = *item else {
            if !after_sep {
                col = col.push(container(separator()).padding([4, 6]));
                seps += 1.0;
                after_sep = true;
            }
            continue;
        };
        if quick && QUICK.contains(&cmd) {
            continue;
        }
        after_sep = false;
        rows += 1.0;
        let on = app.enabled(cmd);
        let hot = m.selected == Some(i);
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
        let label = text(cmd.label()).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None).style(move |t: &Theme| {
            if !on {
                theme::ink3(t)
            } else if danger {
                theme::danger(t)
            } else {
                text::Style { color: Some(theme::tokens(t).ink) }
            }
        });
        let submenu = matches!(cmd, Cmd::NewMenu | Cmd::SortMenu | Cmd::ViewMenu | Cmd::ThemeMenu);
        let sc = if submenu {
            text("›").size(theme::TEXT_TITLE).style(theme::ink3)
        } else {
            text(cmd.shortcut()).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3)
        };
        let content = row![ic, label, sc].spacing(10).align_y(Alignment::Center);
        let b = button(content)
            .height(ITEM_H)
            .width(Fill)
            .padding([6, 10])
            .on_press_maybe(on.then_some(Message::MenuRun(cmd)))
            .style(move |t: &Theme, s| theme::place(t, if hot { button::Status::Hovered } else { s }, false));
        col = col.push(mouse_area(b).on_enter(Message::MenuHover(i)));
    }
    let h = rows * ITEM_H + seps * SEP_H + 12.0;
    floating(app, col.into(), m.at, h)
}

/// Cartão flutuante na posição do mouse, sem passar da borda da janela; clique fora fecha.
fn floating<'a>(app: &App, content: Element<'a, Message>, at: iced::Point, h: f32) -> Element<'a, Message> {
    // abre desdobrando: altura e posição chegam ao lugar com a mesma curva dos diálogos
    let t = app.motion.overlay(std::time::Instant::now());
    let mut card = container(content).width(MENU_W).padding(5).style(theme::tooltip);
    if t < 1.0 {
        card = card.height(h * (0.82 + 0.18 * t)).clip(true);
    }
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
    let y = y + 6.0 * (1.0 - t);
    let catcher =
        mouse_area(container(space()).width(Fill).height(Fill)).on_press(Message::CloseOverlay).on_right_press(Message::CloseOverlay);
    stack![catcher, container(opaque(card)).padding(Padding::new(0.0).left(x).top(y))].into()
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
        button(content).padding([5, 9]).on_press_maybe(app.enabled(cmd).then_some(Message::Run(cmd))).style(theme::ghost).into()
    };
    row![b(Icon::Up, Cmd::Restore), b(Icon::Trash, Cmd::Purge), separator_v(), b(Icon::Trash, Cmd::EmptyTrash)]
        .spacing(2)
        .align_y(Alignment::Center)
        .padding(Padding::from([0, 10]).bottom(4.0))
        .into()
}
