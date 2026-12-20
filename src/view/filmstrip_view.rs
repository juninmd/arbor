//! Tira de miniaturas embaixo do preview (como a do Vislo): setas nas laterais e o arquivo aberto em destaque.

use super::{entry_chip, entry_kind};
use crate::app::{App, Message};
use crate::theme::{self, icon, Icon};
use iced::widget::{button, container, image, row, Row};
use iced::{Alignment, Border, Color, ContentFit, Element, Fill, Shadow, Theme};

/// Altura da tira: a miniatura do arquivo aberto mais a moldura.
pub const HEIGHT: f32 = 88.0;

/// O arquivo aberto é o maior; os vizinhos encolhem com a distância.
fn side(distance: usize) -> f32 {
    [76.0, 58.0, 48.0, 40.0, 34.0][distance.min(4)]
}

fn frame(t: &Theme, status: button::Status, current: bool) -> button::Style {
    let k = theme::tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let color = if current {
        k.accent
    } else if hot {
        theme::alpha(k.ink, 0.35)
    } else {
        Color::TRANSPARENT
    };
    button::Style {
        border: Border { color, width: if current { 2.0 } else { 1.0 }, radius: 10.0.into() },
        shadow: if current {
            Shadow { color: theme::alpha(k.accent, 0.35), blur_radius: 12.0, ..Default::default() }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

fn arrow<'a>(ic: Icon, dir: isize, enabled: bool) -> Element<'a, Message> {
    let color = if enabled { theme::now().ink } else { theme::now().ink3 };
    button(icon(ic, 18.0, color)).padding(10).on_press_maybe(enabled.then_some(Message::PreviewStep(dir))).style(theme::ghost).into()
}

/// `None` quando não há outro arquivo com miniatura por perto.
pub fn view(app: &App) -> Option<Element<'_, Message>> {
    let (all, at) = app.strip()?;
    let tab = app.tab();
    let thumbs = all.iter().enumerate().filter_map(|(j, &i)| {
        let e = tab.entry_at(i)?;
        let (size, current) = (side(j.abs_diff(at)), j == at);
        let art: Element<_> = match app.thumbs.get(&e.path) {
            // Altura fixa e largura pela proporção, como no Vislo; panorama não passa de 1,8× a altura.
            Some(Some(h)) => {
                let fade = if current { 1.0_f32 } else { 0.7 };
                container(image(h.clone()).content_fit(ContentFit::Contain).height(size).border_radius(6).opacity(fade))
                    .max_width(size * 1.8)
                    .into()
            }
            _ => container(entry_chip(entry_kind(e, None), size * 0.5, false, false)).center_x(size).center_y(size).into(),
        };
        Some(button(art).padding(2).on_press(Message::PreviewPick(i)).style(move |t: &Theme, s| frame(t, s, current)).into())
    });
    let strip = Row::with_children(thumbs).spacing(10).align_y(Alignment::Center);
    let bar = row![arrow(Icon::Left, -1, at > 0), container(strip).center_x(Fill), arrow(Icon::Right, 1, at + 1 < all.len())]
        .align_y(Alignment::Center)
        .height(HEIGHT);
    Some(bar.into())
}
