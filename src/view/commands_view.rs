//! Barra de comandos (Novo, recortar, copiar, colar, renomear, excluir, Classificar, Visualizar, …).
//! O menu flutuante fica em `menu_view`; os dois usam o mesmo ícone por comando.

use super::separator_v;
use crate::app::{App, MenuKind, Message};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, space, text, tooltip};
use iced::{Alignment, Element, Fill, Padding, Theme};

/// Ícone de cada comando: no menu todo item tem o seu, como no Windows 11.
pub fn icon_of(cmd: Cmd) -> Option<Icon> {
    use Cmd::*;
    Some(match cmd {
        NewFolder | Open => Icon::Folder,
        NewTextFile | ToggleExtensions => Icon::Doc,
        NewZip | Compress | Extract => Icon::Archive,
        CreateShortcut | OpenRemote | CopyUrl => Icon::Link,
        RunAsAdmin => Icon::Shield,
        Cut => Icon::Cut,
        Copy | CopyPath | CopyAsMenu | CopyName | CopyStem | CopyQuoted | CopyDir | CopyRelative | DuplicateTab => Icon::Copy,
        CopyListing => Icon::List,
        OpenInEditor => Icon::Code,
        Paste => Icon::Paste,
        Rename => Icon::Rename,
        Trash | DeleteNow | Purge | EmptyTrash => Icon::Trash,
        Restore | Undo | ReopenTab => Icon::Undo,
        SortName | SortSize | SortModified | SortKind | SortMenu => Icon::Sort,
        GroupNone | GroupKind | GroupModified | GroupSize => Icon::List,
        ToggleGrid => Icon::Grid,
        ToggleHidden | Preview | ViewMenu => Icon::Eye,
        Details | Properties => Icon::Info,
        DiskUsage => Icon::Doc,
        Pin => Icon::Pin,
        Terminal => Icon::Terminal,
        OpenInNewTab => Icon::Tab,
        OpenDefault | OpenWith | Reveal => Icon::External,
        Up => Icon::Up,
        Refresh => Icon::Refresh,
        Palette => Icon::Search,
        NewMenu | NewTab => Icon::Plus,
        ThemeMenu | ToggleTheme => Icon::Palette,
        ShortcutList => Icon::Keyboard,
        Settings => Icon::Gear,
        NewWindow | WindowMaximize => Icon::WinMax,
        CheckUpdates | AddToShelf => Icon::Download,
        WindowMinimize => Icon::WinMin,
        WindowClose | CloseTab | CloseOtherTabs | CloseTabsLeft | CloseTabsRight => Icon::WinClose,
        SelectAll => Icon::SelectAll,
        InvertSelection => Icon::Invert,
        SelectMask => Icon::Mask,
        ColKind | ColSize | ColModified | ColCreated | ColDims => Icon::Columns,
        ToggleDual | CopyToOther | MoveToOther => Icon::Split,
        VerticalTabs | SidebarAutoHide => Icon::Sidebar,
        ZoomIn => Icon::ZoomIn,
        ZoomOut => Icon::ZoomOut,
        Eject => Icon::Eject,
        MapDrive => Icon::Network,
        LockTab => Icon::Lock,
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
        labeled(Icon::Doc, tr("Detalhes"), Some(Message::Run(Cmd::Details)), app.details_on),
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
    row![b(Icon::Up, Cmd::Restore), b(Icon::Trash, Cmd::Purge), separator_v(), b(Icon::Trash, Cmd::EmptyTrash)]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding(Padding::from([0, 10]).bottom(7.0))
        .into()
}
