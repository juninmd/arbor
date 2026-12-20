//! Tira de miniaturas do preview (como a do Vislo): os vizinhos que também têm miniatura, com setas nas laterais.

use super::{App, Message};
use crate::media;
use arbor_core::Entry;
use iced::Task;
use std::path::PathBuf;

/// Chave da tira em `media::want`, separada das abas para a grade não cancelar estas miniaturas.
const STRIP: u64 = u64::MAX;
/// Vizinhos mostrados de cada lado do arquivo aberto.
pub const REACH: usize = 4;
/// Quantos itens olhar de cada lado: pasta enorme sem imagens não trava o quadro.
const SCAN: usize = 2000;

pub fn previewable(e: &Entry) -> bool {
    !e.is_dir && crate::thumbs::supported(&e.path)
}

/// Índices da vista com miniatura em volta de `cursor`, na ordem da vista, e a posição do cursor nela.
/// `None` quando não há outro arquivo com miniatura por perto.
pub fn around(len: usize, cursor: usize, ok: impl Fn(usize) -> bool) -> Option<(Vec<usize>, usize)> {
    if cursor >= len {
        return None;
    }
    let before: Vec<usize> = (cursor.saturating_sub(SCAN)..cursor).rev().filter(|&i| ok(i)).take(REACH).collect();
    let after: Vec<usize> = (cursor + 1..len.min(cursor + 1 + SCAN)).filter(|&i| ok(i)).take(REACH).collect();
    if before.is_empty() && after.is_empty() {
        return None;
    }
    let at = before.len();
    let mut all: Vec<usize> = before.into_iter().rev().collect();
    all.push(cursor);
    all.extend(after);
    Some((all, at))
}

impl App {
    /// A tira da aba ativa, como `around`.
    pub fn strip(&self) -> Option<(Vec<usize>, usize)> {
        let tab = self.tab();
        around(tab.view.len(), tab.cursor, |i| tab.entry_at(i).is_some_and(previewable))
    }

    /// Pede as miniaturas da tira que ainda não estão no cache.
    pub(super) fn request_strip_thumbs(&mut self) -> Task<Message> {
        let paths: Vec<PathBuf> = self
            .strip()
            .map(|(all, _)| {
                all.into_iter().filter_map(|i| self.tab().entry_at(i)).filter(|e| previewable(e)).map(|e| e.path.clone()).collect()
            })
            .unwrap_or_default();
        media::want(STRIP, &paths);
        Task::batch(paths.into_iter().filter(|p| !self.thumbs.contains_key(p)).collect::<Vec<_>>().into_iter().map(|path| {
            self.thumbs.insert(path.clone(), None);
            Task::perform(media::thumbnail(path.clone()), move |thumb| Message::Thumb { path: path.clone(), thumb })
        }))
    }

    /// Seta da tira: o vizinho anterior (-1) ou seguinte (+1) que tem miniatura.
    pub(super) fn strip_step(&mut self, dir: isize) -> Task<Message> {
        let Some((all, at)) = self.strip() else { return Task::none() };
        match at.checked_add_signed(dir).and_then(|j| all.get(j)) {
            Some(&target) => self.strip_pick(target),
            None => Task::none(),
        }
    }

    /// Clique numa miniatura: põe o cursor nela e o preview troca de arquivo.
    pub(super) fn strip_pick(&mut self, index: usize) -> Task<Message> {
        // a setinha da tira também desce para o mini player o que está tocando
        self.dock_running();
        let tab = self.tab_mut();
        let Some(path) = tab.entry_at(index).map(|e| e.path.clone()) else { return Task::none() };
        tab.cursor = index;
        tab.anchor = index;
        tab.selected = std::iter::once(path).collect();
        let id = tab.id;
        Task::batch([self.reveal_cursor(id), self.refresh_preview()])
    }
}

#[cfg(test)]
mod tests {
    use super::around;

    #[test]
    fn keeps_only_previewable_neighbours_in_view_order() {
        let ok = |i: usize| i.is_multiple_of(2);
        assert_eq!(around(20, 10, ok), Some((vec![2, 4, 6, 8, 10, 12, 14, 16, 18], 4)));
    }

    #[test]
    fn no_strip_without_another_previewable_file() {
        assert_eq!(around(5, 2, |i| i == 2), None);
        assert_eq!(around(0, 0, |_| true), None);
    }

    #[test]
    fn edges_and_non_previewable_cursor() {
        assert_eq!(around(3, 0, |_| true), Some((vec![0, 1, 2], 0)));
        // cursor num arquivo sem miniatura: ele fica no meio, os vizinhos à volta
        assert_eq!(around(4, 1, |i| i != 1), Some((vec![0, 1, 2, 3], 1)));
    }
}
