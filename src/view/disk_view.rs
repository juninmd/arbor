//! Janela "Mapa de uso de disco": um retângulo por item da pasta, com área proporcional ao tamanho.

use super::sheet as card;
use crate::app::Message;
use crate::i18n::tr;
use crate::theme;
use arbor_core::human_size;
use arbor_core::treemap::{layout, Node, Rect};
use iced::widget::text::Wrapping;
use iced::widget::{button, center, column, container, row, space, stack, text};
use iced::{Alignment, Element, Fill, Padding, Theme};
use std::path::Path;

pub const W: f32 = 860.0;
pub const H: f32 = 460.0;
/// Fresta entre retângulos: separa os vizinhos sem precisar de borda.
const GAP: f32 = 1.0;

fn tile<'a>(n: &'a Node, r: Rect, strongest: u64) -> Element<'a, Message> {
    let (w, h) = ((r.w - GAP).max(0.0), (r.h - GAP).max(0.0));
    let weight = n.bytes as f32 / strongest.max(1) as f32;
    let label: Element<_> = if w > 64.0 && h > 34.0 {
        column![
            text(n.name.as_str()).size(theme::TEXT_SM).wrapping(Wrapping::None),
            text(human_size(n.bytes)).size(theme::TEXT_XS).font(theme::MONO).style(theme::ink3)
        ]
        .into()
    } else {
        space().into()
    };
    let (is_dir, rest) = (n.is_dir, n.rest);
    let body = button(label).width(w).height(h).padding(6).style(move |t: &Theme, status| {
        let k = theme::tokens(t);
        let hue = if rest {
            k.ink
        } else if is_dir {
            theme::now().hues.ice
        } else {
            theme::now().hues.steel
        };
        let a = 0.14 + 0.34 * weight.sqrt() + if status == button::Status::Hovered { 0.12 } else { 0.0 };
        button::Style { background: Some(theme::alpha(hue, a.min(0.9)).into()), text_color: k.ink, ..Default::default() }
    });
    let body = if is_dir && !rest { body.on_press(Message::DiskOpen(n.path.clone())) } else { body };
    container(body).width(Fill).height(Fill).padding(Padding::ZERO.left(r.x).top(r.y)).into()
}

pub fn sheet<'a>(dir: &'a Path, nodes: Option<&'a [Node]>) -> Element<'a, Message> {
    let mut head = row![text(dir.display().to_string()).font(theme::UI_BOLD).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None)]
        .spacing(8)
        .align_y(Alignment::Center);
    if let Some(parent) = dir.parent() {
        head = head.push(
            button(text(tr("Subir")).size(theme::TEXT_SM))
                .padding([4, 10])
                .on_press(Message::DiskOpen(parent.to_path_buf()))
                .style(theme::ghost),
        );
    }
    head = head
        .push(
            button(text(tr("Ir para a pasta")).size(theme::TEXT_SM))
                .padding([4, 10])
                .on_press(Message::DiskGo(dir.to_path_buf()))
                .style(theme::ghost),
        )
        .push(button(text(tr("Fechar")).size(theme::TEXT_SM)).padding([4, 10]).on_press(Message::CloseOverlay).style(theme::ghost));
    let body: Element<_> = match nodes {
        None => center(text(tr("Medindo…")).size(theme::TEXT_BODY).style(theme::ink3)).width(W).height(H).into(),
        Some([]) => center(text(tr("Pasta vazia")).size(theme::TEXT_BODY).style(theme::ink3)).width(W).height(H).into(),
        Some(list) => {
            let sizes: Vec<u64> = list.iter().map(|n| n.bytes).collect();
            let rects = layout(&sizes, Rect { x: 0.0, y: 0.0, w: W, h: H });
            let strongest = sizes.iter().copied().max().unwrap_or(1);
            let tiles = list.iter().zip(rects).filter(|(_, r)| r.w > GAP && r.h > GAP).map(|(n, r)| tile(n, r, strongest));
            container(stack(tiles)).width(W).height(H).into()
        }
    };
    let total: u64 = nodes.map_or(0, |l| l.iter().map(|n| n.bytes).sum());
    let incomplete = nodes.is_some_and(|l| l.iter().any(|n| !n.complete));
    let foot = text(format!("{}{} · clique numa pasta para entrar", if incomplete { "≥ " } else { "" }, human_size(total)))
        .size(theme::TEXT_XS)
        .style(theme::ink3);
    card(column![head, body, foot].spacing(10), W + 40.0)
}
