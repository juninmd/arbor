//! Preview (Espaço): título com a troca Formatado/Bruto e o corpo de cada tipo de conteúdo.

use crate::app::{Message, Playing};
use crate::i18n::{tr, trf};
use crate::media::Preview;
use crate::theme;
use arbor_core::human_size;
use iced::alignment::Horizontal;
use iced::widget::text::{Span, Wrapping};
use iced::widget::{
    button, center, column, container, image, markdown, rich_text, row, scrollable, slider, space, span, table, text, tooltip, Column,
};
use iced::{Alignment, ContentFit, Element, Fill, FillPortion, Length, Padding, Theme};

use super::{kbd, preview_style};
use crate::theme::{icon, Icon};

/// Cartão "Detalhes": rótulo à esquerda, valor à direita e um filete entre as linhas.
fn info_table(info: &[(String, String)]) -> Element<'_, Message> {
    let mut c =
        Column::new().push(text(tr("Detalhes")).font(theme::UI_BOLD).size(theme::TEXT_XS).style(theme::ink3)).push(space().height(4));
    for (i, (k, v)) in info.iter().enumerate() {
        if i > 0 {
            c = c.push(container(space()).width(Fill).height(1).style(preview_style::rule));
        }
        c = c.push(
            row![
                text(tr(k.as_str())).size(theme::TEXT_SM).style(theme::ink3).width(FillPortion(2)),
                text(v.as_str()).font(theme::MONO).size(theme::TEXT_SM).width(FillPortion(3)).align_x(Horizontal::Right)
            ]
            .spacing(10)
            .padding([7, 0]),
        );
    }
    container(scrollable(c.padding([12, 14])).style(theme::scrollbar)).width(280).style(preview_style::info_card).into()
}

/// Palco com a imagem: `height` é a altura total, moldura incluída.
fn staged<'a>(content: impl Into<Element<'a, Message>>, height: f32) -> Element<'a, Message> {
    container(content).center_x(Fill).center_y(height).padding(STAGE_PAD).style(preview_style::stage).into()
}

/// Ficha grande colorida no centro, para pasta, erro e tipo sem imagem.
fn badge<'a>(ic: Icon, color: iced::Color) -> Element<'a, Message> {
    container(icon(ic, 34.0, color)).center_x(64).center_y(64).style(theme::chip_soft(color, 1.0)).into()
}

/// Caixa com rolagem usada por texto, código, Markdown e tabelas.
fn boxed<'a>(content: impl Into<Element<'a, Message>>, truncated: bool, height: f32, wide: bool) -> Element<'a, Message> {
    let mut c = column![content.into()].spacing(8);
    if truncated {
        c = c.push(text(tr("… (mostrando os primeiros 64 KB)")).size(theme::TEXT_XS).style(theme::ink3));
    }
    let direction = if wide {
        scrollable::Direction::Both { vertical: scrollable::Scrollbar::default(), horizontal: scrollable::Scrollbar::default() }
    } else {
        scrollable::Direction::default()
    };
    let area = scrollable(c.padding([14, 18])).direction(direction).height(Length::Fixed(height)).width(Fill).style(theme::scrollbar);
    container(area).style(preview_style::stage).into()
}

fn markdown_body<'a>(items: &'a [markdown::Item], look: &Theme) -> Element<'a, Message> {
    let k = theme::tokens(look);
    let mut style = markdown::Style::from(look);
    style.font = theme::UI;
    style.inline_code_font = theme::MONO;
    style.code_block_font = theme::MONO;
    style.inline_code_color = k.ink;
    style.inline_code_highlight.background = theme::alpha(k.ink, 0.1).into();
    let mut settings = markdown::Settings::with_text_size(14, style);
    settings.code_size = theme::TEXT_BODY.into();
    markdown::view(items, settings).map(Message::PreviewLink)
}

fn grid<'a>(header: &'a [String], rows: &'a [Vec<String>], more: usize) -> Element<'a, Message> {
    let columns = header.iter().enumerate().map(|(i, title)| {
        table::column(
            text(title.as_str()).size(theme::TEXT_SM).font(theme::UI_BOLD).wrapping(Wrapping::None),
            move |row: &'a Vec<String>| {
                text(row.get(i).map_or("", String::as_str)).size(theme::TEXT_SM).font(theme::MONO).wrapping(Wrapping::None)
            },
        )
    });
    let mut c = column![table(columns, rows).padding_x(10).padding_y(5)].spacing(8);
    if more > 0 {
        c = c.push(text(format!("… +{more}")).size(theme::TEXT_XS).style(theme::ink3));
    }
    c.into()
}

const WAVE_H: f32 = 84.0;
const CONTROLS_H: f32 = 64.0;
/// Respiro entre a moldura do palco e a imagem.
const STAGE_PAD: f32 = 10.0;

/// Áudio, vídeo ou GIF: quadro ou capa, forma de onda, dados e os controles.
fn media<'a>(content: &'a Preview, height: f32, playing: Option<&'a Playing>) -> Element<'a, Message> {
    let Preview::Media { poster, wave, info, duration, looping, sound, .. } = content else { return column![].into() };
    let running = playing.is_some_and(Playing::is_running);
    let position = playing.map_or(0.0, |p| p.position);
    let controls_h = if *looping { 0.0 } else { CONTROLS_H };
    let wave_h = if wave.is_some() { WAVE_H } else { 0.0 };
    let stage_h = (height - controls_h - wave_h).max(80.0);
    let stage: Element<_> = match playing.and_then(|p| p.frame.as_ref()).or(poster.as_ref()) {
        Some(frame) => staged(
            image(frame.clone()).content_fit(ContentFit::Contain).width(Fill).height(stage_h - 2.0 * STAGE_PAD).border_radius(8),
            stage_h,
        ),
        None => staged(icon(Icon::Audio, 72.0, theme::now().hues.ice), stage_h),
    };
    let mut left = Column::new().spacing(8).width(Fill).push(stage);
    if let Some(wave) = wave {
        left = left.push(image(wave.clone()).content_fit(ContentFit::Fill).width(Fill).height(WAVE_H - 8.0));
    }
    if !*looping {
        let toggle = button(icon(if running { Icon::Pause } else { Icon::Play }, 16.0, theme::now().ink))
            .padding(10)
            .on_press(Message::PlayToggle)
            .style(preview_style::play);
        let total = if *duration > 0.0 { crate::media::clock(*duration) } else { "--:--".into() };
        let time = text(format!("{} / {total}", crate::media::clock(position.max(0.0)))).font(theme::MONO).size(theme::TEXT_SM);
        let seek = slider(0.0..=duration.max(1.0), position.min(*duration), Message::PlayScrub).step(0.1).on_release(Message::PlayScrubEnd);
        let mut bar = row![toggle, seek, time, kbd("P".into()), kbd("J".into()), kbd("L".into())].spacing(10).align_y(Alignment::Center);
        if *sound {
            let dock = button(row![icon(Icon::Dock, 15.0, theme::now().ink2), text(tr("Compacto")).size(theme::TEXT_SM)].spacing(6))
                .padding([6, 10])
                .on_press(Message::PlayDock)
                .style(theme::ghost);
            let tip = text(tr("Continuar ouvindo no rodapé enquanto navega")).size(theme::TEXT_SM);
            bar = bar.push(tooltip(dock, tip, tooltip::Position::Top).padding(8).style(theme::tooltip)).push(kbd("M".into()));
        }
        left = left.push(container(bar).padding([8, 12]).width(Fill).style(preview_style::tray));
    }
    row![left, info_table(info)].spacing(18).into()
}

/// O conteúdo; `height` é a altura disponível e `look`, o tema ativo.
pub fn body<'a>(content: Option<&'a Preview>, height: f32, look: &Theme, playing: Option<&'a Playing>) -> Element<'a, Message> {
    match content {
        Some(content @ Preview::Media { .. }) => media(content, height, playing),
        None => center(text(tr("Carregando…")).style(theme::ink3)).height(240).into(),
        Some(Preview::Image { handle, info, .. }) => row![
            staged(
                image(handle.clone()).content_fit(ContentFit::ScaleDown).width(Fill).height(height - 2.0 * STAGE_PAD).border_radius(8),
                height
            ),
            info_table(info)
        ]
        .spacing(18)
        .into(),
        Some(Preview::Text { content, truncated }) => {
            boxed(text(content.as_str()).font(theme::MONO).size(theme::TEXT_BODY), *truncated, height, false)
        }
        Some(Preview::Code { spans, truncated, .. }) => {
            let spans: Vec<Span<'a, ()>> = spans.iter().map(|(s, c)| span(s.as_str()).color(*c)).collect();
            boxed(
                rich_text(spans).font(theme::MONO).size(theme::TEXT_BODY).on_link_click(|_: ()| Message::CloseOverlay),
                *truncated,
                height,
                false,
            )
        }
        Some(Preview::Markdown { items, truncated, .. }) => boxed(markdown_body(items, look), *truncated, height, false),
        Some(Preview::Table { header, rows, more, truncated }) => boxed(grid(header, rows, *more), *truncated, height, true),
        Some(Preview::Folder { dirs, files, bytes, more }) => {
            let plus = if *more { "+" } else { "" };
            center(
                column![
                    badge(Icon::Folder, theme::now().hues.ice),
                    text(trf(
                        "{} pastas · {} arquivos · {}",
                        &[&format!("{dirs}{plus}"), &format!("{files}{plus}"), &format!("{}{plus}", human_size(*bytes))]
                    ))
                    .size(theme::TEXT_BODY)
                    .style(theme::ink2)
                ]
                .spacing(14)
                .align_x(Alignment::Center),
            )
            .height(200)
            .into()
        }
        Some(Preview::Other { info }) => {
            let empty = column![badge(Icon::File, theme::now().hues.steel), text(tr("Sem imagem para este tipo")).style(theme::ink3)]
                .spacing(12)
                .align_x(Alignment::Center);
            row![staged(empty, 220.0), info_table(info)].spacing(18).into()
        }
        Some(Preview::Error(e)) => {
            let why = text(tr("Não foi possível mostrar: {}").replace("{}", tr(e))).style(theme::danger);
            staged(column![badge(Icon::Info, theme::now().danger), why].spacing(12).align_x(Alignment::Center), 200.0)
        }
    }
}

/// Ficha do tipo, nome, linha de dados (tipo · tamanho · posição) e o seletor Formatado/Bruto.
pub fn title<'a>(
    chip: Option<Element<'a, Message>>,
    name: String,
    sub: String,
    raw: bool,
    content: Option<&'a Preview>,
) -> Element<'a, Message> {
    let mode = |label: &'static str, value: bool| {
        button(text(tr(label)).size(theme::TEXT_SM))
            .padding(Padding::from([4, 12]))
            .on_press(Message::PreviewRaw(value))
            .style(move |t: &Theme, s| preview_style::segment(t, s, raw == value))
    };
    let names = column![
        text(name).font(theme::DISPLAY).size(theme::TEXT_HEAD).wrapping(Wrapping::None),
        text(sub).size(theme::TEXT_SM).style(theme::ink3).wrapping(Wrapping::None)
    ]
    .spacing(2)
    .width(Fill)
    .clip(true);
    let mut line = row![].push(chip).push(names).spacing(12).align_y(Alignment::Center);
    // pasta não tem conteúdo bruto
    if !matches!(content, Some(Preview::Folder { .. })) {
        let modes = container(row![mode("Formatado", false), mode("Bruto", true)].spacing(2)).padding(3).style(preview_style::segments);
        line = line.push(modes).push(kbd("R".into()));
    }
    line.push(super::close_gap()).into()
}

/// Rodapé discreto com os atalhos da prévia.
pub fn hints<'a>() -> Element<'a, Message> {
    let hint = |key: &'static str, label: &'static str| {
        row![kbd(key.into()), text(tr(label)).size(theme::TEXT_XS).style(theme::ink3)].spacing(6).align_y(Alignment::Center)
    };
    container(row![hint("↑↓", "navega"), hint("Enter", "abre"), hint("Espaço", "fecha")].spacing(18)).center_x(Fill).into()
}
