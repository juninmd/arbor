//! Painel de detalhes à direita (Alt+Shift+P): preview, nome e propriedades do item sob o cursor.

use super::{drive_of, entry_chip, entry_kind};
use crate::app::{App, Message};
use crate::commands::Cmd;
use crate::i18n::{tr, trf};
use crate::media::Preview;
use crate::theme;
use arbor_core::{human_count, human_size};
use iced::widget::text::Wrapping;
use iced::widget::{button, center, column, container, image, row, scrollable, text, Column};
use iced::{Alignment, ContentFit, Element, Fill, Theme};

pub fn panel(app: &App) -> Element<'_, Message> {
    let tab = app.tab();
    let mut col = Column::new().spacing(14);
    let selected = tab.selected.len();
    match (tab.current(), &app.details) {
        _ if selected > 1 => {
            let bytes: u64 = tab.entries.iter().filter(|e| tab.selected.contains(&e.path)).map(|e| e.size).sum();
            col = col
                .push(text(trf("{} itens selecionados", &[&human_count(selected)])).font(theme::DISPLAY).size(theme::TEXT_TITLE))
                .push(text(trf("{} no total (arquivos)", &[&human_size(bytes)])).size(theme::TEXT_BODY).style(theme::ink2));
            if app.selected_pair().is_some() {
                col = col.push(
                    button(text(tr("Ver diferenças")).size(theme::TEXT_SM))
                        .on_press(Message::Run(Cmd::CompareFiles))
                        .padding([6, 12])
                        .style(theme::pill(theme::now().accent, false)),
                );
            }
        }
        (Some(e), Some(d)) if d.path == e.path => {
            let hero: Element<_> = match &d.preview {
                Some(Preview::Media { poster: Some(handle), .. } | Preview::Media { wave: Some(handle), .. })
                | Some(Preview::Image { handle, .. }) => {
                    image(handle.clone()).content_fit(ContentFit::Contain).width(Fill).height(180).border_radius(10).into()
                }
                Some(p) if p.head(1).is_some() => {
                    let head = p.head(14).unwrap_or_default();
                    container(text(head).font(theme::MONO).size(theme::TEXT_XS).wrapping(Wrapping::None))
                        .padding(10)
                        .width(Fill)
                        .height(180)
                        .clip(true)
                        .style(|t: &Theme| iced::widget::container::Style {
                            background: Some(theme::alpha(theme::tokens(t).void, 0.45).into()),
                            border: iced::border::rounded(10),
                            ..Default::default()
                        })
                        .into()
                }
                _ => {
                    center(entry_chip(entry_kind(e, drive_of(app, tab, e)), 84.0, e.hidden, tab.repos.contains(&e.path))).height(150).into()
                }
            };
            col = col.push(hero).push(text(e.name.as_str()).font(theme::DISPLAY).size(theme::TEXT_TITLE));
            if let Some(Preview::Folder { dirs, files, bytes, more }) = &d.preview {
                let plus = if *more { "+" } else { "" };
                col = col.push(
                    text(format!(
                        "{} · {} · {}{plus}",
                        super::props_view::count(*dirs, plus, "pasta", "pastas"),
                        super::props_view::count(*files, plus, "arquivo", "arquivos"),
                        human_size(*bytes)
                    ))
                    .size(theme::TEXT_SM)
                    .style(theme::ink2),
                );
            }
            let mut table = Column::new().spacing(10);
            if let Some(link) = &d.link {
                let mut lcol = column![
                    text(tr("Destino do link")).size(theme::TEXT_XS).style(theme::ink3),
                    text(format!("→ {}", link.target.display())).font(theme::MONO).size(theme::TEXT_XS).wrapping(Wrapping::Glyph),
                ]
                .spacing(4);
                if link.broken {
                    lcol = lcol.push(container(text(tr("Link quebrado")).size(theme::TEXT_XS).style(theme::danger)).padding([2, 7]).style(
                        |t: &Theme| container::Style {
                            background: Some(theme::alpha(theme::tokens(t).danger, 0.14).into()),
                            border: iced::Border { color: theme::alpha(theme::tokens(t).danger, 0.35), width: 1.0, radius: 6.0.into() },
                            ..Default::default()
                        },
                    ));
                } else {
                    let target = link.resolved.clone();
                    lcol = lcol.push(
                        button(text(tr("Ir para o destino")).size(theme::TEXT_SM))
                            .on_press(Message::GoToLinkTarget(target))
                            .padding([4, 10])
                            .style(theme::pill(theme::now().hues.iris, false)),
                    );
                }
                table = table.push(lcol);
            }
            if let Some(c) = tab.git.as_ref().and_then(|g| g.children.get(&e.path)) {
                table = table
                    .push(column![text("Git").size(theme::TEXT_XS).style(theme::ink3), text(c.label()).size(theme::TEXT_BODY)].spacing(2));
            }
            for (k, v) in &d.props {
                table = table.push(
                    column![
                        text(tr(k)).size(theme::TEXT_XS).style(theme::ink3),
                        text(crate::props::shown_value(k, v)).size(theme::TEXT_BODY)
                    ]
                    .spacing(2),
                );
            }
            if let Some(Preview::Image { info, .. } | Preview::Media { info, .. } | Preview::Other { info }) = &d.preview {
                for (k, v) in info.iter().filter(|(k, _)| !d.props.iter().any(|(p, _)| p == k)) {
                    table = table.push(
                        column![text(tr(k)).size(theme::TEXT_XS).style(theme::ink3), text(v.as_str()).size(theme::TEXT_BODY)].spacing(2),
                    );
                }
            }
            if !e.is_dir {
                table = table.push(match &d.hash {
                    Some(h) => column![
                        text("SHA-256").size(theme::TEXT_XS).style(theme::ink3),
                        text(h.as_str()).font(theme::MONO).size(theme::TEXT_XS).wrapping(Wrapping::Glyph)
                    ]
                    .spacing(2)
                    .into(),
                    None => Element::from(
                        button(text(tr("Calcular SHA-256")).size(theme::TEXT_SM))
                            .on_press(Message::HashFile(d.path.clone()))
                            .padding([6, 12])
                            .style(theme::pill(theme::now().accent, false)),
                    ),
                });
            }
            col = col.push(table);
        }
        (Some(_), _) => col = col.push(center(text(tr("Carregando…")).style(theme::ink3)).height(120)),
        (None, _) => {
            col = col
                .push(
                    text(format!("{} ({})", tab.title(), tr("{} itens").replace("{}", &human_count(tab.view.len()))))
                        .font(theme::DISPLAY)
                        .size(theme::TEXT_TITLE),
                )
                .push(
                    row![text(tr("Selecione um item para ver o preview e as propriedades.")).size(theme::TEXT_BODY).style(theme::ink2)]
                        .align_y(Alignment::Center),
                );
        }
    }
    let body = scrollable(col.padding(16)).height(Fill).style(theme::scrollbar);
    container(body).width(app.details_w).height(Fill).style(|t| theme::glass(t, false)).into()
}
