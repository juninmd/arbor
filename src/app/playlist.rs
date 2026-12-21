//! Playlist do mini player: os arquivos de áudio e vídeo da pasta, na ordem da vista. Shift+Espaço abre o item
//! direto no rodapé; anterior/próximo e o fim de cada faixa andam pela lista.

use super::playback::{label, Open};
use super::{App, Cmd, Message};
use crate::media::player::Spec;
use crate::media::{self, Preview};
use arbor_core::Entry;
use iced::Task;
use std::path::{Path, PathBuf};

/// Itens da playlist no máximo: pasta enorme fica numa janela em volta do arquivo tocando.
const MAX: usize = 1000;
/// Antes disso, "anterior" vai para a faixa de trás; depois, volta ao começo desta.
const RESTART_AFTER: f64 = 3.0;

pub fn playable(e: &Entry) -> bool {
    !e.is_dir && crate::thumbs::is_av(&e.path)
}

/// Janela de até `max` itens que contém `at`.
fn window(len: usize, at: usize, max: usize) -> std::ops::Range<usize> {
    if len <= max {
        return 0..len;
    }
    let start = at.saturating_sub(max / 2).min(len - max);
    start..start + max
}

/// Destino de "anterior" (-1) e "próximo" (+1): `None` fica onde está (recomeça a faixa).
fn step(index: usize, len: usize, dir: isize, position: f64) -> Option<usize> {
    if dir < 0 && position > RESTART_AFTER {
        return None;
    }
    index.checked_add_signed(dir).filter(|&i| i < len)
}

impl App {
    /// A playlist da aba ativa quando `path` está nela; senão só o próprio arquivo.
    fn folder_queue(&self, path: &Path) -> Vec<PathBuf> {
        let tab = self.tab();
        let all: Vec<&Entry> = (0..tab.view.len()).filter_map(|i| tab.entry_at(i)).filter(|e| playable(e)).collect();
        let Some(at) = all.iter().position(|e| e.path == path) else { return vec![path.to_path_buf()] };
        all[window(all.len(), at, MAX)].iter().map(|e| e.path.clone()).collect()
    }

    /// No rodapé, a playlist é a pasta do que toca; refeita quando o arquivo veio de outra.
    pub(super) fn ensure_queue(&mut self) {
        let Some(p) = self.playing.as_ref().filter(|p| p.docked && !p.queue.contains(&p.path)) else { return };
        let queue = self.folder_queue(&p.path);
        if let Some(p) = &mut self.playing {
            p.queue = queue;
        }
    }

    /// Shift+Espaço: áudio e vídeo tocam direto no mini player; o resto abre a prévia, como o Espaço.
    pub(super) fn play_compact(&mut self) -> Task<Message> {
        let Some(path) = self.tab().current().filter(|e| playable(e)).map(|e| e.path.clone()) else {
            return self.run(Cmd::Preview);
        };
        if self.playing.as_ref().is_some_and(|p| p.docked && p.path == path) {
            return self.play_toggle();
        }
        self.load_compact(path, true)
    }

    /// Lê a mídia sem abrir a prévia; `fallback` abre a prévia se ela não tocar.
    fn load_compact(&mut self, path: PathBuf, fallback: bool) -> Task<Message> {
        self.compact_want = Some(path.clone());
        Task::perform(media::preview(path.clone(), false), move |content| Message::CompactLoaded {
            path: path.clone(),
            content,
            fallback,
        })
    }

    pub(super) fn compact_loaded(&mut self, path: PathBuf, content: Preview, fallback: bool) -> Task<Message> {
        // só vale o último pedido: clicar rápido em "próximo" não toca as faixas do meio
        if self.compact_want.as_ref() != Some(&path) {
            return Task::none();
        }
        self.compact_want = None;
        let Preview::Media { duration, frame, sound, poster, info, looping: false, .. } = content else {
            if fallback {
                return self.preview_path(path);
            }
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            return self.notify(format!("Não tocou: {name}"), true);
        };
        let spec = Spec { video: frame, sound, from: 0.0, looping: false };
        let open = Open { label: label(&path, &info), path, duration, spec, poster };
        let task = self.play_open(open, 0.0, false);
        if let Some(p) = &mut self.playing {
            p.docked = true;
        }
        self.ensure_queue();
        task
    }

    /// Anterior (-1) ou próximo (+1) da playlist.
    pub(super) fn play_step(&mut self, dir: isize) -> Task<Message> {
        let Some(p) = self.playing.as_ref() else { return Task::none() };
        let Some(index) = p.index() else { return Task::none() };
        match step(index, p.queue.len(), dir, p.position) {
            Some(i) => self.play_pick(i),
            None if dir < 0 => {
                let open = p.open();
                self.play_open(open, 0.0, false)
            }
            None => Task::none(),
        }
    }

    /// Item da playlist clicado.
    pub(super) fn play_pick(&mut self, index: usize) -> Task<Message> {
        let Some(path) = self.playing.as_ref().and_then(|p| p.queue.get(index)).cloned() else { return Task::none() };
        self.load_compact(path, false)
    }
}

#[cfg(test)]
mod tests {
    use super::{step, window};

    #[test]
    fn janela_da_playlist_sempre_contem_o_arquivo() {
        assert_eq!(window(5, 3, 1000), 0..5);
        assert_eq!(window(5000, 0, 1000), 0..1000);
        assert_eq!(window(5000, 4999, 1000), 4000..5000);
        let w = window(5000, 2500, 1000);
        assert!(w.contains(&2500) && w.len() == 1000);
    }

    #[test]
    fn anterior_recomeca_a_faixa_que_ja_andou_e_proximo_para_no_fim() {
        assert_eq!(step(2, 5, 1, 0.0), Some(3));
        assert_eq!(step(4, 5, 1, 0.0), None, "último não dá a volta");
        assert_eq!(step(2, 5, -1, 1.0), Some(1));
        assert_eq!(step(2, 5, -1, 10.0), None, "já tocou um pedaço: recomeça esta");
        assert_eq!(step(0, 5, -1, 0.0), None);
    }
}
