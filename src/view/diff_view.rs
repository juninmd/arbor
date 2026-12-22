//! Diff de dois arquivos na prévia: cabeçalho com os dois lados e as linhas `-` e `+` pintadas, como no `git diff`.

use super::{close_gap, kbd, preview_style};
use crate::app::diff_files::{Pair, SCROLL};
use crate::app::{App, Message};
use crate::i18n::tr;
use crate::text_diff::{Diff, Failure, Kind, Outcome, Row, MAX_BYTES, MAX_ROWS};
use crate::theme::{self, alpha, icon, Icon};
use arbor_core::human_size;
use iced::alignment::Horizontal;
use iced::widget::text::Wrapping;
use iced::widget::{button, center, column, container, row, scrollable, space, text, tooltip, Column};
use iced::{Alignment, Color, Element, Fill, Theme};
use std::path::Path;

/// Largura de um caractere do JetBrains Mono, em relação ao corpo.
const CHAR: f32 = 0.6;
const GAP: f32 = 12.0;
/// Altura fixa de cada linha: é o que permite montar só as que estão à vista.
const LINE_H: f32 = 18.0;
/// Linhas a mais acima e abaixo, para a rolagem não mostrar buracos.
const OVERSCAN: usize = 12;

/// Um lado do par: sinal, nome e a pasta, mais apagada.
fn side<'a>(sign: &'static str, color: Color, path: &Path) -> Element<'a, Message> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    row![
        text(sign).font(theme::MONO).size(theme::TEXT_BODY).color(color),
        text(name).font(theme::UI_BOLD).size(theme::TEXT_BODY).wrapping(Wrapping::None),
        text(dir).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None)
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn action<'a>(ic: Icon, label: &'static str, key: &'static str, msg: Message) -> Element<'a, Message> {
    let b = button(icon(ic, 15.0, theme::now().ink2)).padding(7).on_press(msg).style(theme::ghost);
    let tip = tooltip(b, text(tr(label)).size(theme::TEXT_SM), tooltip::Position::Bottom).padding(8).style(theme::tooltip);
    row![tip, kbd(key.into())].spacing(2).align_y(Alignment::Center).into()
}

/// Linhas à vista (com a folga) quando a rolagem está em `y`.
fn window(y: f32, height: f32, total: usize) -> std::ops::Range<usize> {
    let first = ((y.max(0.0) / LINE_H) as usize).min(total);
    let last = first + (height / LINE_H).ceil() as usize + 1 + OVERSCAN;
    first.saturating_sub(OVERSCAN)..last.min(total)
}

fn line(r: &Row, digits: f32) -> Element<'_, Message> {
    let k = theme::now();
    let mono = |s| text(s).font(theme::MONO).size(theme::TEXT_SM).wrapping(Wrapping::None);
    let (tint, strength, content) = match r {
        Row::Hunk(header) => (Some(k.accent), 0.1, row![mono(header.as_str().into()).style(theme::accent)]),
        Row::Line { kind, old, new, text } => {
            let (sign, tint) = match kind {
                Kind::Same => (" ", None),
                Kind::Removed => ("-", Some(k.danger)),
                Kind::Added => ("+", Some(k.good)),
            };
            let number = |n: &Option<usize>| {
                let shown = n.map(|n| n.to_string()).unwrap_or_default();
                mono(std::borrow::Cow::Owned(shown)).style(theme::ink3).width(digits).align_x(Horizontal::Right)
            };
            let sign = mono(sign.into()).color(tint.unwrap_or(k.ink3));
            (tint, 0.14, row![number(old), number(new), sign, mono(text.as_str().into())].spacing(GAP))
        }
    };
    container(content)
        .width(Fill)
        .padding([0.0, GAP])
        .center_y(LINE_H)
        .style(move |_: &Theme| container::Style { background: tint.map(|c| alpha(c, strength).into()), ..Default::default() })
        .into()
}

fn lines(d: &Diff, y: f32, width: f32, height: f32) -> Element<'_, Message> {
    let digits = d.digits as f32 * theme::TEXT_SM * CHAR + 2.0;
    let wide = (d.cols + 1) as f32 * theme::TEXT_SM * CHAR + 2.0 * digits + 5.0 * GAP + 8.0;
    let shown = window(y, height, d.rows.len());
    let gap = |rows: usize| space().height(rows as f32 * LINE_H);
    let mut c = Column::new().width(wide.max(width)).push(gap(shown.start));
    c = c.extend(d.rows[shown.clone()].iter().map(|r| line(r, digits))).push(gap(d.rows.len() - shown.end));
    if d.cut {
        let note = tr("… (mostrando as primeiras {} linhas)").replace("{}", &MAX_ROWS.to_string());
        c = c.push(container(text(note).size(theme::TEXT_XS).style(theme::ink3)).padding([8.0, GAP]));
    }
    c.into()
}

fn message<'a>(ic: Icon, color: Color, what: String) -> Element<'a, Message> {
    let chip = container(icon(ic, 34.0, color)).center_x(64).center_y(64).style(theme::chip_soft(color, 1.0));
    center(column![chip, text(what).size(theme::TEXT_BODY).style(theme::ink2)].spacing(14).align_x(Alignment::Center)).height(220).into()
}

pub fn sheet<'a>(app: &'a App, pair: &'a Pair) -> Element<'a, Message> {
    let k = theme::now();
    let max_w = (app.window.width - 160.0).clamp(300.0, 1400.0);
    let body_h = (app.window.height - 272.0).max(120.0);
    let mut head = row![column![side("-", k.danger, &pair.old), side("+", k.good, &pair.new)].spacing(4).width(Fill).clip(true)]
        .spacing(10)
        .align_y(Alignment::Center);
    if let Some(Ok(Outcome::Changed(d))) = &pair.content {
        let count = |s: String, c: Color| text(s).font(theme::MONO).size(theme::TEXT_BODY).color(c).wrapping(Wrapping::None);
        head = head.push(count(format!("+{}", d.added), k.good)).push(count(format!("-{}", d.removed), k.danger));
    }
    head = head
        .push(action(Icon::Swap, "Inverter os lados", "X", Message::DiffSwap))
        .push(action(Icon::ExternalLink, "Abrir no programa de diff", "E", Message::DiffExternal))
        .push(close_gap());
    let body: Element<_> = match &pair.content {
        None => center(text(tr("Carregando…")).style(theme::ink3)).height(220).into(),
        Some(Ok(Outcome::Identical)) => message(Icon::Check, k.good, tr("Arquivos idênticos").into()),
        Some(Ok(Outcome::OnlyEncoding)) => message(Icon::Info, k.accent, tr("Só mudam as quebras de linha ou a codificação").into()),
        Some(Ok(Outcome::Changed(d))) => {
            let both =
                scrollable::Direction::Both { vertical: scrollable::Scrollbar::default(), horizontal: scrollable::Scrollbar::default() };
            let area = scrollable(lines(d, pair.scroll_y, max_w - 38.0, body_h))
                .id(SCROLL)
                .on_scroll(Message::DiffScrolled)
                .direction(both)
                .width(Fill)
                .height(body_h)
                .style(theme::scrollbar);
            container(area).padding(1).style(preview_style::stage).into()
        }
        Some(Err(Failure::TooBig)) => {
            let limit = human_size(MAX_BYTES);
            message(Icon::Info, k.accent, tr("Arquivos grandes demais para comparar aqui (limite de {})").replace("{}", &limit))
        }
        Some(Err(Failure::Io(e))) => message(Icon::Info, k.danger, tr("Não foi possível mostrar: {}").replace("{}", e)),
        // `on_diff` nunca guarda este caso: manda para a prévia comum ou a ferramenta externa
        Some(Err(Failure::NotText)) => message(Icon::Info, k.accent, String::new()),
    };
    let hint = |key: &'static str, label: &'static str| {
        row![kbd(key.into()), text(tr(label)).size(theme::TEXT_XS).style(theme::ink3)].spacing(6).align_y(Alignment::Center)
    };
    let hints = container(row![hint("↑↓", "rola"), hint("Espaço", "fecha")].spacing(18)).center_x(Fill);
    super::sheet(column![head, body, hints].spacing(14), max_w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monta_so_as_linhas_a_vista() {
        assert_eq!(window(0.0, 180.0, 5), 0..5, "diff curto entra inteiro");
        assert_eq!(window(0.0, 180.0, 50_000), 0..23);
        assert_eq!(window(1000.0 * LINE_H, 180.0, 50_000), 988..1023);
        assert_eq!(window(1e9, 180.0, 100), 88..100, "rolagem velha, de um diff maior, não passa do fim");
        assert_eq!(window(-5.0, 180.0, 0), 0..0);
    }
}
