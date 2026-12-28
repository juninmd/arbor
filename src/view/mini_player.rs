//! Mini player do rodapé (modo compacto da prévia): segue tocando enquanto se navega por outras pastas.

use crate::app::{Message, Playing};
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, image, responsive, row, scrollable, slider, text, tooltip, Column};
use iced::{Alignment, ContentFit, Element, Fill, Length, Padding};

const COVER: f32 = 40.0;
/// Altura da barra com a playlist recolhida: capa, respiros e o filete de cima.
pub const DOCK_H: f32 = COVER + 13.0;
const SEEK_W: f32 = 360.0;
/// Abaixo desta largura os botões de 10 s saem (J e L continuam na prévia).
const NARROW: f32 = 860.0;
/// Altura da lista da playlist aberta: cerca de seis faixas, o resto rola.
const LIST_H: f32 = 216.0;

fn control<'a>(ic: Icon, size: f32, tip: &'static str, msg: Option<Message>) -> Element<'a, Message> {
    let color = if msg.is_some() { theme::now().ink2 } else { theme::now().ink3 };
    let b = button(icon(ic, size, color)).padding(7).on_press_maybe(msg).style(theme::ghost);
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Top).padding(8).style(theme::tooltip).into()
}

pub fn bar(p: &Playing, list_open: bool) -> Element<'_, Message> {
    // a linha se ajusta à largura: em janela estreita os saltos de 10 s saem antes de algo ser cortado
    let line = responsive(move |size| line(p, list_open, size.width)).height(Length::Shrink);
    let bar = container(line).width(Fill).padding(Padding::from([6, 14]));
    let body: Element<_> = if list_open && p.queue.len() > 1 { column![list(p, p.index()), bar].into() } else { bar.into() };
    container(body).width(Fill).style(theme::surface).into()
}

fn line(p: &Playing, list_open: bool, width: f32) -> Element<'_, Message> {
    let running = p.is_running();
    // vídeo mostra o quadro atual; áudio, a capa
    let cover: Element<_> = match p.frame.as_ref().or(p.poster.as_ref()) {
        Some(h) => image(h.clone()).width(COVER).height(COVER).content_fit(ContentFit::Cover).border_radius(8).into(),
        None => container(icon(Icon::Audio, 20.0, theme::now().hues.ice)).center(COVER).style(theme::kbd).into(),
    };
    // nome comprido é recortado no espaço dele, sem passar por cima dos botões
    let name = container(text(p.label.as_str()).size(theme::TEXT_BODY).wrapping(Wrapping::None)).width(Length::FillPortion(2)).clip(true);
    let toggle = button(icon(if running { Icon::Pause } else { Icon::Play }, 15.0, theme::now().ink))
        .padding([7, 11])
        .on_press(Message::PlayToggle)
        .style(theme::pill(theme::now().accent, running));
    let total = if p.duration > 0.0 { crate::media::clock(p.duration) } else { "--:--".into() };
    let time = text(format!("{} / {total}", crate::media::clock(p.position.max(0.0))))
        .font(theme::MONO)
        .size(theme::TEXT_SM)
        .wrapping(Wrapping::None);
    let seek = slider(0.0..=p.duration.max(1.0), p.position.min(p.duration.max(1.0)), Message::PlayScrub)
        .step(0.1)
        .on_release(Message::PlayScrubEnd);
    let seek = container(seek).max_width(SEEK_W).width(Length::FillPortion(3));
    let index = p.index();
    let len = p.queue.len();
    let skips = width >= NARROW;
    let mut line = row![cover, name];
    if len > 1 {
        line = line.push(control(Icon::Previous, 14.0, tr("Faixa anterior"), index.map(|_| Message::PlayStep(-1))));
    }
    if skips {
        line = line.push(control(Icon::Rewind, 14.0, tr("Voltar 10 s"), Some(Message::PlaySkip(-10.0))));
    }
    line = line.push(toggle);
    if skips {
        line = line.push(control(Icon::FastForward, 14.0, tr("Avançar 10 s"), Some(Message::PlaySkip(10.0))));
    }
    if len > 1 {
        let next = index.filter(|&i| i + 1 < len).map(|_| Message::PlayStep(1));
        line = line.push(control(Icon::Next, 14.0, tr("Próxima faixa"), next));
    }
    line = line.push(seek).push(time);
    if len > 1 {
        line = line.push(list_button(index, len, list_open));
    }
    line.push(control(Icon::WinMax, 14.0, tr("Abrir a prévia"), Some(Message::PlayExpand)))
        .push(control(Icon::WinClose, 13.0, tr("Fechar o player"), Some(Message::PlayClose)))
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
}

/// "3/12" com o ícone de lista: mostra ou recolhe a playlist.
fn list_button<'a>(index: Option<usize>, len: usize, open: bool) -> Element<'a, Message> {
    let at = index.map_or_else(|| "–".to_string(), |i| (i + 1).to_string());
    let label = row![icon(Icon::List, 14.0, theme::now().ink2), text(format!("{at}/{len}")).font(theme::MONO).size(theme::TEXT_SM)]
        .spacing(6)
        .align_y(Alignment::Center);
    let b = button(label).padding([6, 10]).on_press(Message::PlaylistToggle).style(theme::pill(theme::now().accent, open));
    let tip = if open { tr("Recolher a playlist") } else { tr("Mostrar a playlist") };
    tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Top).padding(8).style(theme::tooltip).into()
}

/// Os arquivos de áudio e vídeo da pasta; o que toca fica destacado.
fn list(p: &Playing, index: Option<usize>) -> Element<'_, Message> {
    let hues = theme::now().hues;
    let rows = p.queue.iter().enumerate().map(|(i, path)| {
        let current = index == Some(i);
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let (ic, color) = if crate::thumbs::is_video(path) { (Icon::Video, hues.rose) } else { (Icon::Audio, hues.amber) };
        let num = text(format!("{:>2}", i + 1)).font(theme::MONO).size(theme::TEXT_SM).style(theme::ink3).width(Length::Fixed(28.0));
        let lead: Element<_> = if current { icon(Icon::Play, 13.0, theme::now().accent) } else { icon(ic, 14.0, color) };
        let content = row![num, lead, container(text(name).size(theme::TEXT_BODY).wrapping(Wrapping::None)).width(Fill).clip(true)]
            .spacing(10)
            .align_y(Alignment::Center);
        let b = button(content).width(Fill).padding([5, 10]).on_press(Message::PlayPick(i));
        let b = if current { b.style(theme::pill(theme::now().accent, true)) } else { b.style(theme::ghost) };
        b.into()
    });
    let title = text(tr("Playlist da pasta")).size(theme::TEXT_SM).style(theme::ink3);
    let col = Column::with_children(rows).spacing(2);
    let height = (p.queue.len() as f32 * 32.0).min(LIST_H);
    column![
        container(title).padding(Padding::from([8, 14]).bottom(2)),
        scrollable(container(col).padding([4, 14]))
            .direction(theme::side_scrollbar())
            .height(Length::Fixed(height + 8.0))
            .style(theme::scrollbar),
    ]
    .into()
}
