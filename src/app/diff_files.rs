//! Comparar dois arquivos na prévia, como o `git diff`: Espaço com dois arquivos da mesma extensão selecionados, ou o
//! comando "Comparar dois arquivos" para qualquer par. Binários vão para a prévia comum ou a ferramenta externa.

use super::{content::blocking, App, Message, Overlay};
use crate::i18n::trf;
use crate::text_diff::{self, Failure, Outcome};
use arbor_core::{materialize, Entry};
use iced::keyboard::key::{Key, Named};
use iced::widget::operation::{self as op, AbsoluteOffset};
use iced::Task;
use std::path::{Path, PathBuf};

pub const SCROLL: &str = "diff-scroll";
/// Quanto uma seta rola.
const LINE: f32 = 54.0;

/// O par aberto: `old` são as linhas com `-`, `new` as com `+`.
pub struct Pair {
    pub old: PathBuf,
    pub new: PathBuf,
    /// `None` enquanto lê e compara.
    pub content: Option<Result<Outcome, Failure>>,
    pub scroll_y: f32,
    /// Aberto pelo Espaço: se não for texto, volta para a prévia comum.
    from_preview: bool,
}

fn same_extension(a: &Path, b: &Path) -> bool {
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase());
    ext(a) == ext(b)
}

/// O modificado há mais tempo vira o lado antigo; no empate, vale a ordem da lista.
fn by_age<'a>(a: &'a Entry, b: &'a Entry) -> (&'a Entry, &'a Entry) {
    if b.modified < a.modified {
        (b, a)
    } else {
        (a, b)
    }
}

impl App {
    /// Os dois arquivos selecionados na aba ativa, do mais antigo para o mais novo.
    pub fn selected_pair(&self) -> Option<(&Entry, &Entry)> {
        let tab = self.tab();
        if tab.selected.len() != 2 {
            return None;
        }
        let mut chosen = tab.view.iter().map(|&i| &tab.entries[i]).filter(|e| tab.selected.contains(&e.path));
        let (a, b) = (chosen.next()?, chosen.next()?);
        (!a.is_dir && !b.is_dir).then(|| by_age(a, b))
    }

    /// O par que o Espaço compara sozinho.
    pub(super) fn same_kind_pair(&self) -> Option<(PathBuf, PathBuf)> {
        self.selected_pair().filter(|(a, b)| same_extension(&a.path, &b.path)).map(|(a, b)| (a.path.clone(), b.path.clone()))
    }

    /// Os dois selecionados, ou o do cursor em cada painel.
    pub(super) fn compare_pair(&self) -> Option<(PathBuf, PathBuf)> {
        if let Some((a, b)) = self.selected_pair() {
            return Some((a.path.clone(), b.path.clone()));
        }
        if !self.dual || self.tab().selected.len() > 1 {
            return None;
        }
        let (a, b) = (self.panes[0].tab().current()?, self.panes[1].tab().current()?);
        (!a.is_dir && !b.is_dir && a.path != b.path).then(|| (a.path.clone(), b.path.clone()))
    }

    pub(super) fn compare_files(&mut self) -> Task<Message> {
        match self.compare_pair() {
            Some((old, new)) => self.open_diff(old, new, false),
            None => self.notify("Selecione dois arquivos (ou um em cada painel)", false),
        }
    }

    pub(super) fn open_diff(&mut self, old: PathBuf, new: PathBuf, from_preview: bool) -> Task<Message> {
        self.overlay = Overlay::Diff(Pair { old: old.clone(), new: new.clone(), content: None, scroll_y: 0.0, from_preview });
        let (a, b) = (old.clone(), new.clone());
        let work = async move {
            tokio::task::spawn_blocking(move || text_diff::load(&a, &b)).await.unwrap_or_else(|e| Err(Failure::Io(e.to_string())))
        };
        Task::perform(work, move |content| Message::DiffLoaded { old: old.clone(), new: new.clone(), content })
    }

    pub(super) fn on_diff(&mut self, old: PathBuf, new: PathBuf, content: Result<Outcome, Failure>) -> Task<Message> {
        let Overlay::Diff(pair) = &mut self.overlay else { return Task::none() };
        if pair.old != old || pair.new != new {
            return Task::none();
        }
        if content != Err(Failure::NotText) {
            pair.content = Some(content);
            return op::scroll_to(SCROLL, AbsoluteOffset { x: 0.0, y: 0.0 });
        }
        if pair.from_preview {
            self.open_preview()
        } else {
            self.diff_external()
        }
    }

    pub(super) fn diff_scrolled(&mut self, y: f32) -> Task<Message> {
        if let Overlay::Diff(pair) = &mut self.overlay {
            pair.scroll_y = y;
        }
        Task::none()
    }

    pub(super) fn diff_swap(&mut self) -> Task<Message> {
        let Overlay::Diff(pair) = &self.overlay else { return Task::none() };
        let (old, new, from_preview) = (pair.new.clone(), pair.old.clone(), pair.from_preview);
        self.open_diff(old, new, from_preview)
    }

    /// Fecha o diff e abre a ferramenta configurada; se os bytes são iguais, só avisa.
    pub(super) fn diff_external(&mut self) -> Task<Message> {
        let Overlay::Diff(pair) = &self.overlay else { return Task::none() };
        let (a, b) = (pair.old.clone(), pair.new.clone());
        self.overlay = Overlay::None;
        blocking(move || {
            let real = |p: &Path| materialize::real(p).map_err(|e| e.to_string());
            let (a, b) = (real(&a)?, real(&b)?);
            match crate::diff::first_difference(&a, &b) {
                Ok(None) => Ok("Arquivos idênticos".into()),
                Ok(Some(at)) => crate::diff::open_tool(&a, &b)
                    .map(|tool| trf("Diferem a partir do byte {}; abrindo no {}", &[&at, &tool]))
                    .map_err(|e| trf("Diferem a partir do byte {}; {}", &[&at, &e])),
                Err(e) => Err(e.to_string()),
            }
        })
    }

    pub(super) fn diff_key(&mut self, named: Option<Named>, key: &Key) -> Task<Message> {
        if self.modifiers.command() || self.modifiers.alt() {
            return Task::none();
        }
        let page = (self.window.height - 320.0).max(LINE);
        let by = |x: f32, y: f32| op::scroll_by(SCROLL, AbsoluteOffset { x, y });
        match named {
            Some(Named::Escape | Named::Space) => {
                self.overlay = Overlay::None;
                Task::none()
            }
            Some(Named::ArrowDown) => by(0.0, LINE),
            Some(Named::ArrowUp) => by(0.0, -LINE),
            Some(Named::ArrowRight) => by(LINE, 0.0),
            Some(Named::ArrowLeft) => by(-LINE, 0.0),
            Some(Named::PageDown) => by(0.0, page),
            Some(Named::PageUp) => by(0.0, -page),
            Some(Named::Home) => op::scroll_to(SCROLL, AbsoluteOffset { x: 0.0, y: 0.0 }),
            Some(Named::End) => op::snap_to_end(SCROLL),
            _ => match key {
                Key::Character(c) if c.eq_ignore_ascii_case("x") => self.diff_swap(),
                Key::Character(c) if c.eq_ignore_ascii_case("e") => self.diff_external(),
                _ => Task::none(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::same_extension;
    use std::path::Path;

    #[test]
    fn mesma_extensao_ignora_maiusculas_e_aceita_nenhuma() {
        let same = |a: &str, b: &str| same_extension(Path::new(a), Path::new(b));
        assert!(same("a.TXT", "b.txt"));
        assert!(same("Makefile", "LICENSE"));
        assert!(!same("a.rs", "a.txt"));
        assert!(!same("a", "a.txt"));
    }
}
