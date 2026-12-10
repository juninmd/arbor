//! O que está tocando na prévia: começar, pausar, saltar e parar quando ela fecha ou troca de arquivo.

use super::{App, Message, Overlay};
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
}

impl Playing {
    pub fn is_running(&self) -> bool {
        self.player.is_some()
    }
}

/// Dados da mídia aberta na prévia.
struct Open {
    path: PathBuf,
    duration: f64,
    spec: Spec,
}

impl App {
    fn open_media(&self) -> Option<Open> {
        let Overlay::Preview { path, content: Some(Preview::Media { duration, frame, sound, looping, .. }), .. } = &self.overlay else {
            return None;
        };
        let spec = Spec { video: *frame, sound: *sound, from: 0.0, looping: *looping };
        Some(Open { path: path.clone(), duration: *duration, spec })
    }

    /// Toca a mídia da prévia a partir de `from`; `paused` só posiciona.
    fn play_from(&mut self, from: f64, paused: bool) -> Task<Message> {
        let Some(open) = self.open_media() else { return Task::none() };
        let from = if open.duration > 0.0 { from.clamp(0.0, (open.duration - 0.1).max(0.0)) } else { from.max(0.0) };
        let frame = self.playing.take().filter(|p| p.path == open.path).and_then(|p| p.frame);
        self.play_seq += 1;
        let id = self.play_seq;
        let (player, events) = if paused {
            (None, None)
        } else {
            let (player, events) = Player::start(&open.path, Spec { from, ..open.spec });
            (Some(player), Some(events))
        };
        self.playing = Some(Playing { path: open.path, id, position: from, frame, player });
        events.map_or_else(Task::none, |events| Task::run(events, move |e| Message::PlayerEvent(id, e)))
    }

    pub(super) fn play_toggle(&mut self) -> Task<Message> {
        let (position, running) = self.playing.as_ref().map_or((0.0, false), |p| (p.position, p.is_running()));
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
        let Some(p) = &self.playing else { return Task::none() };
        let (to, paused) = (p.position + delta, !p.is_running());
        self.play_from(to, paused)
    }

    /// A barra de posição está sendo arrastada: só mostra; o salto acontece ao soltar.
    pub(super) fn play_scrub(&mut self, to: f64) -> Task<Message> {
        if self.playing.is_none() {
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
        match event {
            Event::Frame(frame, at) => {
                p.frame = Some(frame);
                p.position = at;
            }
            Event::Position(at) => p.position = at,
            Event::Ended => {
                p.player = None;
                p.position = 0.0;
            }
            Event::Failed(e) => {
                self.playing = None;
                return self.notify(format!("Não tocou: {e}"), true);
            }
        }
        Task::none()
    }

    /// A prévia fechou ou passou a mostrar outra coisa: o som e o vídeo param junto.
    pub(super) fn stop_orphan_player(&mut self) {
        let Some(p) = &self.playing else { return };
        if self.open_media().is_none_or(|open| open.path != p.path) {
            self.playing = None;
            self.scrubbing = None;
        }
    }

    /// GIF e companhia começam sozinhos.
    pub(super) fn autoplay(&mut self) -> Task<Message> {
        match self.open_media() {
            Some(open) if open.spec.looping => self.play_from(0.0, false),
            _ => Task::none(),
        }
    }
}
