//! Painel de detalhes à direita (Alt+Shift+P), como no Explorer: preview e propriedades do item
//! sob o cursor, lidos fora da interface sempre que o cursor muda de item.

use super::{App, Message};
use crate::i18n::trf;
use crate::media::{self, Preview};
use crate::props;
use iced::Task;
use std::path::PathBuf;

pub const DEFAULT_W: f32 = 300.0;
const MIN_W: f32 = 240.0;

/// O que a lista guarda ao lado do painel: ícone e um nome curto.
const LIST_MIN: f32 = 200.0;

/// Entre 240 px e metade da janela, deixando lugar para a lista depois da barra lateral (`side`).
pub fn clamp_width(w: f32, window_w: f32, side: f32) -> f32 {
    w.min(window_w * 0.5).min(window_w - side - LIST_MIN).max(MIN_W)
}

pub fn saved_width() -> f32 {
    crate::session::setting("details_width").and_then(|v| v.parse::<f32>().ok()).filter(|w| w.is_finite()).unwrap_or(DEFAULT_W).max(MIN_W)
}

/// Destino de um link simbólico lido fora da interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkInfo {
    /// Caminho cru gravado no link (pode ser relativo).
    pub target: PathBuf,
    /// Caminho resolvido a partir da pasta do link.
    pub resolved: PathBuf,
    /// `true` quando o destino não existe mais no disco.
    pub broken: bool,
    pub is_dir: bool,
}

/// Lê o destino do link simbólico e checa se ele ainda existe (sempre fora da thread da interface).
pub fn read_link_info(path: &std::path::Path) -> Option<LinkInfo> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_symlink() {
        return None;
    }
    let target = std::fs::read_link(path).ok()?;
    let resolved = if target.is_absolute() { target.clone() } else { path.parent().unwrap_or(std::path::Path::new(".")).join(&target) };
    let dest_meta = std::fs::metadata(&resolved).ok();
    let broken = dest_meta.is_none();
    let is_dir = dest_meta.is_some_and(|m| m.is_dir());
    Some(LinkInfo { target, resolved, broken, is_dir })
}

#[derive(Debug, Clone)]
pub struct Details {
    pub path: PathBuf,
    pub preview: Option<Preview>,
    pub props: Vec<(String, String)>,
    pub link: Option<LinkInfo>,
    /// `None` antes de pedir; texto "Calculando…" enquanto lê o arquivo.
    pub hash: Option<String>,
}

impl App {
    pub(super) fn details_resize_start(&mut self) -> Task<Message> {
        self.gesture = super::Gesture::DetailsResize { from_x: crate::pointer::get().x, start_w: self.details_w };
        crate::pointer::arm(true);
        Task::none()
    }

    pub(super) fn save_details_width(&mut self) -> Task<Message> {
        match crate::session::set_setting("details_width", &format!("{:.0}", self.details_w)) {
            Ok(()) => Task::none(),
            Err(e) => self.notify(trf("Não salvou a largura do painel: {}", &[&e]), true),
        }
    }

    /// Chamado depois de toda mensagem; só lê o disco quando o item sob o cursor mudou.
    pub(super) fn refresh_details(&mut self) -> Task<Message> {
        if !self.details_on {
            return Task::none();
        }
        // Na Lixeira o arquivo não está no caminho original: mostra o que a própria lista sabe.
        if crate::trashbin::is(&self.tab().path) {
            let Some(e) = self.tab().current() else {
                self.details = None;
                return Task::none();
            };
            if self.details.as_ref().is_none_or(|d| d.path != e.path) {
                let parent = e.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                let mut props = vec![("Local original".to_string(), parent), ("Excluído em".into(), arbor_core::human_time(e.modified))];
                if !e.is_dir {
                    props.push(("Tamanho".into(), arbor_core::human_size(e.size)));
                }
                self.details =
                    Some(Details { path: e.path.clone(), preview: Some(Preview::Other { info: vec![] }), props, link: None, hash: None });
            }
            return Task::none();
        }
        let want = self.tab().current().map(|e| e.path.clone());
        match (want, &self.details) {
            (Some(w), Some(d)) if d.path == w => Task::none(),
            (Some(w), _) => {
                self.details = Some(Details { path: w.clone(), preview: None, props: vec![], link: None, hash: None });
                media::focus(media::Spot::Details, &w);
                let path = w.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            // o cursor já passou: o resultado seria descartado
                            let preview = if media::in_focus(&w) { media::load_preview(&w) } else { Preview::Error(String::new()) };
                            (preview, props::props(&w), read_link_info(&w))
                        })
                        .await
                        .unwrap_or_else(|_| (Preview::Error("falhou".into()), vec![], None))
                    },
                    move |(preview, props, link)| Message::DetailsLoaded { path: path.clone(), preview, props, link },
                )
            }
            (None, _) => {
                self.details = None;
                Task::none()
            }
        }
    }

    pub(super) fn on_details(
        &mut self,
        path: PathBuf,
        preview: Preview,
        props: Vec<(String, String)>,
        link: Option<LinkInfo>,
    ) -> Task<Message> {
        let Some(d) = self.details.as_mut().filter(|d| d.path == path) else { return Task::none() };
        let task = if preview.needs_wave() { load_wave(path) } else { Task::none() };
        d.preview = Some(preview);
        d.props = props;
        d.link = link;
        task
    }

    /// A forma de onda chega depois da prévia; serve ao painel e à prévia (Espaço) se ainda mostram o arquivo.
    pub(super) fn on_wave(&mut self, path: PathBuf, wave: Option<iced::widget::image::Handle>) -> Task<Message> {
        let Some(wave) = wave else { return Task::none() };
        let details = self.details.as_mut().filter(|d| d.path == path).and_then(|d| d.preview.as_mut());
        let preview = match &mut self.overlay {
            super::Overlay::Preview { path: p, content, .. } if *p == path => content.as_mut(),
            _ => None,
        };
        for p in details.into_iter().chain(preview) {
            if let Preview::Media { wave: slot @ None, .. } = p {
                *slot = Some(wave.clone());
            }
        }
        Task::none()
    }

    /// Hash sob demanda: ler um arquivo de vários GB a cada troca de cursor seria caro demais.
    pub(super) fn hash_file(&mut self, path: PathBuf) -> Task<Message> {
        let Some(d) = self.details.as_mut().filter(|d| d.path == path) else { return Task::none() };
        d.hash = Some("Calculando…".into());
        let p = path.clone();
        Task::perform(
            async move { tokio::task::spawn_blocking(move || props::sha256(&p)).await.unwrap_or_else(|e| Err(e.to_string())) },
            move |result| Message::Hashed { path: path.clone(), result },
        )
    }

    pub(super) fn on_hashed(&mut self, path: PathBuf, result: Result<String, String>) -> Task<Message> {
        if let Some(d) = self.details.as_mut().filter(|d| d.path == path) {
            d.hash = Some(result.unwrap_or_else(|e| trf("Não foi possível ler: {}", &[&e])));
        }
        Task::none()
    }
}

pub(super) fn load_wave(path: PathBuf) -> Task<Message> {
    Task::perform(media::wave(path.clone()), move |wave| Message::WaveLoaded { path: path.clone(), wave })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_width_stays_between_minimum_and_half_the_window() {
        assert_eq!(clamp_width(100.0, 1280.0, 247.0), MIN_W, "fino demais some o conteúdo");
        assert_eq!(clamp_width(900.0, 1280.0, 247.0), 640.0, "nunca passa da metade da janela");
        assert_eq!(clamp_width(360.0, 1280.0, 247.0), 360.0);
        assert_eq!(clamp_width(300.0, 640.0, 187.0), 253.0, "numa tela de 640 px a lista guarda o lugar dos nomes");
        assert_eq!(clamp_width(500.0, 300.0, 187.0), MIN_W, "janela minúscula ainda deixa o mínimo");
    }

    #[cfg(unix)]
    #[test]
    fn reads_valid_and_broken_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("alvo.txt");
        std::fs::write(&file, "ok").unwrap();
        let ok_link = dir.path().join("link-ok");
        std::os::unix::fs::symlink("alvo.txt", &ok_link).unwrap();
        let bad_link = dir.path().join("link-quebrado");
        std::os::unix::fs::symlink("sumiu.txt", &bad_link).unwrap();

        let info = read_link_info(&ok_link).expect("link válido");
        assert_eq!(info.target, PathBuf::from("alvo.txt"));
        assert!(!info.broken);
        assert!(!info.is_dir);

        let bad = read_link_info(&bad_link).expect("link quebrado");
        assert!(bad.broken);

        assert!(read_link_info(&file).is_none());
    }
}
