//! Preview (Espaço): título com a troca Formatado/Bruto e o corpo de cada tipo de conteúdo.

use crate::app::{Message, Playing};
use crate::i18n::tr;
use crate::media::Preview;
use crate::theme;
use arbor_core::human_size;
use iced::widget::text::{Span, Wrapping};
use iced::widget::{
    button, center, column, container, image, markdown, rich_text, row, scrollable, slider, span, table, text, tooltip, Column,
};
use iced::{Alignment, ContentFit, Element, Fill, Length, Padding, Theme};

use super::kbd;
use crate::theme::{icon, Icon};

fn info_table(info: &[(String, String)]) -> Element<'_, Message> {
    let mut c = Column::new().spacing(8);
    for (k, v) in info {
        c = c.push(
            row![
                text(tr(k.as_str())).size(theme::TEXT_SM).style(theme::ink3).width(Fill),
                text(v.as_str()).font(theme::MONO).size(theme::TEXT_SM)
            ]
            .spacing(10),
        );
    }
    scrollable(c).width(270).style(theme::scrollbar).into()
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
    let area = scrollable(c.padding(14)).direction(direction).height(Length::Fixed(height)).width(Fill).style(theme::scrollbar);
    container(area)
        .style(|t: &Theme| iced::widget::container::Style {
            background: Some(theme::alpha(theme::tokens(t).void, 0.45).into()),
            border: iced::border::rounded(12),
            ..Default::default()
        })
        .into()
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
const CONTROLS_H: f32 = 44.0;

/// Áudio, vídeo ou GIF: quadro ou capa, forma de onda, dados e os controles.
fn media<'a>(content: &'a Preview, height: f32, playing: Option<&'a Playing>) -> Element<'a, Message> {
    let Preview::Media { poster, wave, info, duration, looping, sound, .. } = content else { return column![].into() };
    let running = playing.is_some_and(Playing::is_running);
    let position = playing.map_or(0.0, |p| p.position);
    let controls_h = if *looping { 0.0 } else { CONTROLS_H };
    let wave_h = if wave.is_some() { WAVE_H } else { 0.0 };
    let stage_h = (height - controls_h - wave_h).max(80.0);
    let stage: Element<_> = match playing.and_then(|p| p.frame.as_ref()).or(poster.as_ref()) {
        Some(frame) => image(frame.clone()).content_fit(ContentFit::Contain).width(Fill).height(stage_h).border_radius(12).into(),
        None => center(icon(Icon::Audio, 72.0, theme::now().hues.ice)).width(Fill).height(stage_h).into(),
    };
    let mut left = Column::new().spacing(8).width(Fill).push(stage);
    if let Some(wave) = wave {
        left = left.push(image(wave.clone()).content_fit(ContentFit::Fill).width(Fill).height(WAVE_H - 8.0));
    }
    if !*looping {
        let toggle = button(icon(if running { Icon::Pause } else { Icon::Play }, 16.0, theme::now().ink))
            .padding([8, 12])
            .on_press(Message::PlayToggle)
            .style(theme::pill(theme::now().accent, running));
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
        left = left.push(bar);
    }
    row![left, info_table(info)].spacing(18).into()
}

/// O conteúdo; `height` é a altura disponível e `look`, o tema ativo.
pub fn body<'a>(content: Option<&'a Preview>, height: f32, look: &Theme, playing: Option<&'a Playing>) -> Element<'a, Message> {
    match content {
        Some(content @ Preview::Media { .. }) => media(content, height, playing),
        None => center(text(tr("Carregando…")).style(theme::ink3)).height(240).into(),
        Some(Preview::Image { handle, info, .. }) => row![
            image(handle.clone()).content_fit(ContentFit::ScaleDown).width(Fill).height(Length::Fixed(height)).border_radius(12),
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
                    icon(Icon::Folder, 64.0, theme::now().hues.ice),
                    text(format!("{dirs}{plus} pastas · {files}{plus} arquivos · {}{plus}", human_size(*bytes)))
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
            column![center(text(tr("Sem imagem para este tipo")).style(theme::ink3)).height(120), info_table(info)].into()
        }
        Some(Preview::Error(e)) => {
            center(text(tr("Não foi possível mostrar: {}").replace("{}", tr(e))).style(theme::danger)).height(160).into()
        }
    }
}

/// Nome do arquivo, o seletor Formatado/Bruto e os atalhos.
pub fn title<'a>(name: String, raw: bool, content: Option<&'a Preview>) -> Element<'a, Message> {
    let mode = |label: &'static str, value: bool| {
        button(text(tr(label)).size(theme::TEXT_SM))
            .padding(Padding::from([3, 10]))
            .on_press(Message::PreviewRaw(value))
            .style(move |t: &Theme, s| theme::place(t, s, raw == value))
    };
    let mut line = row![text(name).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill).wrapping(Wrapping::None)]
        .spacing(6)
        .align_y(Alignment::Center);
    // pasta não tem conteúdo bruto
    if !matches!(content, Some(Preview::Folder { .. })) {
        line = line.push(mode("Formatado", false)).push(mode("Bruto", true)).push(kbd("R".into()));
    }
    line.push(kbd("↑↓".into()))
        .push(text(tr("navega")).size(theme::TEXT_XS).style(theme::ink3))
        .push(kbd("Enter".into()))
        .push(text(tr("abre")).size(theme::TEXT_XS).style(theme::ink3))
        .push(kbd("Espaço".into()))
        .push(text(tr("fecha")).size(theme::TEXT_XS).style(theme::ink3))
        .push(super::close_gap())
        .into()
}
