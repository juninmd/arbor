//! Janela "Configurações": abas por assunto, cada linha com rótulo, dica e o controle (liga/desliga ou opções).
//! Desenha o catálogo de `prefs`; a aba Aparência ganha a grade de temas e a de Atalhos lista os comandos.

use super::{kbd, separator, sheet as card};
use crate::app::Message;
use crate::commands::{self, Cmd};
use crate::i18n::tr;
use crate::palettes::{self, Family, Palette};
use crate::prefs::{self, Kind, Pref, Tab, TABS};
use crate::theme;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, scrollable, space, text, Column, Row};
use iced::{Alignment, Element, Fill};

const MAX_W: f32 = 680.0;
/// Abaixo disto a janela compacta: abas menores, controles embaixo do rótulo e menos temas por linha.
const NARROW: f32 = 780.0;
const SWATCH_W: f32 = 118.0;

pub fn sheet<'a>(tab: usize, window: iced::Size) -> Element<'a, Message> {
    let window_w = window.width;
    let narrow = window_w < NARROW;
    // o corpo acompanha a altura da janela (margens, cabeçalho, abas e rodapé ocupam uns 330 px)
    let body_h = (window.height - 330.0).clamp(160.0, 600.0);
    let current = TABS[tab.min(TABS.len() - 1)];
    let tabs: Row<_> = TABS.iter().enumerate().fold(Row::new().spacing(2), |r, (i, t)| {
        let label = text(tr(t.label())).size(if narrow { theme::TEXT_SM } else { theme::TEXT_BODY }).wrapping(Wrapping::None);
        let selected = *t == current;
        r.push(
            button(label)
                .padding(if narrow { [6, 8] } else { [7, 14] })
                .on_press(Message::SettingsTab(i))
                .style(move |th, s| theme::win_tab(th, s, selected)),
        )
    });
    let head = row![
        text(tr("Configurações")).font(theme::DISPLAY).size(theme::TEXT_TITLE).width(Fill),
        button(text(tr("Fechar")).size(theme::TEXT_BODY)).padding([6, 14]).on_press(Message::CloseOverlay).style(theme::ghost)
    ]
    .align_y(Alignment::Center);
    let body: Element<_> = match current {
        Tab::Shortcuts => shortcuts(),
        tab => {
            let mut rows = Column::new().spacing(4);
            for p in prefs::of_tab(tab) {
                rows = rows.push(pref_row(p, narrow));
            }
            if tab == Tab::Appearance {
                rows = rows.push(themes(window_w));
            }
            scrollable(rows.padding([0, 6]).width(Fill)).style(theme::scrollbar).into()
        }
    };
    let hint = row![
        kbd("←→".into()),
        text(tr("troca de aba")).size(theme::TEXT_SM).style(theme::ink3),
        kbd("Esc".into()),
        text(tr("fecha")).size(theme::TEXT_SM).style(theme::ink3),
        space().width(Fill),
        text(tr("Tudo é salvo na hora")).size(theme::TEXT_SM).style(theme::ink3),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    card(
        column![
            head,
            scrollable(tabs).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
            separator(),
            container(body).height(body_h),
            separator(),
            hint
        ]
        .spacing(12),
        MAX_W,
    )
}

fn pref_row<'a>(p: &'static Pref, narrow: bool) -> Element<'a, Message> {
    let label = column![
        text(tr(p.label)).size(theme::TEXT_BODY),
        text(tr(p.hint)).size(theme::TEXT_SM).style(theme::ink3).wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(2)
    .width(Fill);
    let reset: Element<_> = if p.is_default() {
        space().width(0).into()
    } else {
        button(text("↺").size(theme::TEXT_BODY)).padding([4, 8]).on_press(Message::PrefReset(p.key)).style(theme::ghost).into()
    };
    let control = control(p);
    // com muitas opções a linha não cabe ao lado do rótulo: vão para baixo e quebram
    let many = matches!(&p.kind, Kind::Choice { options, .. } if options.len() > 3);
    let line: Element<_> = if narrow || many {
        column![label, row![control, reset].spacing(6).align_y(Alignment::Center)].spacing(8).into()
    } else {
        row![label, control, reset].spacing(10).align_y(Alignment::Center).into()
    };
    container(line).padding([9, 10]).width(Fill).style(theme::card_rest).into()
}

fn control<'a>(p: &'static Pref) -> Element<'a, Message> {
    let now = p.get();
    match &p.kind {
        Kind::Bool { .. } => {
            let on = now == "true";
            let mark = if on { tr("Ligado") } else { tr("Desligado") };
            button(text(mark).size(theme::TEXT_SM).wrapping(Wrapping::None))
                .padding([5, 12])
                .on_press(Message::Pref { key: p.key, value: Some((!on).to_string()) })
                .style(move |t, s| theme::toggle(t, s, on))
                .into()
        }
        Kind::Choice { options, .. } => {
            // até três opções ficam ao lado do rótulo; mais que isso, a fileira ocupa a largura e quebra
            let mut r = Row::new().spacing(2);
            for (value, label) in options.iter() {
                let picked = now == *value;
                // nomes de idioma ficam na própria língua
                let shown = if (p.key == "lang" && *value != crate::i18n::AUTO) || p.key.starts_with("theme_") {
                    (*label).to_string()
                } else {
                    tr(label).to_string()
                };
                r = r.push(
                    button(text(shown).size(theme::TEXT_SM).wrapping(Wrapping::None))
                        .padding([5, 10])
                        .on_press(Message::Pref { key: p.key, value: Some((*value).to_string()) })
                        .style(move |t, s| theme::tab(t, s, picked, true)),
                );
            }
            if options.len() > 3 {
                r.width(Fill).wrap().vertical_spacing(2).into()
            } else {
                r.into()
            }
        }
    }
}

fn themes<'a>(window_w: f32) -> Element<'a, Message> {
    // largura útil do cartão (com margem) dividida pela de cada amostra
    let per_row = (((window_w - 80.0).min(MAX_W) - 56.0) / (SWATCH_W + 6.0)).floor().max(2.0) as usize;
    let mut col = Column::new().spacing(8).padding([6, 4]);
    col = col.push(text(tr("Tema")).font(theme::DISPLAY).size(theme::TEXT_HEAD));
    for (family, title) in [(Family::Glass, "Vidro com aurora"), (Family::Solid, "Escuros sólidos"), (Family::Light, "Claros")] {
        let items: Vec<Palette> = palettes::ALL.iter().copied().filter(|p| p.family() == family).collect();
        col = col.push(text(tr(title)).size(theme::TEXT_SM).style(theme::ink3));
        for chunk in items.chunks(per_row) {
            col = col.push(chunk.iter().fold(Row::new().spacing(6), |r, p| r.push(swatch(*p))));
        }
    }
    col.push(space().height(6)).into()
}

fn swatch<'a>(p: Palette) -> Element<'a, Message> {
    let k = p.tokens();
    let active = palettes::current() == p;
    let preview = container(
        row![
            container(space().width(8).height(8)).style(move |_: &iced::Theme| bg(k.accent)),
            container(space().width(8).height(8)).style(move |_: &iced::Theme| bg(k.accent2)),
        ]
        .spacing(4),
    )
    .padding(6)
    .width(Fill)
    .style(move |_: &iced::Theme| iced::widget::container::Style {
        background: Some(k.void.into()),
        border: iced::Border { color: k.stroke_hi, width: 1.0, radius: 6.0.into() },
        ..Default::default()
    });
    button(column![preview, text(p.name()).size(theme::TEXT_SM).wrapping(Wrapping::None)].spacing(4))
        .padding(5)
        .width(SWATCH_W)
        .on_press(Message::PickTheme(p))
        .style(move |t, s| theme::place(t, s, active))
        .into()
}

fn bg(c: iced::Color) -> iced::widget::container::Style {
    iced::widget::container::Style { background: Some(c.into()), border: iced::border::rounded(4), ..Default::default() }
}

fn shortcuts<'a>() -> Element<'a, Message> {
    let mut col = Column::new().spacing(2).padding([0, 6]).width(Fill);
    for cmd in commands::ALL.iter().copied().chain([Cmd::Palette]).filter(|c| !c.shortcut().is_empty()) {
        col = col.push(
            row![text(cmd.label()).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None), kbd(cmd.shortcut())]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding([4, 8]),
        );
    }
    let edit = row![
        button(text(tr("Editar atalhos")).size(theme::TEXT_BODY))
            .padding([6, 12])
            .on_press(Message::Run(Cmd::EditKeys))
            .style(theme::ghost),
        button(text(tr("Recarregar atalhos")).size(theme::TEXT_BODY))
            .padding([6, 12])
            .on_press(Message::Run(Cmd::ReloadKeys))
            .style(theme::ghost),
    ]
    .spacing(6);
    column![edit, scrollable(col).style(theme::scrollbar).height(Fill)].spacing(8).into()
}
