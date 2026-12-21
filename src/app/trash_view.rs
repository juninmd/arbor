//! Comandos da Lixeira navegável e o "Excluir permanentemente" (Shift+Delete), sempre com confirmação.

use super::{App, Message, Overlay};
use crate::commands::Cmd;
use crate::i18n::tr;
use crate::{computer, trashbin};
use arbor_core::ops::{self, Op};
use arbor_core::{Entry, Snapshot};
use iced::Task;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Irreversible {
    Purge(Vec<PathBuf>),
    Empty,
    DeleteNow(Vec<PathBuf>),
    /// "Sincronizar com o outro painel": copiar substituindo as versões antigas do destino.
    Sync {
        sources: Vec<PathBuf>,
        dest: PathBuf,
    },
}

impl Irreversible {
    /// Apaga dados (o botão de confirmar vai na cor de perigo).
    pub fn destroys(&self) -> bool {
        !matches!(self, Irreversible::Sync { .. })
    }

    /// Texto do botão de confirmar.
    pub fn verb(&self) -> &'static str {
        match self {
            Irreversible::Sync { .. } => "Sincronizar",
            _ => "Excluir",
        }
    }
}

fn blocking(f: impl FnOnce() -> Result<String, String> + Send + 'static) -> Task<Message> {
    Task::perform(async move { tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| Err(e.to_string())) }, Message::TrashDone)
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 item".into()
    } else {
        format!("{n} itens")
    }
}

impl App {
    pub(super) fn on_trash_listed(&mut self, result: Result<Vec<Entry>, String>) -> Task<Message> {
        let (entries, error) = match result {
            Ok(v) => (v, None),
            Err(e) => (vec![], Some(e)),
        };
        let snap = Snapshot { entries: Arc::new(entries), complete: true, elapsed: Duration::ZERO, error };
        let tabs: Vec<_> =
            self.panes.iter().flat_map(|p| &p.tabs).filter(|t| trashbin::is(&t.path)).map(|t| (t.id, t.generation)).collect();
        Task::batch(tabs.into_iter().map(|(id, generation)| self.on_listed(id, generation, snap.clone())).collect::<Vec<_>>())
    }

    pub(super) fn trash_cmd(&mut self, cmd: Cmd) -> Task<Message> {
        let in_trash = trashbin::is(&self.tab().path);
        let targets = self.tab().targets();
        match cmd {
            Cmd::Restore if in_trash && !targets.is_empty() => blocking(move || {
                trashbin::restore(&targets).map(|n| format!("{} {}", count(n), if n == 1 { "restaurado" } else { "restaurados" }))
            }),
            Cmd::Purge if in_trash && !targets.is_empty() => {
                let text = format!("Excluir {} da Lixeira para sempre?", count(targets.len()));
                self.overlay = Overlay::Confirm { text, action: Irreversible::Purge(targets) };
                Task::none()
            }
            Cmd::EmptyTrash => {
                self.overlay = Overlay::Confirm { text: "Esvaziar a Lixeira? Não dá para desfazer.".into(), action: Irreversible::Empty };
                Task::none()
            }
            Cmd::DeleteNow if !computer::is_virtual(&self.tab().path) && !targets.is_empty() => {
                let text = format!("Excluir {} permanentemente, sem passar pela Lixeira?", count(targets.len()));
                self.overlay = Overlay::Confirm { text, action: Irreversible::DeleteNow(targets) };
                Task::none()
            }
            Cmd::DeleteNow if trashbin::is(&self.tab().path) => self.trash_cmd(Cmd::Purge),
            _ => Task::none(),
        }
    }

    pub(super) fn confirmed(&mut self) -> Task<Message> {
        let Overlay::Confirm { action, .. } = std::mem::replace(&mut self.overlay, Overlay::None) else { return Task::none() };
        match action {
            Irreversible::Purge(paths) => blocking(move || {
                trashbin::purge(&paths).map(|n| format!("{} {} da Lixeira", count(n), if n == 1 { "excluído" } else { "excluídos" }))
            }),
            Irreversible::Empty => blocking(|| trashbin::empty().map(|n| format!("Lixeira esvaziada ({})", count(n)))),
            Irreversible::DeleteNow(paths) => blocking(move || {
                trashbin::delete_now(&paths)
                    .map(|n| format!("{} {} permanentemente", count(n), if n == 1 { "excluído" } else { "excluídos" }))
            }),
            Irreversible::Sync { sources, dest } => self.start_sync(sources, dest),
        }
    }

    /// Mandar para a Lixeira falhou porque o local não tem uma: pergunta se exclui de vez o que ficou.
    pub(super) fn no_trash_here(&mut self, op: Op) -> Task<Message> {
        let Op::Trash { paths } = op else { return self.notify(tr(ops::NO_TRASH), true) };
        let mut paths: Vec<PathBuf> = paths.into_iter().filter(|p| p.symlink_metadata().is_ok()).collect();
        // Outra exclusão no mesmo local já está perguntando: junta numa pergunta só.
        match &self.overlay {
            Overlay::Confirm { action: Irreversible::DeleteNow(asked), .. } => {
                paths.retain(|p| !asked.contains(p));
                paths.splice(0..0, asked.iter().cloned());
            }
            Overlay::None => {}
            _ => return self.notify(tr(ops::NO_TRASH), true),
        }
        if paths.is_empty() {
            return self.notify(tr(ops::NO_TRASH), true);
        }
        let text = match paths.len() {
            1 => tr("Este local não tem Lixeira. Excluir 1 item permanentemente? Não dá para desfazer.").to_string(),
            n => tr("Este local não tem Lixeira. Excluir {} itens permanentemente? Não dá para desfazer.").replace("{}", &n.to_string()),
        };
        self.overlay = Overlay::Confirm { text, action: Irreversible::DeleteNow(paths) };
        Task::none()
    }

    pub(super) fn on_trash_done(&mut self, result: Result<String, String>) -> Task<Message> {
        let note = match result {
            Ok(text) => self.notify(text, false),
            Err(e) => self.notify(format!("Lixeira: {e}"), true),
        };
        // A Lixeira não tem observador de disco: relista as abas abertas nela.
        let reload: Vec<usize> = (0..2).filter(|&p| trashbin::is(&self.panes[p].tab().path)).collect();
        let tasks: Vec<_> = reload.into_iter().map(|p| self.load(p, trashbin::path(), true)).collect();
        Task::batch(tasks.into_iter().chain([note]))
    }
}
