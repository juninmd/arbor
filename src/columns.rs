//! Colunas da lista (Tipo, Tamanho, Modificado, Criado, Dimensões): mostrar/ocultar e largura por arraste, como no
//! Explorer. Guardadas em `~/.config/arbor/columns`, uma por linha: `chave largura visível`.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Kind,
    Size,
    Modified,
    Created,
    Dims,
}

pub const ALL: [Col; 5] = [Col::Kind, Col::Size, Col::Modified, Col::Created, Col::Dims];
/// Colunas que não vêm na listagem e são lidas só para as linhas visíveis.
pub const LAZY: [Col; 2] = [Col::Created, Col::Dims];
pub const MIN_W: f32 = 40.0;
pub const MAX_W: f32 = 400.0;
/// Largura que o nome mantém antes de as colunas começarem a sumir (ícone, nome e margens).
const NAME_MIN: f32 = 220.0;
/// Alça de arraste e espaçamento ao lado de cada coluna.
const GRIP_W: f32 = 10.0;

/// Lista mais larga que isto (ultra-wide): as colunas param de se afastar do nome, senão o olho perde a linha.
pub const LIST_MAX: f32 = 1700.0;

/// O que sobra à direita das colunas numa lista de `avail` px.
pub fn spare(avail: f32) -> Option<f32> {
    // abaixo de 10 px não paga o espaçamento da linha
    Some(avail - LIST_MAX).filter(|s| *s >= 10.0)
}

impl Col {
    fn index(self) -> usize {
        self as usize
    }

    fn code(self) -> &'static str {
        match self {
            Col::Kind => "kind",
            Col::Size => "size",
            Col::Modified => "modified",
            Col::Created => "created",
            Col::Dims => "dims",
        }
    }

    fn default_width(self) -> f32 {
        match self {
            Col::Kind => 64.0,
            Col::Size => 80.0,
            Col::Modified => 118.0,
            Col::Created => 118.0,
            Col::Dims => 96.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Columns {
    show: [bool; 5],
    width: [f32; 5],
    order: [Col; 5],
}

impl Default for Columns {
    fn default() -> Self {
        Columns { show: [true, true, true, false, false], width: ALL.map(Col::default_width), order: ALL }
    }
}

impl Columns {
    pub fn shown(&self, c: Col) -> bool {
        self.show[c.index()]
    }

    pub fn width(&self, c: Col) -> f32 {
        self.width[c.index()]
    }

    pub fn order(&self) -> &[Col; 5] {
        &self.order
    }

    pub fn any_lazy(&self) -> bool {
        LAZY.into_iter().any(|c| self.shown(c))
    }

    pub fn toggle(&mut self, c: Col) {
        self.show[c.index()] = !self.show[c.index()];
    }

    /// Move `c` uma posição para a esquerda (ou direita) na ordem exibida.
    pub fn move_col(&mut self, c: Col, left: bool) -> bool {
        let Some(pos) = self.order.iter().position(|&x| x == c) else { return false };
        let target = if left { pos.checked_sub(1) } else { (pos + 1 < self.order.len()).then_some(pos + 1) };
        let Some(target) = target else { return false };
        self.order.swap(pos, target);
        true
    }

    pub fn set_width(&mut self, c: Col, w: f32) {
        self.width[c.index()] = if w.is_finite() { w.clamp(MIN_W, MAX_W) } else { c.default_width() };
    }

    /// As colunas que cabem em `avail` px de lista: o nome guarda `NAME_MIN` e as da direita saem primeiro.
    /// Só a exibição muda; a escolha do usuário não é alterada.
    pub fn fitted(&self, avail: f32) -> Columns {
        let mut out = self.clone();
        let mut used: f32 = self.order.iter().filter(|c| out.shown(**c)).map(|c| out.width(*c) + GRIP_W).sum();
        for c in self.order.iter().rev() {
            if used <= (avail - NAME_MIN).max(0.0) {
                break;
            }
            if out.shown(*c) {
                used -= out.width(*c) + GRIP_W;
                out.show[c.index()] = false;
            }
        }
        out
    }

    pub fn file() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("arbor").join("columns"))
    }

    pub fn load(file: Option<&Path>) -> Columns {
        let mut c = Columns::default();
        let text = file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let mut seen = Vec::with_capacity(ALL.len());
        for line in text.lines() {
            let mut it = line.split_whitespace();
            let (Some(code), Some(w), Some(show)) = (it.next(), it.next(), it.next()) else { continue };
            let Some(col) = ALL.into_iter().find(|c| c.code() == code) else { continue };
            if !seen.contains(&col) {
                seen.push(col);
            }
            if let Ok(w) = w.parse::<f32>() {
                c.set_width(col, w);
            }
            c.show[col.index()] = show != "0";
        }
        if !seen.is_empty() {
            for col in ALL {
                if !seen.contains(&col) {
                    seen.push(col);
                }
            }
            c.order = seen.try_into().unwrap_or(ALL);
        }
        c
    }

    pub fn save(&self, file: Option<&Path>) -> Result<(), String> {
        let file = file.ok_or("sem pasta de configuração")?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text: String = self.order.iter().map(|&c| format!("{} {:.0} {}\n", c.code(), self.width(c), self.shown(c) as u8)).collect();
        std::fs::write(file, text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocultar_e_alargar_sobrevive_a_reabrir() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("cfg").join("columns");
        let mut c = Columns::load(Some(&f));
        assert_eq!(c, Columns::default(), "sem arquivo usa o padrão");
        c.toggle(Col::Kind);
        c.set_width(Col::Modified, 160.0);
        c.save(Some(&f)).unwrap();
        let c = Columns::load(Some(&f));
        assert!(!c.shown(Col::Kind) && c.shown(Col::Size));
        assert_eq!(c.width(Col::Modified), 160.0);
    }

    #[test]
    fn lista_estreita_esconde_as_colunas_da_direita_primeiro() {
        let c = Columns::default();
        assert_eq!(c.fitted(2000.0), c, "com espaço nada some");
        let narrow = c.fitted(420.0);
        assert!(!narrow.shown(Col::Modified) && narrow.shown(Col::Kind), "Modificado sai antes de Tipo");
        let tiny = c.fitted(100.0);
        assert!(ALL.iter().all(|col| !tiny.shown(*col)), "sem espaço fica só o nome");
        assert!(c.shown(Col::Modified), "o original não muda");
    }

    #[test]
    fn so_o_ultra_wide_deixa_sobra_a_direita() {
        assert_eq!(spare(1920.0 - 241.0), None, "Full HD fica como está");
        assert_eq!(spare(LIST_MAX + 300.0), Some(300.0));
    }

    #[test]
    fn largura_fica_nos_limites_e_linha_ruim_e_ignorada() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("columns");
        std::fs::write(&f, "size 5 1\nlixo\nkind abc 0\nmodified 9999 1\n").unwrap();
        let c = Columns::load(Some(&f));
        assert_eq!(c.width(Col::Size), MIN_W);
        assert_eq!(c.width(Col::Modified), MAX_W);
        assert!(!c.shown(Col::Kind));
        assert_eq!(c.width(Col::Kind), 64.0);
        assert!(!c.any_lazy(), "Criado e Dimensões começam desligadas");
        let mut c = c;
        c.set_width(Col::Size, f32::NAN);
        assert_eq!(c.width(Col::Size), 80.0);
    }

    #[test]
    fn reordenar_colunas_sobrevive_e_fitted_respeita_a_ordem() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("columns");
        let mut c = Columns::default();
        assert_eq!(c.order(), &[Col::Kind, Col::Size, Col::Modified, Col::Created, Col::Dims]);
        assert!(!c.move_col(Col::Kind, true), "primeira não vai mais para a esquerda");
        assert!(c.move_col(Col::Modified, true));
        assert_eq!(c.order(), &[Col::Kind, Col::Modified, Col::Size, Col::Created, Col::Dims]);
        let narrow = c.fitted(430.0);
        assert!(!narrow.shown(Col::Size) && narrow.shown(Col::Modified), "Size agora está mais à direita e sai antes");
        c.save(Some(&f)).unwrap();
        let loaded = Columns::load(Some(&f));
        assert_eq!(loaded.order(), c.order());
    }
}
