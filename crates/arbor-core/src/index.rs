//! Índice de nomes em memória (opt-in): uma varredura paralela guarda só os nomes, e a busca por nome
//! vira um passeio por arrays em vez de uma travessia de disco. Layout "struct of arrays": nomes
//! concatenados em dois arenas (original e minúsculo), pastas internadas uma vez e índices `u32` por item,
//! então um milhão de arquivos custa dezenas de MB, não centenas.

use crate::search::Query;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Acima disso o arena de nomes deixaria de caber em `u32`: a varredura para e o índice fica parcial.
const ARENA_MAX: usize = u32::MAX as usize - (1 << 20);

#[derive(Debug, Default)]
pub struct NameIndex {
    dirs: Vec<PathBuf>,
    names: String,
    lower: String,
    /// Fim de cada nome nos dois arenas (o começo é o fim do anterior).
    name_end: Vec<u32>,
    lower_end: Vec<u32>,
    dir_of: Vec<u32>,
    is_dir: Vec<bool>,
    /// A varredura parou antes de ver tudo (cancelada ou arena cheio).
    pub partial: bool,
}

fn span(end: &[u32], i: usize) -> std::ops::Range<usize> {
    let start = if i == 0 { 0 } else { end[i - 1] as usize };
    start..end[i] as usize
}

impl NameIndex {
    pub fn len(&self) -> usize {
        self.dir_of.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dir_of.is_empty()
    }

    /// Bytes aproximados em memória, para mostrar ao usuário o custo do índice.
    pub fn memory(&self) -> usize {
        self.names.len() + self.lower.len() + self.len() * (4 * 3 + 1) + self.dirs.iter().map(|d| d.as_os_str().len() + 24).sum::<usize>()
    }

    fn push(&mut self, dir: u32, name: &str, is_dir: bool) -> bool {
        let low = name.to_lowercase();
        if self.names.len() + name.len() > ARENA_MAX || self.lower.len() + low.len() > ARENA_MAX {
            self.partial = true;
            return false;
        }
        self.names.push_str(name);
        self.lower.push_str(&low);
        self.name_end.push(self.names.len() as u32);
        self.lower_end.push(self.lower.len() as u32);
        self.dir_of.push(dir);
        self.is_dir.push(is_dir);
        true
    }

    fn walk(&mut self, root: &Path, stop: &AtomicBool) {
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            if stop.load(Ordering::Relaxed) {
                self.partial = true;
                return;
            }
            let Ok(read) = std::fs::read_dir(&dir) else { continue };
            let id = self.dirs.len() as u32;
            self.dirs.push(dir.clone());
            for e in read.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                let name = e.file_name();
                let is_dir = ft.is_dir();
                if !self.push(id, &name.to_string_lossy(), is_dir) {
                    return;
                }
                if is_dir {
                    pending.push(e.path());
                }
            }
        }
    }

    fn merge(parts: Vec<NameIndex>) -> NameIndex {
        let mut out = NameIndex::default();
        for p in parts {
            let shift = out.dirs.len() as u32;
            let (name_base, lower_base) = (out.names.len(), out.lower.len());
            if name_base + p.names.len() > ARENA_MAX || lower_base + p.lower.len() > ARENA_MAX {
                out.partial = true;
                continue;
            }
            out.partial |= p.partial;
            out.names.push_str(&p.names);
            out.lower.push_str(&p.lower);
            out.name_end.extend(p.name_end.iter().map(|e| e + name_base as u32));
            out.lower_end.extend(p.lower_end.iter().map(|e| e + lower_base as u32));
            out.dir_of.extend(p.dir_of.iter().map(|d| d + shift));
            out.is_dir.extend(p.is_dir);
            out.dirs.extend(p.dirs);
        }
        out
    }

    /// Varre `root` (cada subpasta do primeiro nível numa tarefa do rayon). Links não são seguidos.
    pub fn build(root: &Path, stop: &AtomicBool) -> NameIndex {
        let mut top = NameIndex::default();
        let mut subdirs = vec![];
        if let Ok(read) = std::fs::read_dir(root) {
            top.dirs.push(root.to_path_buf());
            for e in read.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                let is_dir = ft.is_dir();
                top.push(0, &e.file_name().to_string_lossy(), is_dir);
                if is_dir {
                    subdirs.push(e.path());
                }
            }
        }
        let mut parts: Vec<NameIndex> = subdirs
            .par_iter()
            .map(|d| {
                let mut part = NameIndex::default();
                part.walk(d, stop);
                part
            })
            .collect();
        parts.insert(0, top);
        NameIndex::merge(parts)
    }

    /// Caminhos que casam com a consulta (nome, sem diferenciar maiúsculas), em ordem de varredura, até `limit`.
    pub fn search(&self, query: &Query, limit: usize) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for i in 0..self.len() {
            if query.matches_lowered(&self.lower[span(&self.lower_end, i)]) {
                out.push(self.dirs[self.dir_of[i] as usize].join(&self.names[span(&self.name_end, i)]));
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    pub fn is_dir(&self, i: usize) -> bool {
        self.is_dir[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for dir in ["docs", "docs/2025", "fotos"] {
            std::fs::create_dir_all(d.path().join(dir)).unwrap();
        }
        for f in ["docs/Relatório Final.pdf", "docs/2025/relatorio_jan.txt", "fotos/IMG_0001.jpg", "fotos/IMG_0002.jpg", "raiz.md"] {
            std::fs::write(d.path().join(f), "x").unwrap();
        }
        d
    }

    fn found(ix: &NameIndex, q: &str, root: &Path) -> Vec<String> {
        let mut v: Vec<String> = ix
            .search(&Query::parse(q).unwrap(), 100)
            .iter()
            .map(|p| p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn acha_por_palavras_e_curinga_sem_diferenciar_maiusculas() {
        let d = tree();
        let ix = NameIndex::build(d.path(), &AtomicBool::new(false));
        assert_eq!(ix.len(), 8, "3 na raiz, 2 em docs, 1 em 2025, 2 em fotos");
        assert_eq!(found(&ix, "RELATÓRIO final", d.path()), ["docs/Relatório Final.pdf"]);
        assert_eq!(found(&ix, "img_????.jpg", d.path()), ["fotos/IMG_0001.jpg", "fotos/IMG_0002.jpg"]);
        assert_eq!(found(&ix, "2025", d.path()), ["docs/2025"]);
        assert!(found(&ix, "nada disso", d.path()).is_empty());
    }

    #[test]
    fn limite_corta_e_cancelada_vira_parcial() {
        let d = tree();
        let ix = NameIndex::build(d.path(), &AtomicBool::new(false));
        assert_eq!(ix.search(&Query::parse("img").unwrap(), 1).len(), 1);
        assert!(!ix.partial);
        let cut = NameIndex::build(d.path(), &AtomicBool::new(true));
        assert!(cut.partial, "cancelar marca o índice como incompleto");
    }

    #[test]
    fn pastas_sao_marcadas_e_ocupam_pouco() {
        let d = tree();
        let ix = NameIndex::build(d.path(), &AtomicBool::new(false));
        let dirs = (0..ix.len()).filter(|&i| ix.is_dir(i)).count();
        assert_eq!(dirs, 3);
        assert!(ix.memory() < 4096, "{}", ix.memory());
    }

    #[test]
    fn link_nao_e_seguido() {
        let d = tree();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(d.path().join("docs"), d.path().join("atalho")).unwrap();
            let ix = NameIndex::build(d.path(), &AtomicBool::new(false));
            assert_eq!(found(&ix, "relatorio_jan", d.path()), ["docs/2025/relatorio_jan.txt"], "o arquivo aparece uma vez só");
        }
    }
}
