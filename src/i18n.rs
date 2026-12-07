//! Idiomas da interface: português (texto-fonte no código), inglês e espanhol. A chave de cada tradução é o próprio
//! texto em português, então `tr("Copiar")` devolve o texto do idioma atual e, se faltar tradução, o português.
//! Os testes garantem catálogos com as mesmas chaves e que todo comando e todo `tr("…")` do código está traduzido.

mod en;
mod es;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

pub const SETTING: &str = "lang";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Pt,
    En,
    Es,
}

impl Lang {
    fn code(self) -> &'static str {
        match self {
            Lang::Pt => "pt",
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::Pt => "Português",
            Lang::En => "English",
            Lang::Es => "Español",
        }
    }

    fn from_code(code: &str) -> Option<Lang> {
        [Lang::Pt, Lang::En, Lang::Es].into_iter().find(|l| l.code() == code)
    }

    fn next(self) -> Lang {
        match self {
            Lang::Pt => Lang::En,
            Lang::En => Lang::Es,
            Lang::Es => Lang::Pt,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::En,
        2 => Lang::Es,
        _ => Lang::Pt,
    }
}

fn set(l: Lang) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

/// Idioma pelo valor de LANG/LC_ALL: `pt…` e vazio/C/POSIX ficam em português (como sempre foi), `es…` em
/// espanhol, qualquer outro em inglês.
pub fn detect(env: &str) -> Lang {
    let lang = env.trim().to_ascii_lowercase();
    match lang.as_str() {
        "" | "c" | "posix" => Lang::Pt,
        l if l.starts_with("pt") => Lang::Pt,
        l if l.starts_with("es") => Lang::Es,
        _ => Lang::En,
    }
}

/// Idioma escolhido (configuração `lang`), senão o do sistema.
pub fn init() {
    let saved = crate::session::setting(SETTING).and_then(|c| Lang::from_code(&c));
    let env = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    set(saved.unwrap_or_else(|| detect(&env)));
}

/// Troca para o próximo idioma e guarda a escolha.
pub fn cycle() -> Result<Lang, String> {
    let next = current().next();
    set(next);
    crate::session::set_setting(SETTING, next.code()).map(|()| next)
}

/// Aplica o idioma de um código (`pt`, `en`, `es`) sem gravar: a janela de Configurações grava por conta própria.
pub fn apply(code: &str) {
    if let Some(l) = Lang::from_code(code) {
        set(l);
    }
}

type Catalog = HashMap<&'static str, &'static str>;

static EN: LazyLock<Catalog> = LazyLock::new(|| en::TABLE.iter().copied().collect());
static ES: LazyLock<Catalog> = LazyLock::new(|| es::TABLE.iter().copied().collect());

/// Texto no idioma atual; sem tradução, o próprio português.
pub fn tr(pt: &str) -> &str {
    let catalog = match current() {
        Lang::Pt => return pt,
        Lang::En => &*EN,
        Lang::Es => &*ES,
    };
    catalog.get(pt).copied().unwrap_or(pt)
}

#[cfg(test)]
pub fn translated(pt: &str) -> bool {
    EN.contains_key(pt) && ES.contains_key(pt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn keys(t: &[(&'static str, &'static str)]) -> Vec<&'static str> {
        t.iter().map(|(k, _)| *k).collect()
    }

    #[test]
    fn catalogos_tem_as_mesmas_chaves_sem_repeticao_nem_vazio() {
        let (en, es) = (keys(en::TABLE), keys(es::TABLE));
        assert_eq!(en.iter().collect::<HashSet<_>>().len(), en.len(), "chave repetida no inglês");
        assert_eq!(es.iter().collect::<HashSet<_>>().len(), es.len(), "chave repetida no espanhol");
        let (a, b): (HashSet<&str>, HashSet<&str>) = (en.iter().copied().collect(), es.iter().copied().collect());
        let diff: Vec<&str> = a.symmetric_difference(&b).copied().collect();
        assert!(diff.is_empty(), "chave só num dos catálogos: {diff:?}");
        for (k, v) in en::TABLE.iter().chain(es::TABLE) {
            assert!(!v.trim().is_empty(), "tradução vazia de {k:?}");
            assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "marcadores {{}} diferentes em {k:?}");
        }
        assert!(en::TABLE.iter().all(|(k, v)| k != v), "texto em inglês igual ao português: falta traduzir");
    }

    #[test]
    fn todo_comando_esta_traduzido() {
        let all: HashSet<&str> = keys(en::TABLE).into_iter().collect();
        let missing: Vec<&str> = crate::commands::ALL.iter().map(|c| c.pt_label()).filter(|l| !all.contains(l)).collect();
        assert!(missing.is_empty(), "comandos sem tradução: {missing:?}");
    }

    /// Conteúdo de um literal de string que começa em `rest` (logo após a aspa de abertura), sem os escapes.
    fn literal(rest: &str) -> String {
        let (mut out, mut chars) = (String::new(), rest.chars());
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some(e) => out.push(e),
                    None => break,
                },
                c => out.push(c),
            }
        }
        out
    }

    #[test]
    fn todo_tr_do_codigo_esta_no_catalogo() {
        let known: HashSet<&str> = keys(en::TABLE).into_iter().collect();
        let mut missing = vec![];
        let mut stack = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for (i, _) in text.match_indices("tr(\"") {
                        let ident = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
                        if !ident {
                            let key = literal(&text[i + 4..]);
                            if !known.contains(key.as_str()) {
                                missing.push(format!("{}: {key:?}", p.display()));
                            }
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "tr() sem tradução: {missing:#?}");
    }

    #[test]
    fn detecta_pelo_ambiente_e_troca_em_ciclo() {
        assert_eq!(detect("pt_BR.UTF-8"), Lang::Pt);
        assert_eq!(detect("es_MX.UTF-8"), Lang::Es);
        assert_eq!(detect("en_US.UTF-8"), Lang::En);
        assert_eq!(detect("de_DE"), Lang::En);
        assert_eq!((detect(""), detect("C"), detect("POSIX")), (Lang::Pt, Lang::Pt, Lang::Pt));
        assert_eq!(Lang::Pt.next().next().next(), Lang::Pt);
    }

    #[test]
    fn tr_cai_no_portugues_quando_nao_ha_traducao() {
        assert_eq!(tr("texto que ninguém traduziu"), "texto que ninguém traduziu");
        assert_eq!(en::TABLE.iter().find(|(k, _)| *k == "Copiar").map(|p| p.1), Some("Copy"));
    }
}
