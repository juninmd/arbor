//! Pastas expandidas dentro da lista em Detalhes: a seta ao lado da pasta (ou → / ←) mostra o conteúdo ali mesmo,
//! recuado. O conteúdo de cada pasta aberta entra em `Tab::entries` (a ordenação, a seleção e as ações valem
//! como em qualquer linha) e `Tab::view` ganha a ordem de árvore. `Tab::expanded` guarda o que está aberto, por
//! caminho, então voltar para a pasta ou atualizar reabre o que estava aberto.

use super::{App, Message, Tab};
use crate::computer;
use crate::i18n::trf;
use arbor_core::{scan, sort_entries, Snapshot};
use iced::Task;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Acima disto de itens na lista, expandir mais pastas é recusado: a lista é virtualizada, a árvore não é infinita.
const MAX_ROWS: usize = 300_000;

/// Ordem de árvore: cada pasta aberta vem seguida dos filhos. `rows` são os itens visíveis (índices em `entries`)
/// na ordem de `entries`; devolve a nova ordem e o recuo de cada linha. Filhos cujo pai não está aberto somem.
pub fn tree_order(entries: &[arbor_core::Entry], rows: &[usize], root: &Path, open: &HashSet<PathBuf>) -> (Vec<usize>, Vec<u16>) {
    let mut kids: HashMap<&Path, Vec<usize>> = HashMap::new();
    let mut tops = Vec::new();
    for &i in rows {
        match entries[i].path.parent() {
            Some(p) if p == root => tops.push(i),
            Some(p) => kids.entry(p).or_default().push(i),
            None => {}
        }
    }
    let mut order = Vec::with_capacity(rows.len());
    let mut depth = Vec::with_capacity(rows.len());
    let mut stack: Vec<(usize, u16)> = tops.into_iter().rev().map(|i| (i, 0)).collect();
    while let Some((i, d)) = stack.pop() {
        order.push(i);
        depth.push(d);
        let e = &entries[i];
        if e.is_dir && open.contains(&e.path) {
            if let Some(list) = kids.get(e.path.as_path()) {
                stack.extend(list.iter().rev().map(|&k| (k, d + 1)));
            }
        }
    }
    (order, depth)
}

impl Tab {
    /// A lista aceita pastas expandidas: Detalhes, sem busca nem agrupamento, numa pasta de verdade.
    pub fn nest_ok(&self) -> bool {
        !self.grid && self.group.is_none() && self.search.is_none() && !computer::is_virtual(&self.path)
    }

    /// Recuo (em níveis) da linha `view_index`.
    pub fn depth_of(&self, view_index: usize) -> u16 {
        self.depth.get(view_index).copied().unwrap_or(0)
    }

    pub fn is_expanded(&self, path: &Path) -> bool {
        self.expanded.contains(path)
    }

    /// Aplica a ordem de árvore à `view` já filtrada.
    pub(super) fn nest_view(&mut self) {
        let (order, depth) = tree_order(&self.entries, &self.view, &self.path, &self.expanded);
        self.view = order;
        self.depth = depth;
    }

    /// Há itens de subpastas em `entries` (só então vale o custo de separá-los).
    pub(super) fn recount_kids(&mut self) {
        let root = self.path.clone();
        self.kids = self.entries.iter().any(|e| e.path.parent() != Some(root.as_path()));
    }
}

impl App {
    pub(super) fn toggle_expand(&mut self, id: u64, path: PathBuf) -> Task<Message> {
        let show = self.show_hidden;
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        if !tab.nest_ok() {
            return Task::none();
        }
        if tab.expanded.remove(&path) {
            tab.kids = true; // a reconstrução da `view` já precisa separar os itens de subpastas
            tab.edit_entries(show, |entries| {
                Arc::make_mut(entries).retain(|e| e.path == path || !e.path.starts_with(&path));
            });
            tab.recount_kids();
            return Task::none();
        }
        if tab.entries.len() >= MAX_ROWS {
            return self.notify("Há itens demais na lista para expandir mais pastas", true);
        }
        tab.expanded.insert(path.clone());
        self.load_children(id, path)
    }

    fn load_children(&mut self, id: u64, dir: PathBuf) -> Task<Message> {
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        let (generation, sort) = (tab.generation, tab.sort);
        Task::perform(
            async move {
                let d = dir.clone();
                let snap = tokio::task::spawn_blocking(move || scan::scan_all(&d, sort)).await.ok();
                (dir, snap)
            },
            move |(dir, snap)| Message::Expanded { tab: id, generation, dir, snap },
        )
    }

    /// Chegou o conteúdo de uma pasta expandida.
    pub(super) fn on_expanded(&mut self, id: u64, generation: u64, dir: PathBuf, snap: Option<Snapshot>) -> Task<Message> {
        let show = self.show_hidden;
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        if tab.generation != generation || !tab.expanded.contains(&dir) || !tab.nest_ok() {
            return Task::none();
        }
        let Some(snap) = snap.filter(|s| s.error.is_none()) else {
            tab.expanded.remove(&dir);
            return self.notify(trf("Não consegui abrir {}", &[&dir.display()]), true);
        };
        let sort = tab.sort;
        tab.kids = true;
        let more: Vec<PathBuf> =
            snap.entries.iter().filter(|e| e.is_dir && tab.expanded.contains(&e.path)).map(|e| e.path.clone()).collect();
        tab.edit_entries(show, |entries| {
            let all = Arc::make_mut(entries);
            all.retain(|e| e.path == dir || !e.path.starts_with(&dir));
            if all.len() + snap.entries.len() <= MAX_ROWS {
                all.extend(snap.entries.iter().cloned());
                sort_entries(all, sort);
            }
        });
        tab.recount_kids();
        // pastas abertas dentro desta (lembradas de antes) voltam a abrir
        Task::batch(more.into_iter().map(|d| self.load_children(id, d)))
    }

    /// Depois de ler a pasta de novo, reabre as que estavam abertas.
    pub(super) fn reopen_expanded(&mut self, id: u64) -> Task<Message> {
        let Some(tab) = self.find_tab(id) else { return Task::none() };
        if !tab.nest_ok() || tab.expanded.is_empty() {
            return Task::none();
        }
        let root = tab.path.clone();
        let wanted: Vec<PathBuf> = tab
            .entries
            .iter()
            .filter(|e| e.is_dir && tab.expanded.contains(&e.path) && e.path.parent() == Some(root.as_path()))
            .map(|e| e.path.clone())
            .collect();
        Task::batch(wanted.into_iter().map(|d| self.load_children(id, d)))
    }

    /// → abre a pasta no lugar (e desce para o primeiro filho se já está aberta); ← fecha ou sobe para a pasta-mãe.
    /// `None`: a tecla segue o comportamento de sempre (→ entra na pasta, ← sobe).
    pub(super) fn expand_key(&mut self, right: bool) -> Option<Task<Message>> {
        let tab = self.tab();
        if !tab.nest_ok() {
            return None;
        }
        let e = tab.current()?;
        let (id, path, open, is_dir) = (tab.id, e.path.clone(), tab.is_expanded(&e.path), e.is_dir);
        if right {
            return match (is_dir, open) {
                (true, false) => Some(self.toggle_expand(id, path)),
                (true, true) => Some(self.move_cursor(1, false)),
                _ => None,
            };
        }
        if is_dir && open {
            return Some(self.toggle_expand(id, path));
        }
        let depth = tab.depth_of(tab.cursor);
        if depth == 0 {
            return None;
        }
        let parent = (0..tab.cursor).rev().find(|&i| tab.depth_of(i) < depth)?;
        let delta = tab.cursor as isize - parent as isize;
        Some(self.move_cursor(-delta, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arbor_core::Entry;

    fn e(path: &str, dir: bool) -> Entry {
        let p = PathBuf::from(path);
        let mut x = Entry::synthetic(p.file_name().unwrap().to_str().unwrap(), dir, 1);
        x.path = p;
        x
    }

    fn names(entries: &[Entry], order: &[usize]) -> Vec<String> {
        order.iter().map(|&i| entries[i].name.clone()).collect()
    }

    #[test]
    fn a_aba_mostra_a_arvore_em_detalhes_e_so_a_pasta_na_grade() {
        let mut tab = Tab::new(1, PathBuf::from("/r"));
        tab.edit_entries(false, |en| *en = vec![e("/r/a", true), e("/r/b.txt", false)].into());
        tab.expanded.insert(PathBuf::from("/r/a"));
        tab.kids = true;
        tab.edit_entries(false, |en| {
            let all = Arc::make_mut(en);
            all.push(e("/r/a/x", false));
            sort_entries(all, tab_sort());
        });
        let shown = |t: &Tab| t.view.iter().map(|&i| t.entries[i].name.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&tab), ["a", "x", "b.txt"]);
        assert_eq!((0..3).map(|i| tab.depth_of(i)).collect::<Vec<_>>(), [0, 1, 0]);
        tab.grid = true;
        tab.edit_entries(false, |_| {});
        assert_eq!(shown(&tab), ["a", "b.txt"], "grade não tem árvore: filhos ficam de fora");
        tab.grid = false;
        tab.expanded.clear();
        tab.edit_entries(false, |_| {});
        assert_eq!(shown(&tab), ["a", "b.txt"], "fechada: sem filhos");
    }

    fn tab_sort() -> arbor_core::Sort {
        arbor_core::Sort::default()
    }

    #[test]
    fn filhos_vem_logo_depois_da_pasta_aberta_com_o_recuo() {
        // entries já ordenadas por nome, pastas e filhos misturados, como o `sort_entries` deixa
        let entries = vec![
            e("/r/a", true),
            e("/r/a/x", false),
            e("/r/a/sub", true),
            e("/r/a/sub/deep", false),
            e("/r/b", true),
            e("/r/c.txt", false),
        ];
        let rows: Vec<usize> = (0..entries.len()).collect();
        let open: HashSet<PathBuf> = ["/r/a", "/r/a/sub"].iter().map(PathBuf::from).collect();
        let (order, depth) = tree_order(&entries, &rows, Path::new("/r"), &open);
        assert_eq!(names(&entries, &order), ["a", "x", "sub", "deep", "b", "c.txt"]);
        assert_eq!(depth, [0, 1, 1, 2, 0, 0]);
    }

    #[test]
    fn pasta_fechada_esconde_os_filhos_que_sobraram() {
        let entries = vec![e("/r/a", true), e("/r/a/x", false), e("/r/a/sub", true), e("/r/a/sub/deep", false)];
        let rows: Vec<usize> = (0..entries.len()).collect();
        let open: HashSet<PathBuf> = ["/r/a/sub"].iter().map(PathBuf::from).collect();
        let (order, depth) = tree_order(&entries, &rows, Path::new("/r"), &open);
        assert_eq!(names(&entries, &order), ["a"], "a pasta-mãe fechada não mostra nem os netos abertos");
        assert_eq!(depth, [0]);
    }

    #[test]
    fn ocultos_e_filtro_so_tiram_linhas_da_view() {
        let entries = vec![e("/r/a", true), e("/r/a/x", false), e("/r/a/y", false)];
        let open: HashSet<PathBuf> = ["/r/a"].iter().map(PathBuf::from).collect();
        let (order, depth) = tree_order(&entries, &[0, 2], Path::new("/r"), &open);
        assert_eq!(names(&entries, &order), ["a", "y"]);
        assert_eq!(depth, [0, 1]);
    }
}
