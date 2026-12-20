//! Mini player do rodapé (modo compacto da prévia): segue tocando enquanto se navega por outras pastas.

use crate::app::{Message, Playing};
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, image, row, slider, text, tooltip};
use iced::{Alignment, ContentFit, Element, Fill, Length, Padding};

const COVER: f32 = 40.0;
const SEEK_W: f32 = 360.0;

fn control<'a>(ic: Icon, size: f32, tip: &'static str, msg: Message) -> Element<'a, Message> {
    let b = button(icon(ic, size, theme::now().ink2)).padding(7).on_press(msg).style(theme::ghost);
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Top).padding(8).style(theme::tooltip).into()
}

pub fn bar(p: &Playing) -> Element<'_, Message> {
    let running = p.is_running();
    // vídeo mostra o quadro atual; áudio, a capa
    let cover: Element<_> = match p.frame.as_ref().or(p.poster.as_ref()) {
        Some(h) => image(h.clone()).width(COVER).height(COVER).content_fit(ContentFit::Cover).border_radius(8).into(),
        None => container(icon(Icon::Audio, 20.0, theme::now().hues.ice)).center(COVER).style(theme::kbd).into(),
    };
    let name = text(p.label.as_str()).size(theme::TEXT_BODY).wrapping(Wrapping::None).width(Fill);
    let toggle = button(icon(if running { Icon::Pause } else { Icon::Play }, 15.0, theme::now().ink))
        .padding([7, 11])
        .on_press(Message::PlayToggle)
        .style(theme::pill(theme::now().accent, running));
    let total = if p.duration > 0.0 { crate::media::clock(p.duration) } else { "--:--".into() };
    let time = text(format!("{} / {total}", crate::media::clock(p.position.max(0.0)))).font(theme::MONO).size(theme::TEXT_SM);
    let seek = slider(0.0..=p.duration.max(1.0), p.position.min(p.duration.max(1.0)), Message::PlayScrub)
        .step(0.1)
        .on_release(Message::PlayScrubEnd)
        .width(Length::Fixed(SEEK_W));
    let line = row![
        cover,
        name,
        control(Icon::Rewind, 14.0, tr("Voltar 10 s"), Message::PlaySkip(-10.0)),
        toggle,
        control(Icon::FastForward, 14.0, tr("Avançar 10 s"), Message::PlaySkip(10.0)),
        seek,
        time,
        control(Icon::WinMax, 14.0, tr("Abrir a prévia"), Message::PlayExpand),
        control(Icon::WinClose, 13.0, tr("Fechar o player"), Message::PlayClose),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    container(line).width(Fill).padding(Padding::from([6, 14])).style(theme::surface).into()
}
