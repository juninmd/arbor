//! Buscas salvas ("pastas inteligentes"): a consulta e a pasta de partida ficam na barra lateral e um clique
//! refaz a busca. Só a consulta é gravada (`~/.config/arbor/searches`), nada é escrito nos arquivos; uma linha por
//! busca: `nome<TAB>consulta<TAB>pasta`, com `\`, tab e quebra de linha escapados.

use arbor_core::search::CONTENT;
use std::path::{Path, PathBuf};

/// Limite de buscas guardadas: a barra lateral não é lugar para centenas.
pub const MAX: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    /// A consulta como a aba de busca a guarda (com o prefixo de conteúdo ou de computador, se houver).
    pub query: String,
    pub root: PathBuf,
}

pub fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("arbor").join("searches"))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

/// Nome mostrado na barra lateral: a consulta sem o prefixo técnico, com um marcador do tipo.
pub fn default_name(query: &str) -> String {
    if let Some(text) = query.strip_prefix(CONTENT) {
        format!("@ {text}")
    } else if let Some(q) = crate::global_search::query_of(query) {
        format!("?? {q}")
    } else {
        query.trim().to_string()
    }
}

pub fn encode(list: &[Saved]) -> String {
    list.iter().map(|s| format!("{}\t{}\t{}\n", esc(&s.name), esc(&s.query), esc(&s.root.to_string_lossy()))).collect()
}

pub fn decode(text: &str) -> Vec<Saved> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let (name, query, root) = (unesc(f.next()?), unesc(f.next()?), unesc(f.next()?));
            (f.next().is_none() && !query.trim().is_empty() && !name.trim().is_empty()).then(|| Saved {
                name,
                query,
                root: PathBuf::from(root),
            })
        })
        .take(MAX)
        .collect()
}

pub fn load(file: Option<&Path>) -> Vec<Saved> {
    file.and_then(|f| std::fs::read_to_string(f).ok()).map(|t| decode(&t)).unwrap_or_default()
}

pub fn save(file: Option<&Path>, list: &[Saved]) -> Result<(), String> {
    let Some(f) = file else { return Ok(()) };
    if let Some(dir) = f.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(f, encode(list)).map_err(|e| e.to_string())
}

/// Acrescenta a busca; `false` se a mesma consulta, na mesma pasta, já estava salva ou a lista está cheia.
pub fn add(list: &mut Vec<Saved>, new: Saved) -> bool {
    if list.len() >= MAX || list.iter().any(|s| s.query == new.query && s.root == new.root) {
        return false;
    }
    list.push(new);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(name: &str, query: &str, root: &str) -> Saved {
        Saved { name: name.into(), query: query.into(), root: PathBuf::from(root) }
    }

    #[test]
    fn grava_e_le_de_volta_com_caracteres_chatos() {
        let list = vec![s("*.log", "*.log", "/home/a"), s("com\ttab", "a\\b\nc", "/x y")];
        assert_eq!(decode(&encode(&list)), list);
    }

    #[test]
    fn linhas_quebradas_ficam_de_fora() {
        let text = "sem tabs\nnome\tconsulta\n\t\t/x\nok\tq\t/r\nok\tq\t/r\textra\n";
        assert_eq!(decode(text), vec![s("ok", "q", "/r")]);
    }

    #[test]
    fn nao_repete_a_mesma_consulta_na_mesma_pasta() {
        let mut l = vec![];
        assert!(add(&mut l, s("a", "*.log", "/p")));
        assert!(!add(&mut l, s("outro nome", "*.log", "/p")));
        assert!(add(&mut l, s("a", "*.log", "/q")));
        assert_eq!(l.len(), 2);
    }

    #[test]
    fn o_limite_vale() {
        let mut l: Vec<Saved> = (0..MAX).map(|i| s("n", &format!("q{i}"), "/")).collect();
        assert!(!add(&mut l, s("n", "novo", "/")));
        assert_eq!(decode(&encode(&l)).len(), MAX);
    }

    #[test]
    fn nome_padrao_mostra_o_tipo_da_busca() {
        assert_eq!(default_name("  *.log "), "*.log");
        assert_eq!(default_name(&format!("{CONTENT}erro")), "@ erro");
        assert_eq!(default_name(&format!("{}relatório", crate::global_search::PREFIX)), "?? relatório");
    }
}
