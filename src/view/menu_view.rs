//! Menu flutuante do botão direito e dos botões da barra, e a lista de salto (› e histórico).
//! Cada item leva uma ficha de ícone na cor do seu grupo, o atalho numa tecla e, ao passar o
//! mouse, a pílula de destaque com a barrinha na cor do tema.

use super::menu_style::{card_style, chip, glow_bar, is_danger, keycap, ring_style, row_style};
use super::{entry_chip, kind, separator, text_w};
use crate::app::{submenu_of, App, Jump, Menu, MenuKind, Message, Sub};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::theme::{self, alpha, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, opaque, row, scrollable, space, stack, text, tooltip, Column};
use iced::{Alignment, Element, Fill, Padding, Theme};

const MENU_W: f32 = 320.0;
/// Ficha, barrinha, espaços e respiros de uma linha do menu, fora o rótulo e o atalho.
const ROW_CHROME: f32 = 3.0 + super::menu_style::CHIP + 3.0 * 9.0 + 11.0 + 2.0 * CARD_PAD + 2.0;
const ITEM_H: f32 = 32.0;
const SEP_H: f32 = 9.0;
const CARD_PAD: f32 = 6.0;
/// Cabeçalho do menu de item: ficha do arquivo, nome e tipo.
const HEAD_H: f32 = 46.0;

/// Ações rápidas no topo do menu de item, como no Windows 11: só ícones, com dica de nome e atalho.
const QUICK: [Cmd; 5] = [Cmd::Cut, Cmd::Copy, Cmd::Paste, Cmd::Rename, Cmd::Trash];
const QUICK_H: f32 = 40.0;

fn quick_row<'a>(app: &'a App, m: &'a Menu) -> Element<'a, Message> {
    let mut r = row![].spacing(4);
    for (i, item) in m.items.iter().enumerate() {
        let Some(cmd) = item.filter(|c| QUICK.contains(c)) else { continue };
        let on = app.enabled(cmd);
        let hot = m.selected == Some(i);
        let k = theme::now();
        let color = match (on, is_danger(cmd)) {
            (false, _) => alpha(k.ink3, 0.5),
            (true, true) => k.danger,
            (true, false) => k.ink,
        };
        let ic = super::commands_view::icon_of(cmd).unwrap_or(Icon::Doc);
        let b = button(container(icon(ic, 17.0, color)).center_x(Fill))
            .height(QUICK_H - 6.0)
            .width(Fill)
            .padding([8, 0])
            .on_press_maybe(on.then_some(Message::MenuRun(cmd)))
            .style(row_style(hot));
        let sc = cmd.shortcut();
        let tip = if sc.is_empty() { cmd.label().to_string() } else { format!("{}  {sc}", cmd.label()) };
        let tipped = tooltip(b, text(tip).size(theme::TEXT_SM), tooltip::Position::Top).padding(8).style(theme::tooltip);
        r = r.push(mouse_area(tipped).on_enter(Message::MenuHover(i)));
    }
    container(r).padding([2, 0]).into()
}

/// Cabeçalho do menu de item: diz sobre o que o menu age (o Explorer não diz).
fn header<'a>(app: &'a App) -> Option<Element<'a, Message>> {
    let tab = app.tab();
    let e = tab.current()?;
    let n = tab.selected.len();
    let (title, sub) = if n > 1 {
        (arbor_core::count_of(n, tr("selecionado"), tr("selecionados")), None)
    } else if e.is_dir {
        (e.name.clone(), None)
    } else {
        (e.name.clone(), Some(format!("{} · {}", super::kind_label(e), arbor_core::human_size(e.size))))
    };
    let chip = entry_chip(kind(e), 30.0, false, tab.repos.contains(&e.path));
    let title = text(title).size(theme::TEXT_BODY).font(theme::UI_BOLD).wrapping(Wrapping::None);
    let mut texts = column![title].spacing(1);
    if let Some(sub) = sub {
        texts = texts.push(text(sub).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None));
    }
    let content = row![chip, container(texts).width(Fill).clip(true)].spacing(10).align_y(Alignment::Center);
    Some(container(content).height(HEAD_H - SEP_H).padding([0, 8]).align_y(Alignment::Center).into())
}

/// Nome no menu. Os temas ficam sob "Tema", então o prefixo "Tema:" de cada um é redundante ali
/// (na paleta de comandos ele continua, para a busca).
fn menu_label(cmd: Cmd) -> &'static str {
    let label = cmd.label();
    if !format!("{cmd:?}").starts_with("Theme") {
        return label;
    }
    label.split_once([':', '：']).map_or(label, |(_, name)| name.trim_start())
}

fn divider<'a>() -> Element<'a, Message> {
    container(separator()).padding([4, 8]).into()
}

/// Largura do cartão: 320 px, ou mais quando um rótulo traduzido não cabe, sem passar da janela.
fn menu_width(app: &App, list: &[Option<Cmd>]) -> f32 {
    let widest = list
        .iter()
        .flatten()
        .map(|&cmd| {
            let sc = cmd.shortcut();
            let end = if submenu_of(cmd).is_some() {
                12.0
            } else if sc.is_empty() {
                0.0
            } else {
                text_w(&sc, theme::TEXT_XS, false) + 14.0
            };
            ROW_CHROME + text_w(menu_label(cmd), theme::TEXT_BODY, false) + end
        })
        .fold(MENU_W, f32::max);
    widest.min(app.window.width - 16.0).max(MENU_W.min(app.window.width))
}

/// Cartão de um menu (o principal ou o submenu): o conteúdo e a altura, e onde cada item começa.
fn menu_card<'a>(app: &'a App, m: &'a Menu, sub: Option<&'a Sub>) -> (Element<'a, Message>, f32, Vec<(usize, f32)>) {
    let (list, selected) = match sub {
        Some(s) => (&s.items, s.selected),
        None => (&m.items, m.selected),
    };
    let hover = if sub.is_some() { Message::SubmenuHover } else { Message::MenuHover };
    let mut col = Column::new().spacing(0);
    let mut offsets = Vec::new();
    let mut h = 0.0_f32;
    if sub.is_none() && matches!(m.kind, MenuKind::Item { .. }) {
        if let Some(head) = header(app) {
            col = col.push(head).push(divider());
            h += HEAD_H;
        }
    }
    // O menu de item ganha a fileira de ícones; nos outros os comandos ficam na lista.
    let quick = sub.is_none() && list.iter().flatten().filter(|c| QUICK.contains(c)).count() >= 3;
    let mut after_sep = true;
    if quick {
        col = col.push(quick_row(app, m)).push(divider());
        h += QUICK_H + SEP_H;
    }
    for (i, item) in list.iter().enumerate() {
        let Some(cmd) = *item else {
            if !after_sep {
                col = col.push(divider());
                h += SEP_H;
                after_sep = true;
            }
            continue;
        };
        if quick && QUICK.contains(&cmd) {
            continue;
        }
        after_sep = false;
        offsets.push((i, h));
        h += ITEM_H;
        let on = app.enabled(cmd);
        let hot = selected == Some(i) && on;
        let danger = is_danger(cmd);
        let label = text(menu_label(cmd)).size(theme::TEXT_BODY).wrapping(Wrapping::None).style(move |t: &Theme| {
            let k = theme::tokens(t);
            let color = match (on, danger) {
                (false, _) => alpha(k.ink3, 0.75),
                (true, true) => k.danger,
                (true, false) => k.ink,
            };
            text::Style { color: Some(color) }
        });
        let end: Element<_> = if submenu_of(cmd).is_some() {
            icon(Icon::Right, 12.0, if hot { theme::now().accent } else { theme::now().ink3 })
        } else {
            keycap(cmd.shortcut(), on)
        };
        // rótulo longo é cortado antes do atalho em vez de passar por cima dele
        let label = container(label).width(Fill).clip(true);
        let content = row![glow_bar(hot), chip(cmd, on, app.checked(cmd)), label, end].spacing(9).align_y(Alignment::Center);
        let b = button(content)
            .height(ITEM_H)
            .width(Fill)
            .padding(Padding::from([4, 8]).left(3.0))
            .on_press_maybe(on.then_some(Message::MenuRun(cmd)))
            .style(row_style(hot));
        col = col.push(mouse_area(b).on_enter(hover(i)));
    }
    (col.into(), h + 2.0 * CARD_PAD, offsets)
}

pub fn menu<'a>(app: &'a App, m: &'a Menu) -> Element<'a, Message> {
    let (content, h, offsets) = menu_card(app, m, None);
    let w = menu_width(app, &m.items);
    let (x, y) = place(app, m.at, w, h);
    let mut layers = stack![catcher(), card(app, content, x, y, w, h)];
    if let Some(sub) = &m.sub {
        let (content, sub_h, _) = menu_card(app, m, Some(sub));
        let sub_w = menu_width(app, &sub.items);
        let row = offsets.iter().find(|(i, _)| *i == sub.parent).map_or(0.0, |(_, top)| *top);
        // à direita do pai; sem espaço, à esquerda. Alinhado com o item, sem sair pela base da janela
        let right = x + w - 4.0;
        let sub_x = if right + sub_w + 8.0 <= app.window.width { right } else { (x - sub_w + 4.0).max(0.0) };
        let sub_y = (y + row).min(app.window.height - 8.0 - sub_h).max(0.0);
        layers = layers.push(card(app, content, sub_x, sub_y, sub_w, sub_h));
    }
    layers.into()
}

/// Clique fora fecha.
fn catcher<'a>() -> Element<'a, Message> {
    mouse_area(container(space()).width(Fill).height(Fill)).on_press(Message::CloseOverlay).on_right_press(Message::CloseOverlay).into()
}

/// Canto do cartão a partir do clique, sem passar da borda da janela.
fn place(app: &App, at: iced::Point, w: f32, h: f32) -> (f32, f32) {
    let x = at.x.min(app.window.width - w - 8.0).max(0.0);
    let room = app.window.height - 8.0;
    // sem espaço abaixo nem acima do clique, encosta no rodapé em vez de colar no topo
    let y = if at.y + h <= room {
        at.y
    } else if at.y >= h {
        at.y - h
    } else {
        (room - h).max(0.0)
    };
    (x, y)
}

fn card<'a>(app: &App, content: Element<'a, Message>, x: f32, y: f32, w: f32, h: f32) -> Element<'a, Message> {
    // abre desdobrando: altura e posição chegam ao lugar com a mesma curva dos diálogos
    let t = app.motion.overlay(std::time::Instant::now());
    // mais alto que a janela (muitos temas numa janela baixa): rola em vez de cortar
    let room = app.window.height - 8.0;
    let content: Element<_> = if h > room {
        // a barra fica ao lado: por cima, ela cobria os atalhos
        scrollable(content).direction(theme::side_scrollbar()).height(room - 2.0 * CARD_PAD).style(theme::scrollbar).into()
    } else {
        content
    };
    let mut card = container(content).width(w).padding(CARD_PAD).style(card_style);
    if t < 1.0 {
        card = card.height(h.min(room) * (0.82 + 0.18 * t)).clip(true);
    }
    let ringed = container(card).padding(1).style(ring_style);
    container(opaque(ringed)).padding(Padding::new(0.0).left((x - 1.0).max(0.0)).top(y - 1.0 + 6.0 * (1.0 - t))).into()
}

fn floating<'a>(app: &App, content: Element<'a, Message>, at: iced::Point, h: f32) -> Element<'a, Message> {
    let (x, y) = place(app, at, MENU_W, h);
    stack![catcher(), card(app, content, x, y, MENU_W, h)].into()
}

/// Até onde a lista de salto cresce antes de rolar.
const JUMP_ROWS: usize = 14;

/// Subpastas do "›" ou histórico de Voltar/Avançar.
pub fn jump<'a>(app: &'a App, j: &'a Jump) -> Element<'a, Message> {
    let note = |s: &'static str| -> Element<'a, Message> {
        floating(app, container(text(tr(s)).size(theme::TEXT_BODY).style(theme::ink3)).padding([6, 10]).into(), j.at, ITEM_H + 12.0)
    };
    let Some(items) = &j.items else { return note("Lendo…") };
    if items.is_empty() {
        return note("Sem subpastas");
    }
    let current = &app.tab().path;
    let mut col = Column::new().spacing(0);
    for (i, (label, path)) in items.iter().enumerate() {
        let hot = j.selected == Some(i);
        let here = path == current;
        let content = row![
            glow_bar(hot || here),
            icon(Icon::Folder, 14.0, theme::now().hues.ice),
            text(label.as_str()).size(theme::TEXT_BODY).width(Fill).wrapping(Wrapping::None)
        ]
        .spacing(9)
        .align_y(Alignment::Center);
        let b = button(content)
            .height(ITEM_H)
            .width(Fill)
            .padding(Padding::from([4, 8]).left(3.0))
            .on_press(Message::JumpPick(i))
            .style(row_style(hot));
        col = col.push(mouse_area(b).on_enter(Message::JumpHover(i)));
    }
    let rows = items.len().min(JUMP_ROWS) as f32;
    let list = scrollable(col).height(rows * ITEM_H).style(theme::scrollbar);
    floating(app, list.into(), j.at, rows * ITEM_H + 12.0)
}

#[cfg(test)]
mod tests {
    use super::super::commands_view::icon_of;
    use crate::app::{menu_items as items, MenuKind};

    #[test]
    fn todo_item_de_menu_tem_icone_menos_os_temas_que_mostram_a_cor() {
        let kinds = [
            MenuKind::Item { dir: true },
            MenuKind::Item { dir: false },
            MenuKind::Background,
            MenuKind::Sidebar,
            MenuKind::Sort,
            MenuKind::View,
            MenuKind::New,
            MenuKind::Columns,
            MenuKind::App,
            MenuKind::Window,
            MenuKind::CopyAs,
            MenuKind::Tab,
            MenuKind::Address,
        ];
        for kind in kinds {
            for here_virtual in [false, true] {
                for cmd in items(kind, here_virtual).into_iter().flatten() {
                    assert!(icon_of(cmd).is_some(), "{cmd:?} sem ícone em {kind:?}");
                }
            }
        }
    }
}
