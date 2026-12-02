//! Mapa de uso de disco da pasta aberta (treemap): mede os itens diretos em segundo plano e mostra um
//! retângulo por item; clicar numa pasta desce nela. O cálculo dos retângulos mora em `arbor_core::treemap`.

use super::{App, Message, Overlay};
use crate::computer;
use arbor_core::treemap::{self, Node};
use iced::Task;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Itens além deste número viram um bloco "outros": retângulos de poucos pixels não informam nada.
const MAX_TILES: usize = 60;

impl App {
    pub(super) fn open_disk_usage(&mut self) -> Task<Message> {
        let dir = self.tab().path.clone();
        if computer::is_virtual(&dir) || arbor_core::archive::split(&dir).is_some() {
            return self.notify("Este local não tem mapa de uso de disco", false);
        }
        self.scan_disk(dir)
    }

    pub(super) fn scan_disk(&mut self, dir: PathBuf) -> Task<Message> {
        self.disk_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.disk_stop = stop.clone();
        self.overlay = Overlay::DiskUsage { dir: dir.clone(), nodes: None };
        let path = dir.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || treemap::children(&path, &stop).map(|n| treemap::fold_tail(n, MAX_TILES, &path)))
                    .await
                    .ok()
                    .flatten()
            },
            move |nodes| Message::DiskScanned { dir: dir.clone(), nodes },
        )
    }

    pub(super) fn on_disk_scanned(&mut self, dir: PathBuf, found: Option<Vec<Node>>) -> Task<Message> {
        if let Overlay::DiskUsage { dir: d, nodes } = &mut self.overlay {
            if *d == dir {
                *nodes = Some(found.unwrap_or_default());
            }
        }
        Task::none()
    }

    /// Fecha o mapa e leva a aba para a pasta mostrada.
    pub(super) fn disk_go(&mut self, dir: PathBuf) -> Task<Message> {
        self.disk_stop.store(true, Ordering::Relaxed);
        self.overlay = Overlay::None;
        let pane = self.active;
        self.navigate(pane, dir)
    }
}
