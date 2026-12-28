//! O que está tocando na prévia: começar, pausar, saltar e parar quando ela fecha ou troca de arquivo.
//! No modo compacto a reprodução desce para um mini player no rodapé e segue tocando enquanto se navega.

use super::{App, Message, Overlay};
use crate::i18n::trf;
use crate::media::player::{Event, Player, Spec};
use crate::media::Preview;
use iced::widget::image::Handle;
use iced::Task;
use std::path::PathBuf;

pub struct Playing {
    pub path: PathBuf,
    /// Distingue os eventos desta reprodução dos de uma já abandonada.
    id: u64,
    pub position: f64,
    /// Último quadro recebido (fica na tela quando pausa).
    pub frame: Option<Handle>,
    /// `None` quando pausado.
    player: Option<Player>,
    /// No mini player do rodapé: sobrevive à prévia fechar.
    pub docked: bool,
    pub duration: f64,
    /// Capa (ou primeiro quadro) para o mini player.
    pub poster: Option<Handle>,
    /// "Artista – Título" quando as tags dizem; senão o nome do arquivo.
    pub label: String,
    spec: Spec,
    /// Playlist do mini player: os arquivos de áudio e vídeo da pasta, na ordem da vista.
    pub queue: Vec<PathBuf>,
}

impl Playing {
    pub fn is_running(&self) -> bool {
        self.player.is_some()
    }

    /// Posição do arquivo tocando na playlist.
    pub fn index(&self) -> Option<usize> {
        self.queue.iter().position(|q| *q == self.path)
    }

    pub(super) fn open(&self) -> Open {
        Open { path: self.path.clone(), duration: self.duration, spec: self.spec, poster: self.poster.clone(), label: self.label.clone() }
    }
}

/// Dados da mídia que os controles comandam.
pub(super) struct Open {
    pub path: PathBuf,
    pub duration: f64,
    pub spec: Spec,
    pub poster: Option<Handle>,
    pub label: String,
}

/// "Artista – Título" das tags, ou o nome do arquivo.
pub(super) fn label(path: &std::path::Path, info: &[(String, String)]) -> String {
    let tag = |k: &str| info.iter().find(|(key, v)| key == k && !v.trim().is_empty()).map(|(_, v)| v.trim());
    match (tag("Artista"), tag("Título")) {
        (Some(a), Some(t)) => format!("{a} – {t}"),
        (None, Some(t)) => t.to_string(),
        _ => path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()),
    }
}

impl App {
    fn open_media(&self) -> Option<Open> {
        let Overlay::Preview { path, content: Some(Preview::Media { duration, frame, sound, looping, poster, info, .. }), .. } =
            &self.overlay
        else {
            return None;
        };
        let spec = Spec { video: *frame, sound: *sound, from: 0.0, looping: *looping };
        // Dentro de um compactado o player lê a cópia que a prévia já extraiu.
        let path = arbor_core::materialize::real(path).unwrap_or_else(|_| path.clone());
        Some(Open { path: path.clone(), duration: *duration, spec, poster: poster.clone(), label: label(&path, info) })
    }

    /// Quem os controles comandam: a mídia da prévia aberta ou, sem ela, a do mini player.
    fn target(&self) -> Option<Open> {
        self.open_media().or_else(|| self.playing.as_ref().filter(|p| p.docked).map(Playing::open))
    }

    /// Toca a mídia comandada a partir de `from`; `paused` só posiciona.
    fn play_from(&mut self, from: f64, paused: bool) -> Task<Message> {
        let Some(open) = self.target() else { return Task::none() };
        self.play_open(open, from, paused)
    }

    /// Toca `open` a partir de `from`; o rodapé e a playlist continuam como estavam.
    pub(super) fn play_open(&mut self, open: Open, from: f64, paused: bool) -> Task<Message> {
        let from = if open.duration > 0.0 { from.clamp(0.0, (open.duration - 0.1).max(0.0)) } else { from.max(0.0) };
        // tocar outro arquivo com o modo compacto ligado mantém o rodapé
        let old = self.playing.take();
        let docked = old.as_ref().is_some_and(|p| p.docked);
        let (frame, queue) = old.map_or((None, Vec::new()), |p| (p.frame.filter(|_| p.path == open.path), p.queue));
        self.play_seq += 1;
        let id = self.play_seq;
        let (player, events) = if paused {
            (None, None)
        } else {
            let (player, events) = Player::start(&open.path, Spec { from, ..open.spec });
            (Some(player), Some(events))
        };
        self.playing = Some(Playing {
            path: open.path,
            id,
            position: from,
            frame,
            player,
            docked,
            duration: open.duration,
            poster: open.poster,
            label: open.label,
            spec: open.spec,
            queue,
        });
        self.ensure_queue();
        events.map_or_else(Task::none, |events| Task::run(events, move |e| Message::PlayerEvent(id, e)))
    }

    pub(super) fn play_toggle(&mut self) -> Task<Message> {
        let same = |p: &&Playing| self.target().is_some_and(|o| o.path == p.path);
        let (position, running) = self.playing.as_ref().filter(same).map_or((0.0, false), |p| (p.position, p.is_running()));
        if running {
            if let Some(p) = &mut self.playing {
                p.player = None;
            }
            return Task::none();
        }
        self.play_from(position, false)
    }

    /// Salta `delta` segundos, mantendo tocando ou pausado.
    pub(super) fn play_skip(&mut self, delta: f64) -> Task<Message> {
        let target = self.target().map(|o| o.path);
        let Some(p) = self.playing.as_ref().filter(|p| target.as_ref() == Some(&p.path)) else { return Task::none() };
        let (to, paused) = (p.position + delta, !p.is_running());
        self.play_from(to, paused)
    }

    /// A barra de posição está sendo arrastada: só mostra; o salto acontece ao soltar.
    pub(super) fn play_scrub(&mut self, to: f64) -> Task<Message> {
        let target = self.target().map(|o| o.path);
        if self.playing.as_ref().is_none_or(|p| target.as_ref() != Some(&p.path)) {
            let task = self.play_from(to, true);
            self.scrubbing = Some(false);
            return task;
        }
        if let Some(p) = &mut self.playing {
            self.scrubbing.get_or_insert(p.is_running());
            p.player = None;
            p.position = to;
        }
        Task::none()
    }

    pub(super) fn play_scrub_end(&mut self) -> Task<Message> {
        let resume = self.scrubbing.take().unwrap_or(false);
        let Some(position) = self.playing.as_ref().map(|p| p.position) else { return Task::none() };
        self.play_from(position, !resume)
    }

    pub(super) fn player_event(&mut self, id: u64, event: Event) -> Task<Message> {
        let Some(p) = self.playing.as_mut().filter(|p| p.id == id && p.is_running()) else { return Task::none() };
        let next = p.docked && p.index().is_some_and(|i| i + 1 < p.queue.len());
        match event {
            Event::Frame(frame, at) => {
                p.frame = Some(frame);
                p.position = at;
            }
            Event::Position(at) => p.position = at,
            Event::Ended => {
                p.player = None;
                p.position = 0.0;
                // no rodapé a playlist segue para o próximo da pasta
                if next {
                    return self.play_step(1);
                }
            }
            Event::Failed(e) => {
                self.playing = None;
                return self.notify(trf("Não tocou: {}", &[&e]), true);
            }
        }
        Task::none()
    }

    /// A prévia fechou ou passou a mostrar outra coisa: o som e o vídeo param junto, a menos que estejam no rodapé.
    pub(super) fn stop_orphan_player(&mut self) {
        let Some(p) = self.playing.as_ref().filter(|p| !p.docked) else { return };
        if self.open_media().is_none_or(|open| open.path != p.path) {
            self.playing = None;
            self.scrubbing = None;
        }
    }

    /// GIF e companhia começam sozinhos, sem calar o que toca no rodapé.
    pub(super) fn autoplay(&mut self) -> Task<Message> {
        let docked = self.playing.as_ref().is_some_and(|p| p.docked);
        match self.open_media() {
            Some(open) if open.spec.looping && !docked => self.play_from(0.0, false),
            _ => Task::none(),
        }
    }

    /// Modo compacto: a mídia da prévia desce para o rodapé (começando a tocar, se estava parada) e a prévia fecha.
    pub(super) fn play_dock(&mut self) -> Task<Message> {
        // sem mídia na prévia, Shift+Espaço só fecha, como o Espaço
        let Some(open) = self.open_media() else {
            self.overlay = Overlay::None;
            return Task::none();
        };
        let current = self.playing.as_ref().is_some_and(|p| p.path == open.path);
        let task = if current && self.playing.as_ref().is_some_and(Playing::is_running) {
            Task::none()
        } else {
            let at = self.playing.as_ref().filter(|_| current).map_or(0.0, |p| p.position);
            self.play_from(at, false)
        };
        if let Some(p) = &mut self.playing {
            p.docked = true;
        }
        self.ensure_queue();
        self.overlay = Overlay::None;
        task
    }

    /// Trocar de arquivo na prévia com o som tocando liga o modo compacto: a música segue no rodapé.
    pub(super) fn dock_running(&mut self) {
        let Some(open) = self.open_media().filter(|o| o.spec.sound && !o.spec.looping) else { return };
        if let Some(p) = self.playing.as_mut().filter(|p| p.path == open.path && p.is_running()) {
            p.docked = true;
        }
        self.ensure_queue();
    }

    /// Fecha o mini player: a reprodução para.
    pub(super) fn play_close(&mut self) {
        self.playing = None;
        self.scrubbing = None;
    }

    /// O mini player volta a ser a prévia completa (a reprodução continua).
    pub(super) fn play_expand(&mut self) -> Task<Message> {
        let Some(path) = self.playing.as_ref().map(|p| p.path.clone()) else { return Task::none() };
        self.preview_path(path)
    }
}

#[cfg(test)]
mod tests {
    use super::label;
    use std::path::Path;

    #[test]
    fn rotulo_do_mini_player_usa_as_tags_e_cai_no_nome() {
        let tag = |k: &str, v: &str| (k.to_string(), v.to_string());
        let p = Path::new("/m/Anri - Remember Summer Days.mp3");
        assert_eq!(label(p, &[tag("Título", "Remember Summer Days"), tag("Artista", "Anri")]), "Anri – Remember Summer Days");
        assert_eq!(label(p, &[tag("Título", "Só título")]), "Só título");
        assert_eq!(label(p, &[tag("Título", "  "), tag("Artista", "Anri")]), "Anri - Remember Summer Days.mp3", "tag vazia não conta");
        assert_eq!(label(p, &[]), "Anri - Remember Summer Days.mp3");
    }
}
