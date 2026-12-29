//! Idiomas da interface: português (texto-fonte no código), inglês, espanhol, francês, alemão, italiano, russo,
//! chinês simplificado, japonês e coreano. A chave de cada tradução é o próprio texto em português, então
//! `tr("Copiar")` devolve o texto do idioma atual e, se faltar tradução, o português.
//! Os testes garantem catálogos com as mesmas chaves e que todo comando e todo `tr("…")` do código está traduzido.

mod de;
mod en;
mod es;
mod fr;
mod it;
mod ja;
mod ko;
mod ru;
mod zh;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

pub const SETTING: &str = "lang";
/// Valor da configuração que segue o idioma do sistema.
pub const AUTO: &str = "auto";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Pt,
    En,
    Es,
    Fr,
    De,
    It,
    Ru,
    Zh,
    Ja,
    Ko,
}

pub const ALL: [Lang; 10] = [Lang::Pt, Lang::En, Lang::Es, Lang::Fr, Lang::De, Lang::It, Lang::Ru, Lang::Zh, Lang::Ja, Lang::Ko];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Pt => "pt",
            Lang::En => "en",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::It => "it",
            Lang::Ru => "ru",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
        }
    }

    /// Nome na própria língua.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Pt => "Português",
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::It => "Italiano",
            Lang::Ru => "Русский",
            Lang::Zh => "简体中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
        }
    }

    fn from_code(code: &str) -> Option<Lang> {
        ALL.into_iter().find(|l| l.code() == code)
    }

    fn next(self) -> Lang {
        ALL[(self as usize + 1) % ALL.len()]
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    ALL[(CURRENT.load(Ordering::Relaxed) as usize).min(ALL.len() - 1)]
}

fn set(l: Lang) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

/// Idioma pelo valor de LANG/LC_ALL: `pt…` e vazio/C/POSIX ficam em português (como sempre foi), os demais
/// idiomas com catálogo pelo prefixo (`zh_TW` também cai no chinês simplificado) e qualquer outro em inglês.
pub fn detect(env: &str) -> Lang {
    let lang = env.trim().to_ascii_lowercase();
    if matches!(lang.as_str(), "" | "c" | "posix") {
        return Lang::Pt;
    }
    ALL.into_iter().find(|l| *l != Lang::En && lang.starts_with(l.code())).unwrap_or(Lang::En)
}

fn system() -> Lang {
    // Os testes conferem os textos em português: o idioma da máquina (no GitHub, `C.UTF-8` vira inglês) não pode entrar.
    if cfg!(test) {
        return Lang::Pt;
    }
    let env = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    detect(&env)
}

/// Idioma escolhido (configuração `lang`); sem escolha ou em `auto`, o do sistema.
pub fn init() {
    arbor_core::msg::set_translator(tr);
    apply(&crate::session::setting(SETTING).unwrap_or_default());
}

/// Troca para o próximo idioma e guarda a escolha.
pub fn cycle() -> Result<Lang, String> {
    let next = current().next();
    set(next);
    crate::session::set_setting(SETTING, next.code()).map(|()| next)
}

/// Aplica o idioma de um código (`pt`, `en`, `zh`…) ou `auto` (o do sistema) sem gravar: a janela de Configurações
/// grava por conta própria.
pub fn apply(code: &str) {
    set(Lang::from_code(code).unwrap_or_else(system));
}

type Catalog = HashMap<&'static str, &'static str>;
type Table = &'static [(&'static str, &'static str)];

fn table(l: Lang) -> Option<Table> {
    Some(match l {
        Lang::Pt => return None,
        Lang::En => en::TABLE,
        Lang::Es => es::TABLE,
        Lang::Fr => fr::TABLE,
        Lang::De => de::TABLE,
        Lang::It => it::TABLE,
        Lang::Ru => ru::TABLE,
        Lang::Zh => zh::TABLE,
        Lang::Ja => ja::TABLE,
        Lang::Ko => ko::TABLE,
    })
}

static CATALOGS: LazyLock<Vec<Option<Catalog>>> =
    LazyLock::new(|| ALL.iter().map(|l| table(*l).map(|t| t.iter().copied().collect())).collect());

/// Texto no idioma atual; sem tradução, o próprio português.
pub fn tr(pt: &str) -> &str {
    match &CATALOGS[current() as usize] {
        Some(catalog) => catalog.get(pt).copied().unwrap_or(pt),
        None => pt,
    }
}

/// Frase com lacunas `{}` no idioma atual: `trf("Não abriu {}: {}", &[&nome, &erro])`.
pub fn trf(pt: &str, args: &[&dyn std::fmt::Display]) -> String {
    arbor_core::msg::fill(tr(pt), args)
}

/// "1 item" ou "1.234 itens" no idioma atual.
pub fn items(n: usize) -> String {
    count(n, "1 item", "{} itens")
}

/// A frase do singular ou, com o número na lacuna, a do plural.
pub fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        tr(one).to_string()
    } else {
        trf(many, &[&arbor_core::human_count(n)])
    }
}

#[cfg(test)]
pub fn translated(pt: &str) -> bool {
    CATALOGS.iter().flatten().all(|c| c.contains_key(pt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs;
    use std::collections::HashSet;

    fn keys(t: &[(&'static str, &'static str)]) -> Vec<&'static str> {
        t.iter().map(|(k, _)| *k).collect()
    }

    fn tables() -> Vec<(Lang, Table)> {
        ALL.into_iter().filter_map(|l| table(l).map(|t| (l, t))).collect()
    }

    #[test]
    fn catalogos_tem_as_mesmas_chaves_sem_repeticao_nem_vazio() {
        let reference: HashSet<&str> = keys(en::TABLE).into_iter().collect();
        assert_eq!(reference.len(), en::TABLE.len(), "chave repetida no inglês");
        for (lang, t) in tables() {
            let own: HashSet<&str> = keys(t).into_iter().collect();
            assert_eq!(own.len(), t.len(), "chave repetida em {lang:?}");
            let diff: Vec<&&str> = own.symmetric_difference(&reference).collect();
            assert!(diff.is_empty(), "chave só num dos catálogos ({lang:?}): {diff:?}");
            for (k, v) in t {
                assert!(!v.trim().is_empty(), "tradução vazia de {k:?} em {lang:?}");
                assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "marcadores {{}} diferentes em {k:?} ({lang:?})");
                assert_eq!(k.matches('\n').count(), v.matches('\n').count(), "quebras de linha diferentes em {k:?} ({lang:?})");
            }
        }
        // "1 item" e "Total" são iguais nos dois idiomas
        assert!(
            en::TABLE.iter().all(|(k, v)| k != v || matches!(*k, "1 item" | "Total")),
            "texto em inglês igual ao português: falta traduzir"
        );
    }

    #[test]
    fn todo_idioma_tem_nome_e_codigo_unicos_e_o_ciclo_passa_por_todos() {
        let codes: HashSet<_> = ALL.iter().map(|l| l.code()).collect();
        assert_eq!(codes.len(), ALL.len());
        assert!(ALL.iter().all(|l| Lang::from_code(l.code()) == Some(*l) && !l.name().is_empty()));
        let mut l = Lang::Pt;
        for _ in 0..ALL.len() {
            l = l.next();
        }
        assert_eq!(l, Lang::Pt);
        assert!(crate::prefs::find(SETTING).is_some_and(|p| {
            let prefs::Kind::Choice { options, .. } = &p.kind else { return false };
            options.len() == ALL.len() + 1 && ALL.iter().all(|l| options.iter().any(|(v, _)| *v == l.code())) && options[0].0 == AUTO
        }));
    }

    #[test]
    fn todo_comando_esta_traduzido() {
        let all: HashSet<&str> = keys(en::TABLE).into_iter().collect();
        let missing: Vec<&str> = crate::commands::ALL.iter().map(|c| c.pt_label()).filter(|l| !all.contains(l)).collect();
        assert!(missing.is_empty(), "comandos sem tradução: {missing:?}");
    }

    /// Textos que nascem em português fora de um `tr("…")` e só são traduzidos na hora de mostrar.
    #[test]
    fn locais_grupos_e_temas_estao_traduzidos() {
        use arbor_core::group::{date_group, group_of, GroupBy};
        let mut shown = vec![crate::home::TITLE, crate::computer::TITLE, crate::trashbin::TITLE, crate::discovery::TITLE, "Sistema (/)"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        // "Downloads" é o nome da pasta em português e em inglês.
        shown.extend(crate::computer::places().into_iter().map(|(label, _)| label).filter(|l| l != "Downloads"));
        let today = arbor_core::group::today();
        let mut day = today;
        for _ in 0..800 {
            shown.push(date_group(day, today).label);
            day = day.pred_opt().unwrap();
        }
        for size in [0, 1, 1 << 15, 1 << 21, 1 << 28, 1 << 31, 1 << 33] {
            let e = arbor_core::Entry::synthetic("a.txt", false, size);
            shown.extend([GroupBy::Size, GroupBy::Modified].map(|by| group_of(&e, by, today).label));
        }
        shown.extend(
            [("a", true), ("a", false)].map(|(n, dir)| group_of(&arbor_core::Entry::synthetic(n, dir, 1), GroupBy::Kind, today).label),
        );
        shown.extend(crate::props::props(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).into_iter().map(|(k, _)| k));
        let missing: Vec<_> = shown.iter().filter(|s| !translated(s)).collect();
        assert!(missing.is_empty(), "sem tradução: {missing:?}");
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
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut stack = vec![root.join("src"), root.join("crates/arbor-core/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") && !p.ends_with("msg.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
                    // `notify` traduz sozinho o aviso fixo; os outros são as portas de entrada do catálogo.
                    for call in ["tr(", "trf(", "msg::t(", "msg::f(", "notify("] {
                        for (i, _) in text.match_indices(call) {
                            let ident = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
                            let Some(rest) = text[i + call.len()..].trim_start().strip_prefix('"').filter(|_| !ident) else { continue };
                            let key = literal(rest);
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

    /// Frases escolhidas por um `if` (singular ou plural), que a busca por literais acima não enxerga.
    #[test]
    fn frases_no_singular_e_no_plural_estao_no_catalogo() {
        let mut pairs = vec![
            ("{} excluído da Lixeira", "{} excluídos da Lixeira"),
            ("{} excluído permanentemente", "{} excluídos permanentemente"),
            ("1 item", "{} itens"),
            ("1 arquivo", "{} arquivos"),
            ("Copiar para {}", "Mover para {}"),
        ];
        pairs.extend([
            ("{} copiado", "{} copiados"),
            ("{} movido", "{} movidos"),
            ("{} recortado", "{} recortados"),
            ("{} restaurado", "{} restaurados"),
        ]);
        for (one, many) in pairs {
            assert!(translated(one) && translated(many), "{one:?} ou {many:?} sem tradução");
        }
    }

    /// O que o núcleo escreve sai no idioma do app, com nomes de arquivo intactos.
    #[test]
    fn frase_com_lacunas_e_traduzida_e_preserva_o_nome() {
        let of = |t: Table, k: &str| t.iter().find(|(pt, _)| *pt == k).map(|p| p.1).unwrap();
        let key = "Copiando {} para {}";
        assert_eq!(arbor_core::msg::fill(of(en::TABLE, key), &[&"Lixeira {}.txt", &"docs"]), "Copying Lixeira {}.txt to docs");
        assert_eq!(arbor_core::msg::fill(of(de::TABLE, key), &[&"a.txt", &"docs"]), "a.txt wird nach docs kopiert");
        assert_eq!((items(1), items(1234)), ("1 item".to_string(), "1.234 itens".to_string()));
    }

    #[test]
    fn detecta_pelo_ambiente() {
        assert_eq!(detect("pt_BR.UTF-8"), Lang::Pt);
        assert_eq!(detect("es_MX.UTF-8"), Lang::Es);
        assert_eq!(detect("en_US.UTF-8"), Lang::En);
        assert_eq!(detect("fr_CA.UTF-8"), Lang::Fr);
        assert_eq!(detect("de_DE"), Lang::De);
        assert_eq!(detect("it_IT.UTF-8"), Lang::It);
        assert_eq!(detect("ru_RU.UTF-8"), Lang::Ru);
        assert_eq!((detect("zh_CN.UTF-8"), detect("zh_TW.UTF-8")), (Lang::Zh, Lang::Zh));
        assert_eq!(detect("ja_JP.UTF-8"), Lang::Ja);
        assert_eq!(detect("ko_KR.UTF-8"), Lang::Ko);
        assert_eq!(detect("nl_NL"), Lang::En, "sem catálogo, inglês");
        assert_eq!((detect(""), detect("C"), detect("POSIX")), (Lang::Pt, Lang::Pt, Lang::Pt));
    }

    #[test]
    fn tr_cai_no_portugues_quando_nao_ha_traducao() {
        assert_eq!(tr("texto que ninguém traduziu"), "texto que ninguém traduziu");
        assert_eq!(en::TABLE.iter().find(|(k, _)| *k == "Copiar").map(|p| p.1), Some("Copy"));
    }
}
