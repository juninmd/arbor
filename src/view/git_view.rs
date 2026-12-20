//! Pílulas da barra de comandos (estado git da pasta, itens ocultos), marca de alteração e painel
//! interativo de Git com resumo, worktrees e branches locais.

use super::text_w;
use crate::app::{App, Message, Tab};
use crate::commands::Cmd;
use crate::git::{Change, GitInfo};
use crate::i18n::tr;
use crate::theme::{self, icon, Icon};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, scrollable, space, text, tooltip, Column, Row};
use iced::{Alignment, Color, Element, Fill, Padding, Theme};

/// Cor da marca: novo/adicionado verde, modificado âmbar, renomeado lilás, excluído coral, conflito rosa.
fn change_color(c: Change) -> Color {
    let h = theme::now().hues;
    match c {
        Change::Untracked | Change::Added => h.mint,
        Change::Modified => h.amber,
        Change::Renamed => h.iris,
        Change::Deleted => h.coral,
        Change::Conflict => h.rose,
    }
}

/// Marca à direita do nome: letra no arquivo, ponto na pasta (a pior mudança lá dentro).
pub fn marker<'a>(tab: &Tab, path: &std::path::Path, is_dir: bool) -> Option<Element<'a, Message>> {
    let c = *tab.git.as_ref()?.children.get(path)?;
    let color = change_color(c);
    let mark = if is_dir { text("●").size(8) } else { text(c.letter()).font(theme::MONO).size(theme::TEXT_XS) };
    Some(mark.style(move |_: &Theme| text::Style { color: Some(color) }).into())
}

fn tip<'a>(content: impl Into<Element<'a, Message>>, lines: Vec<String>) -> Element<'a, Message> {
    let body = column(lines.into_iter().map(|l| text(l).size(theme::TEXT_SM).into())).spacing(3);
    tooltip(content, body, tooltip::Position::Bottom).padding(8).style(theme::tooltip).into()
}

fn summary(g: &GitInfo) -> Vec<String> {
    let mut lines = vec![format!("Branch {}", g.branch)];
    if let Some(w) = &g.worktree {
        lines.push(format!("Worktree vinculado \"{w}\""));
    }
    if g.worktrees.len() > 1 {
        lines.push(format!("{} worktrees", g.worktrees.len()));
    }
    if !g.branches.is_empty() {
        lines.push(format!("{} branches", g.branches.len()));
    }
    lines.push(if !g.upstream {
        "Sem branch remota".into()
    } else if g.ahead == 0 && g.behind == 0 {
        "Em dia com a remota".into()
    } else {
        format!("{} à frente, {} atrás da remota", g.ahead, g.behind)
    });
    if g.changed() == 0 {
        lines.push("Nada alterado".into());
    } else {
        lines.push(format!(
            "{} preparados · {} modificados · {} novos{}",
            g.staged,
            g.unstaged,
            g.untracked,
            if g.conflicts > 0 { format!(" · {} em conflito", g.conflicts) } else { String::new() }
        ));
        lines.push(format!("+{} −{} linhas em relação ao último commit", g.added_lines, g.removed_lines));
    }
    if g.stash > 0 {
        lines.push(format!("Stash: {}", g.stash));
    }
    lines.push(tr("Clique para ver branches e worktrees").into());
    lines
}

fn colored<'a>(s: String, color: Color) -> Element<'a, Message> {
    text(s)
        .font(theme::MONO)
        .size(theme::TEXT_XS)
        .wrapping(Wrapping::None)
        .style(move |_: &Theme| text::Style { color: Some(color) })
        .into()
}

/// Largura estimada da pílula git com a branch cortada em `branch_max` caracteres.
pub fn pill_width(tab: &Tab, branch_max: usize) -> Option<f32> {
    let g = tab.git.as_ref()?;
    let xs = |s: &str| text_w(s, theme::TEXT_XS, true) + 7.0;
    let mut w = 18.0 + 13.0 + 7.0 + text_w(&super::shorten(&g.branch, branch_max), theme::TEXT_SM, false);
    if let Some(wt) = &g.worktree {
        w += 14.0 + text_w(&super::shorten(wt, 18), theme::TEXT_XS, false) + 7.0;
    } else if g.worktrees.len() > 1 {
        w += 14.0 + xs(&g.worktrees.len().to_string());
    }
    if g.ahead > 0 || g.behind > 0 {
        w += xs(&format!("↑{} ↓{}", g.ahead, g.behind));
    }
    if g.added_lines > 0 || g.removed_lines > 0 {
        w += xs(&format!("+{}", g.added_lines)) + xs(&format!("−{}", g.removed_lines));
    }
    if g.stash > 0 {
        w += xs(&format!("⚑{}", g.stash));
    }
    if g.changed() > 0 {
        w += xs(&g.changed().to_string()) + 10.0;
    }
    Some(w)
}

/// "⎇ main  ⧉2  ↑2 ↓1  +12 −3  6": clicável, abre o painel de branches e worktrees.
pub fn pill<'a>(tab: &Tab, branch_max: usize) -> Option<Element<'a, Message>> {
    let g = tab.git.as_ref()?;
    let k = theme::now();
    let h = k.hues;
    let mut r = Row::new().spacing(7).align_y(Alignment::Center);
    r = r
        .push(icon(Icon::Branch, 13.0, h.coral))
        .push(text(super::shorten(&g.branch, branch_max)).font(theme::UI_BOLD).size(theme::TEXT_SM).wrapping(Wrapping::None));
    if let Some(w) = &g.worktree {
        r = r.push(
            row![icon(Icon::FolderGit, 11.0, k.ink2), text(super::shorten(w, 18)).size(theme::TEXT_XS).wrapping(Wrapping::None)]
                .spacing(3)
                .align_y(Alignment::Center),
        );
    } else if g.worktrees.len() > 1 {
        r = r.push(
            row![icon(Icon::FolderGit, 11.0, k.ink2), text(g.worktrees.len().to_string()).font(theme::MONO).size(theme::TEXT_XS)]
                .spacing(3)
                .align_y(Alignment::Center),
        );
    }
    if g.ahead > 0 || g.behind > 0 {
        r = r.push(text(format!("↑{} ↓{}", g.ahead, g.behind)).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink2));
    }
    if g.added_lines > 0 || g.removed_lines > 0 {
        r = r.push(colored(format!("+{}", g.added_lines), h.mint)).push(colored(format!("−{}", g.removed_lines), h.coral));
    }
    if g.stash > 0 {
        r = r.push(colored(format!("⚑{}", g.stash), h.iris));
    }
    let n = g.changed();
    if n > 0 {
        let c = if g.conflicts > 0 { h.rose } else { h.amber };
        r = r.push(container(colored(n.to_string(), c)).padding([0, 5]).style(move |_: &Theme| container::Style {
            background: Some(theme::alpha(c, 0.14).into()),
            border: iced::border::rounded(6),
            ..Default::default()
        }));
    }
    let b = button(r).padding([3, 9]).on_press(Message::GitOpen).style(theme::pill(h.coral, false));
    Some(tip(b, summary(g)))
}

fn remote_label(tab: &Tab) -> Option<(&str, String)> {
    let url = tab.git.as_ref()?.remote.as_deref()?;
    let label = url.split_once("://").map_or(url, |(_, rest)| rest);
    Some((url, super::shorten(label, 34)))
}

/// Largura estimada do link do remoto.
pub fn remote_width(tab: &Tab) -> Option<f32> {
    remote_label(tab).map(|(_, l)| 18.0 + 12.0 + 5.0 + text_w(&l, theme::TEXT_SM, false))
}

/// Link do remoto ("github.com/o/r"): um clique abre a página no navegador.
pub fn remote<'a>(tab: &Tab) -> Option<Element<'a, Message>> {
    let (url, label) = remote_label(tab)?;
    let content = row![icon(Icon::Link, 12.0, theme::now().accent), text(label).size(theme::TEXT_SM).wrapping(Wrapping::None)]
        .spacing(5)
        .align_y(Alignment::Center);
    let b = button(content).padding([3, 9]).on_press(Message::Run(Cmd::OpenRemote)).style(theme::pill(theme::now().accent, false));
    Some(tip(b, vec![format!("Abrir no navegador: {url}")]))
}

fn hidden_label(tab: &Tab) -> Option<String> {
    match tab.hidden {
        0 => None,
        1 => Some("1 oculto".to_string()),
        n => Some(format!("{} ocultos", arbor_core::human_count(n))),
    }
}

/// Largura estimada da pílula de ocultos.
pub fn hidden_width(tab: &Tab) -> Option<f32> {
    hidden_label(tab).map(|l| 18.0 + 13.0 + 5.0 + text_w(&l, theme::TEXT_SM, false))
}

/// "N ocultos": avisa que a pasta tem itens escondidos e liga/desliga com um clique (Ctrl+H).
pub fn hidden<'a>(tab: &Tab, showing: bool) -> Option<Element<'a, Message>> {
    let label = hidden_label(tab)?;
    let ink = if showing { theme::now().ink } else { theme::now().ink2 };
    let content =
        row![icon(Icon::Eye, 13.0, ink), text(label).size(theme::TEXT_SM).wrapping(Wrapping::None)].spacing(5).align_y(Alignment::Center);
    let b = button(content).padding([3, 9]).on_press(Message::Run(Cmd::ToggleHidden)).style(theme::pill(theme::now().accent, showing));
    let what = if showing { "Esconder os itens ocultos" } else { "Mostrar os itens ocultos" };
    Some(tip(b, vec![format!("{what}  {}", Cmd::ToggleHidden.shortcut())]))
}

fn badge<'a>(label: String, color: Color) -> Element<'a, Message> {
    container(text(label).font(theme::MONO).size(theme::TEXT_XS).style(move |_: &Theme| text::Style { color: Some(color) }))
        .padding([2, 7])
        .style(move |_: &Theme| container::Style {
            background: Some(theme::alpha(color, 0.14).into()),
            border: iced::Border { color: theme::alpha(color, 0.30), width: 1.0, radius: 6.0.into() },
            ..Default::default()
        })
        .into()
}

/// Painel interativo de Git: resumo da branch, worktrees clicáveis e branches locais.
pub fn sheet<'a>(app: &'a App) -> Element<'a, Message> {
    let tab = app.tab();
    let Some(g) = tab.git.as_ref() else {
        return super::sheet(text(tr("Nenhum repositório Git aberto")).size(theme::TEXT_BODY), 520.0);
    };
    let k = theme::now();
    let repo_name = g.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| g.root.display().to_string());

    let mut actions = Row::new().spacing(6).align_y(Alignment::Center);
    if g.remote.is_some() {
        actions = actions.push(
            button(
                row![icon(Icon::ExternalLink, 13.0, k.accent), text(tr("Abrir remoto")).size(theme::TEXT_SM)]
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .on_press(Message::Run(Cmd::OpenRemote))
            .style(theme::pill(k.accent, false)),
        );
    }
    actions = actions
        .push(
            button(
                row![icon(Icon::Terminal, 13.0, k.ink2), text(tr("Abrir terminal")).size(theme::TEXT_SM)]
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .on_press(Message::Run(Cmd::Terminal))
            .style(theme::ghost),
        )
        .push(
            tooltip(
                button(icon(Icon::Refresh, 13.0, k.ink2)).padding(6).on_press(Message::GitRefresh).style(theme::ghost),
                text(tr("Atualizar Git")).size(theme::TEXT_SM),
                tooltip::Position::Bottom,
            )
            .padding(6)
            .style(theme::tooltip),
        )
        .push(super::close_gap());

    let head = row![
        icon(Icon::Branch, 18.0, theme::CORAL),
        column![
            text(g.branch.clone()).font(theme::DISPLAY).size(theme::TEXT_TITLE),
            text(repo_name).size(theme::TEXT_XS).font(theme::MONO).style(theme::ink3),
        ]
        .spacing(2),
        space().width(Fill),
        actions,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut stats = Row::new().spacing(6).align_y(Alignment::Center);
    if g.upstream {
        stats = stats.push(badge(format!("↑{} ↓{}", g.ahead, g.behind), k.accent));
    }
    if g.added_lines > 0 || g.removed_lines > 0 {
        stats = stats.push(badge(format!("+{}", g.added_lines), theme::MINT));
        stats = stats.push(badge(format!("−{}", g.removed_lines), theme::CORAL));
    }
    if g.staged > 0 {
        stats = stats.push(badge(format!("{} staged", g.staged), theme::MINT));
    }
    if g.unstaged > 0 {
        stats = stats.push(badge(format!("{} mod", g.unstaged), theme::AMBER));
    }
    if g.untracked > 0 {
        stats = stats.push(badge(format!("{} new", g.untracked), theme::IRIS));
    }
    if g.conflicts > 0 {
        stats = stats.push(badge(format!("{}!", g.conflicts), theme::ROSE));
    }
    if g.stash > 0 {
        stats = stats.push(badge(format!("{} stash", g.stash), theme::IRIS));
    }

    let mut body = Column::new().spacing(12).push(head).push(stats).push(super::separator());

    // Alterações (arquivos modificados/novos com stage/unstage rápido)
    if !g.changes.is_empty() {
        let ch_title = row![
            icon(Icon::Rename, 13.0, k.ink3),
            text(format!("{} ({})", tr("Alterações"), g.changed())).font(theme::UI_BOLD).size(theme::TEXT_XS).style(theme::ink3),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let mut ch_list = Column::new().spacing(2);
        for cf in g.changes.iter().take(12) {
            let color = change_color(cf.change);
            let letter =
                text(cf.change.letter()).font(theme::MONO).size(theme::TEXT_XS).style(move |_: &Theme| text::Style { color: Some(color) });
            let toggle_tip = if cf.staged { tr("Remover da preparação") } else { tr("Preparar arquivo") };
            let toggle_lbl = if cf.staged { "−" } else { "+" };
            let toggle = tooltip(
                button(text(toggle_lbl).font(theme::MONO).size(theme::TEXT_SM).style(if cf.staged {
                    theme::danger
                } else {
                    theme::accent
                }))
                .padding([1, 7])
                .on_press(Message::GitStage { path: cf.path.clone(), stage: !cf.staged })
                .style(theme::ghost),
                text(toggle_tip).size(theme::TEXT_SM),
                tooltip::Position::Left,
            )
            .padding(6)
            .style(theme::tooltip);
            let r = row![
                container(letter).width(14).align_x(Alignment::Center),
                text(cf.path.clone()).font(theme::MONO).size(theme::TEXT_XS).wrapping(Wrapping::None).width(Fill),
                toggle,
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            ch_list = ch_list.push(container(r).padding([3, 8]).width(Fill).style(move |t: &Theme| container::Style {
                background: cf.staged.then(|| theme::alpha(theme::tokens(t).good, 0.08).into()),
                border: iced::border::rounded(6),
                ..Default::default()
            }));
        }
        let ch_scroll = container(scrollable(ch_list).style(theme::scrollbar)).max_height(140.0);
        body = body.push(ch_title).push(ch_scroll).push(super::separator());
    }

    // Worktrees
    let wt_title = row![
        icon(Icon::FolderGit, 13.0, k.ink3),
        text(format!("{} ({})", tr("Worktrees do repositório"), g.worktrees.len()))
            .font(theme::UI_BOLD)
            .size(theme::TEXT_XS)
            .style(theme::ink3),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let mut wt_list = Column::new().spacing(4);
    for wt in &g.worktrees {
        let active = wt.current;
        let label = wt.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| wt.path.display().to_string());
        let branch_txt = if wt.bare { "bare".to_string() } else { wt.branch.clone().unwrap_or_else(|| format!("@{}", wt.head)) };
        let mut line = row![
            icon(Icon::FolderGit, 15.0, if active { k.accent } else { theme::CORAL }),
            column![
                row![
                    text(label).font(theme::UI_BOLD).size(theme::TEXT_BODY).wrapping(Wrapping::None),
                    text(branch_txt).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink2).wrapping(Wrapping::None),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(wt.path.display().to_string()).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None),
            ]
            .spacing(2)
            .width(Fill)
            .clip(true),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if active {
            line = line.push(badge(tr("Atual").into(), k.accent));
        } else {
            let new_tab = tooltip(
                button(icon(Icon::Plus, 12.0, k.ink2))
                    .padding(4)
                    .on_press(Message::OpenWorktreeNewTab(wt.path.clone()))
                    .style(theme::ghost),
                text(tr("Abrir em nova aba")).size(theme::TEXT_SM),
                tooltip::Position::Top,
            )
            .padding(6)
            .style(theme::tooltip);
            line = line.push(new_tab);
        }
        let btn = button(line)
            .width(Fill)
            .padding([7, 10])
            .on_press(Message::OpenWorktree(wt.path.clone()))
            .style(move |t: &Theme, s| theme::place(t, s, active));
        wt_list = wt_list.push(btn);
    }
    body = body.push(wt_title).push(wt_list);

    // Branches
    if !g.branches.is_empty() {
        body = body.push(super::separator());
        let br_title = row![
            icon(Icon::Branch, 13.0, k.ink3),
            text(format!("{} ({})", tr("Branches locais"), g.branches.len())).font(theme::UI_BOLD).size(theme::TEXT_XS).style(theme::ink3),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let mut br_list = Column::new().spacing(2);
        for b in g.branches.iter().take(40) {
            let dot = text(if b.current { "●" } else { "○" })
                .size(10)
                .style(move |_: &Theme| text::Style { color: Some(if b.current { theme::CORAL } else { k.ink3 }) });
            let mut r = row![
                dot,
                text(b.name.clone())
                    .font(if b.current { theme::UI_BOLD } else { theme::UI })
                    .size(theme::TEXT_BODY)
                    .wrapping(Wrapping::None)
                    .width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if let Some(up) = &b.upstream {
                r = r.push(text(format!("→ {up}")).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3).wrapping(Wrapping::None));
            }
            if !b.oid.is_empty() {
                r = r.push(text(b.oid.clone()).font(theme::MONO).size(theme::TEXT_XS).style(theme::ink3));
            }
            let current = b.current;
            let row_btn = button(r)
                .padding([5, 10])
                .width(Fill)
                .on_press_maybe((!current).then(|| Message::GitSwitch(b.name.clone())))
                .style(move |t: &Theme, s| theme::place(t, s, current));
            br_list = br_list.push(row_btn);
        }
        let br_scroll = container(scrollable(br_list).style(theme::scrollbar)).max_height(190.0);
        body = body.push(br_title).push(br_scroll);
    }

    super::sheet(container(body).padding(Padding::new(4.0)), 640.0)
}
