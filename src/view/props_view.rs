//! Janela "Propriedades": ícone e nome no topo, tabela de rótulo e valor, e Fechar.

use super::{entry_chip, kbd, kind_for, separator, sheet as card};
use crate::app::Message;
use crate::i18n::tr;
use crate::media::Preview;
use crate::theme;
use arbor_core::human_size;
use iced::widget::text::Wrapping;
use iced::widget::{button, center, column, image, row, scrollable, space, text, Column};
use iced::{Alignment, ContentFit, Element, Fill};
use std::path::Path;

const LABEL_W: f32 = 132.0;

fn line<'a>(k: String, v: String) -> Element<'a, Message> {
    row![
        text(k).size(theme::TEXT_SM).style(theme::ink3).width(LABEL_W),
        text(v).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(12)
    .into()
}

/// Botão de "Somente leitura" e, no Linux e no macOS, a grade rwx de dono, grupo e outros.
fn permission_controls<'a>(path: &Path, list: &[(String, String)]) -> Element<'a, Message> {
    let readonly = list.iter().any(|(k, v)| k == "Somente leitura" && v == "Sim");
    let label = if readonly { "Tornar gravável" } else { "Tornar somente leitura" };
    let mut col = Column::new().spacing(8).push(
        button(text(tr(label)).size(theme::TEXT_SM))
            .padding([5, 12])
            .on_press(Message::ChangePermission { path: path.to_path_buf(), bit: None })
            .style(theme::ghost),
    );
    // "rwxr-xr-x (755)": o modo vem entre parênteses, em octal
    let mode = list
        .iter()
        .find(|(k, _)| k == "Permissões")
        .and_then(|(_, v)| v.rsplit('(').next())
        .and_then(|v| u32::from_str_radix(v.trim_end_matches(')'), 8).ok());
    if let Some(mode) = mode {
        for (who, shift) in [("Dono", 6u32), ("Grupo", 3), ("Outros", 0)] {
            let mut line = row![text(tr(who)).size(theme::TEXT_SM).style(theme::ink3).width(LABEL_W)].spacing(6).align_y(Alignment::Center);
            for (name, bit) in [("r", 4u32), ("w", 2), ("x", 1)] {
                let mask = bit << shift;
                let on = mode & mask != 0;
                let style = if on { theme::primary } else { theme::ghost };
                line = line.push(
                    button(text(name).font(theme::MONO).size(theme::TEXT_SM).align_x(Alignment::Center).width(14))
                        .padding([4, 8])
                        .on_press(Message::ChangePermission { path: path.to_path_buf(), bit: Some(mask) })
                        .style(style),
                );
            }
            col = col.push(line);
        }
    }
    col.into()
}

pub(super) fn count(n: usize, plus: &str, one: &str, many: &str) -> String {
    format!("{n}{plus} {}", if n == 1 && plus.is_empty() { one } else { many })
}

pub fn sheet<'a>(path: &'a Path, props: Option<&'a [(String, String)]>, preview: Option<&'a Preview>) -> Element<'a, Message> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
    let has = |key: &str| props.is_some_and(|p| p.iter().any(|(k, _)| k == key));
    let kind = props.and_then(|p| p.iter().find(|(k, _)| k == "Tipo")).map(|(_, v)| v.clone()).unwrap_or_default();
    let is_dir = matches!(preview, Some(Preview::Folder { .. })) || kind == "Pasta";
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let hero: Element<_> = match preview {
        Some(Preview::Media { poster: Some(handle), .. }) | Some(Preview::Image { handle, .. }) => {
            image(handle.clone()).width(56).height(56).content_fit(ContentFit::Cover).border_radius(12).into()
        }
        _ => entry_chip(kind_for(is_dir, &ext, path), 56.0, false, has("Repositório git")),
    };
    let head = row![
        hero,
        column![
            text(name).font(theme::DISPLAY).size(theme::TEXT_HEAD).wrapping(Wrapping::WordOrGlyph),
            text(crate::props::shown_kind(&kind)).size(theme::TEXT_SM).style(theme::ink3)
        ]
        .spacing(3)
        .width(Fill),
        super::close_gap()
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let table: Element<_> = match props {
        None => center(text(tr("Lendo…")).size(theme::TEXT_BODY).style(theme::ink3)).height(120).into(),
        Some(list) => {
            let mut rows = Column::new().spacing(9);
            // Pasta: o conteúdo vem da contagem do preview (com teto; "+" quando passou dele).
            if let Some(Preview::Folder { dirs, files, bytes, more }) = preview {
                let plus = if *more { "+" } else { "" };
                rows = rows.push(line(tr("Tamanho").into(), format!("{}{plus}", human_size(*bytes)))).push(line(
                    tr("Conteúdo").into(),
                    format!("{}, {}", count(*dirs, plus, "pasta", "pastas"), count(*files, plus, "arquivo", "arquivos")),
                ));
            }
            for (k, v) in list.iter().filter(|(k, _)| k != "Tipo") {
                rows = rows.push(line(tr(k).to_string(), crate::props::shown_value(k, v)));
            }
            rows = rows.push(permission_controls(path, list));
            scrollable(rows).height(iced::Length::Shrink).style(theme::scrollbar).into()
        }
    };
    let footer = row![
        kbd("Esc".into()),
        text(tr("fecha")).size(theme::TEXT_SM).style(theme::ink3),
        space().width(Fill),
        button(text(tr("Fechar")).size(theme::TEXT_BODY)).padding([7, 16]).on_press(Message::CloseOverlay).style(theme::primary),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    card(column![head, separator(), table, footer].spacing(16), 500.0)
}

#[cfg(test)]
mod tests {
    use super::count;

    #[test]
    fn folder_contents_use_singular_only_for_exactly_one() {
        assert_eq!(count(1, "", "pasta", "pastas"), "1 pasta");
        assert_eq!(count(0, "", "pasta", "pastas"), "0 pastas");
        assert_eq!(count(1, "+", "pasta", "pastas"), "1+ pastas", "contagem cortada é um mínimo");
    }
}
