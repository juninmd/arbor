//! Prefixos na barra de endereço (Ctrl+L), no estilo da paleta: `>` comando, `?` busca, `??` busca no computador,
//! `@` texto dentro dos arquivos, `+` novo arquivo ou pasta.
//!
//! Só valem quando o texto não é um lugar que existe (o chamador confere antes): `@x` ou `+x` podem ser nomes
//! de pasta de verdade, e `>` e `?` são caracteres que o Windows nem aceita em nomes.

use crate::i18n::tr;

/// Resumo dos prefixos, mostrado no título da caixa "Ir para".
pub const HELP: &str = "> comando · ? buscar · ?? computador · @ texto · + novo";

#[derive(Debug, PartialEq, Eq)]
pub enum Verb {
    /// Executa o melhor comando da paleta para o texto.
    Command(String),
    /// Busca por nome nesta pasta e subpastas.
    Search(String),
    /// Busca por nome no computador todo (índice de nomes).
    Everywhere(String),
    /// Busca texto dentro dos arquivos desta pasta e subpastas.
    Content(String),
    NewFile(String),
    /// `+nome/` cria pasta.
    NewFolder(String),
}

pub fn parse(text: &str) -> Option<Verb> {
    let t = text.trim();
    let (head, rest) = match t.chars().next()? {
        '>' => ('>', &t[1..]),
        '?' if t.starts_with("??") => ('E', &t[2..]),
        '?' => ('?', &t[1..]),
        '@' => ('@', &t[1..]),
        '+' => ('+', &t[1..]),
        _ => return None,
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let rest = rest.to_string();
    Some(match head {
        '>' => Verb::Command(rest),
        '?' => Verb::Search(rest),
        'E' => Verb::Everywhere(rest),
        '@' => Verb::Content(rest),
        _ => match rest.strip_suffix(['/', '\\']) {
            Some(name) if !name.trim().is_empty() => Verb::NewFolder(name.trim().to_string()),
            Some(_) => return None,
            None => Verb::NewFile(rest),
        },
    })
}

/// Linha de ajuda enquanto digita: o que o Enter vai fazer. `command` é o rótulo do melhor comando, se houver.
pub fn hint(text: &str, command: Option<&str>) -> Option<String> {
    let fill = |pt: &'static str, arg: &str| tr(pt).replace("{}", arg);
    Some(match parse(text)? {
        Verb::Command(_) => match command {
            Some(label) => fill("Enter executa: {}", label),
            None => tr("Nenhum comando com esse nome").to_string(),
        },
        Verb::Search(q) => fill("Enter busca \"{}\" nesta pasta e subpastas", &q),
        Verb::Everywhere(q) => fill("Enter busca \"{}\" no computador", &q),
        Verb::Content(q) => fill("Enter procura o texto \"{}\" nos arquivos desta pasta", &q),
        Verb::NewFile(n) => fill("Enter cria o arquivo \"{}\" (termine com / para criar pasta)", &n),
        Verb::NewFolder(n) => fill("Enter cria a pasta \"{}\"", &n),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_prefixo_vira_um_verbo() {
        assert_eq!(parse(">terminal"), Some(Verb::Command("terminal".into())));
        assert_eq!(parse("  > tema escuro "), Some(Verb::Command("tema escuro".into())));
        assert_eq!(parse("?relatório"), Some(Verb::Search("relatório".into())));
        assert_eq!(parse("??relatório"), Some(Verb::Everywhere("relatório".into())));
        assert_eq!(parse("@TODO"), Some(Verb::Content("TODO".into())));
        assert_eq!(parse("+notas.txt"), Some(Verb::NewFile("notas.txt".into())));
        assert_eq!(parse("+fotos/"), Some(Verb::NewFolder("fotos".into())));
        assert_eq!(parse("+fotos\\"), Some(Verb::NewFolder("fotos".into())));
    }

    #[test]
    fn sem_prefixo_ou_sem_argumento_nao_e_verbo() {
        for t in ["", "   ", "/home/x", "C:\\x", "~", "code .", ">", "?", "??", "@", "+", "+/", "> "] {
            assert_eq!(parse(t), None, "{t:?}");
        }
    }

    #[test]
    fn caracteres_multibyte_depois_do_prefixo_nao_quebram() {
        assert_eq!(parse("?ação"), Some(Verb::Search("ação".into())));
        assert_eq!(parse("+日本語/"), Some(Verb::NewFolder("日本語".into())));
    }

    #[test]
    fn dica_diz_o_que_o_enter_faz() {
        assert_eq!(hint(">term", Some("Abrir terminal aqui")).as_deref(), Some("Enter executa: Abrir terminal aqui"));
        assert_eq!(hint(">zzz", None).as_deref(), Some("Nenhum comando com esse nome"));
        assert!(hint("+a/", None).unwrap().contains("pasta"));
        assert_eq!(hint("/tmp", None), None);
    }
}
