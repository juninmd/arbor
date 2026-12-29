//! Barra de comandos (Novo, recortar, copiar, colar, renomear, excluir, Classificar, Visualizar, …).
//! O menu flutuante fica em `menu_view`; os dois usam o mesmo ícone por comando.

use super::separator_v;
use crate::app::{App, MenuKind, Message};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, responsive, row, text, tooltip};
use iced::{Alignment, Element, Fill, Length, Padding, Theme};

/// Ícone de cada comando: no menu todo item tem o seu, como no Windows 11.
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
        Cmd::CompareFiles => Icon::Diff,
        Cmd::RotateRight => Icon::Redo,
        Cmd::RotateLeft => Icon::Undo,
        Cmd::SetWallpaper => Icon::Image,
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
        Cmd::CopyName | Cmd::CopyStem | Cmd::CopyQuoted | Cmd::CopyDir | Cmd::CopyRelative | Cmd::DuplicateTab => Icon::Copy,
        Cmd::CopyUrl => Icon::Link,
        Cmd::CopyListing => Icon::List,
        Cmd::ColKind | Cmd::ColSize | Cmd::ColModified | Cmd::ColCreated | Cmd::ColDims => Icon::Columns,
        Cmd::ToggleDual => Icon::Split,
        Cmd::VerticalTabs | Cmd::SidebarAutoHide => Icon::Sidebar,
        Cmd::LockTab => Icon::Lock,
        Cmd::CloseTab | Cmd::CloseOtherTabs | Cmd::CloseTabsLeft | Cmd::CloseTabsRight => Icon::WinClose,
        Cmd::ReopenTab => Icon::Undo,
        Cmd::GoTo => Icon::Rename,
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
        // o resumo ocupa só o espaço que sobra: o que não cabe sai, em vez de empurrar Detalhes para fora
        responsive(move |size| container(super::status(app, app.tab(), size.width)).align_right(Fill).clip(true).into())
            .height(Length::Shrink),
        labeled(Icon::PanelRight, tr("Detalhes"), Some(Message::Run(Cmd::Details)), app.details_on),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding(Padding::from([0, 10]).bottom(7.0))
    .into()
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
