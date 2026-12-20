//! Aparência do menu flutuante: ficha de ícone por grupo, tecla de atalho, pílula de destaque e cartão.

use crate::app::Message;
use crate::commands::Cmd;
use crate::theme::{self, alpha, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, space, text};
use iced::{border, Background, Border, Color, Element, Theme};

/// Lado da ficha de ícone de cada item.
pub const CHIP: f32 = 22.0;

pub fn is_danger(cmd: Cmd) -> bool {
    matches!(cmd, Cmd::Trash | Cmd::DeleteNow | Cmd::Purge | Cmd::EmptyTrash)
}

/// Cor do grupo do comando: criar, área de transferência, seleção, exibição, ferramentas, sistema.
/// O olho acha o grupo pela cor antes de ler, coisa que os ícones todos azuis do Explorer não dão.
pub fn tint(cmd: Cmd) -> Color {
    use Cmd::*;
    let (k, h) = (theme::now(), theme::now().hues);
    if is_danger(cmd) {
        return k.danger;
    }
    if let Some(p) = crate::palettes::Palette::of_cmd(cmd) {
        return p.tokens().accent;
    }
    match cmd {
        NewMenu | NewFolder | NewTextFile | NewZip | NewTab | NewWindow | CreateShortcut | DuplicateTab | Compress | Extract => h.mint,
        Cut | Copy | Paste | Rename | CopyPath | CopyAsMenu | CopyName | CopyStem | CopyQuoted | CopyDir | CopyRelative | CopyUrl
        | CopyListing | CopyAddress | CopyToOther | MoveToOther | AddToShelf => h.ice,
        Undo | Redo | Restore | ReopenTab | SelectAll | InvertSelection | SelectMask => h.iris,
        SortMenu | ViewMenu | SortName | SortSize | SortModified | SortKind | GroupNone | GroupKind | GroupModified | GroupSize
        | ToggleGrid | ZoomIn | ZoomOut | ToggleHidden | ToggleExtensions | ColKind | ColSize | ColModified | ColCreated | ColDims
        | Preview | ThemeMenu | ToggleTheme => h.amber,
        Terminal | OpenInEditor | OpenRemote | RunAsAdmin | Palette | ShortcutList => h.rose,
        Open | OpenInNewTab | OpenDefault | OpenWith | Reveal | GoTo | Pin | LockTab => h.coral,
        _ => h.steel,
    }
}

/// Ficha arredondada com o ícone; ligada (✓) vira ficha cheia na cor de destaque.
pub fn chip<'a>(cmd: Cmd, on: bool, checked: bool) -> Element<'a, Message> {
    let k = theme::now();
    let color = if checked { k.accent } else { tint(cmd) };
    let strength: f32 = if on { 1.0 } else { 0.35 };
    let inner: Element<_> = match super::commands_view::icon_of(cmd) {
        _ if checked => icon(Icon::Check, 13.0, color),
        Some(ic) => icon(ic, 13.0, alpha(color, strength.max(0.5))),
        // tema: bolinha com a cor dele
        None => container(space())
            .width(9)
            .height(9)
            .style(move |_: &Theme| container::Style { background: Some(color.into()), border: border::rounded(5), ..Default::default() })
            .into(),
    };
    container(inner)
        .center_x(CHIP)
        .center_y(CHIP)
        .style(move |_: &Theme| container::Style {
            background: Some(alpha(color, if checked { 0.26 } else { 0.14 } * strength).into()),
            border: Border { color: alpha(color, if checked { 0.5 } else { 0.22 } * strength), width: 1.0, radius: 7.0.into() },
            ..Default::default()
        })
        .into()
}

/// Atalho numa tecla discreta, em vez de texto solto na ponta.
pub fn keycap<'a>(sc: String, on: bool) -> Element<'a, Message> {
    if sc.is_empty() {
        return space().width(0).into();
    }
    let ink = move |t: &Theme| text::Style { color: Some(alpha(theme::tokens(t).ink3, if on { 1.0 } else { 0.5 })) };
    container(text(sc).size(theme::TEXT_XS).wrapping(Wrapping::None).style(ink))
        .padding([1, 6])
        .style(move |t: &Theme| {
            let k = theme::tokens(t);
            let a = if on { 1.0 } else { 0.45 };
            container::Style {
                background: Some(alpha(k.ink, 0.05 * a).into()),
                border: Border { color: alpha(k.ink, 0.12 * a), width: 1.0, radius: 5.0.into() },
                ..Default::default()
            }
        })
        .into()
}

/// Linha do menu: pílula tingida com a cor de destaque quando ativa, como a seleção da lista.
pub fn row_style(hot: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |t, s| {
        let k = theme::tokens(t);
        let hot = hot || matches!(s, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hot.then(|| Background::Color(alpha(k.accent, 0.13))),
            text_color: k.ink,
            border: Border { color: if hot { alpha(k.accent, 0.22) } else { Color::TRANSPARENT }, width: 1.0, radius: 8.0.into() },
            ..Default::default()
        }
    }
}

/// Barrinha de destaque à esquerda do item ativo (reserva o espaço mesmo apagada, para nada pular).
pub fn glow_bar<'a>(hot: bool) -> Element<'a, Message> {
    container(space())
        .width(3)
        .height(14)
        .style(move |t: &Theme| {
            let k = theme::tokens(t);
            if !hot {
                return container::Style::default();
            }
            container::Style { background: Some(Background::Color(k.accent)), border: border::rounded(2), ..Default::default() }
        })
        .into()
}

/// Cartão do menu: superfície opaca do tema, borda clara e os cantos do v0.3.
pub fn card_style(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    container::Style {
        background: Some(theme::over(k.surface, k.void).into()),
        text_color: Some(k.ink),
        border: Border { color: k.stroke_hi, width: 1.0, radius: 12.0.into() },
        ..Default::default()
    }
}

/// Aro escuro de 1 px em volta do cartão: destaca o menu do fundo como a sombra do Windows 11.
/// Sombra com desfoque fica de fora: no renderizador por software ela se acumula sobre o
/// conteúdo a cada redesenho parcial e escurece o menu enquanto o mouse passa.
pub fn ring_style(t: &Theme) -> container::Style {
    let a = if t.extended_palette().is_dark { 0.55 } else { 0.10 };
    container::Style { background: Some(Color::from_rgba(0.0, 0.0, 0.0, a).into()), border: border::rounded(13), ..Default::default() }
}
