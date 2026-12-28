//! Textos que o núcleo escreve e a interface mostra: nascem em português e passam pelo tradutor que o app registra.
//! Sem tradutor (testes, `arbor-bench`), saem como estão.

use std::fmt::Display;
use std::sync::OnceLock;

type Translator = for<'a> fn(&'a str) -> &'a str;

static TRANSLATOR: OnceLock<Translator> = OnceLock::new();

/// Registra o tradutor; só o primeiro vale. Ele é consultado a cada texto, então trocar de idioma vale na hora.
pub fn set_translator(t: Translator) {
    let _ = TRANSLATOR.set(t);
}

/// Texto fixo no idioma atual.
pub fn t(pt: &str) -> &str {
    TRANSLATOR.get().map_or(pt, |tr| tr(pt))
}

/// Frase com lacunas `{}` no idioma atual, preenchidas na ordem.
pub fn f(pt: &str, args: &[&dyn Display]) -> String {
    fill(t(pt), args)
}

/// Troca cada `{}` por um argumento. O valor entra como veio: um arquivo chamado `{}` não vira lacuna.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut args = args.iter();
    for part in parts {
        match args.next() {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preenche_na_ordem_e_nao_relê_o_que_veio_do_usuario() {
        assert_eq!(fill("Copiando {} para {}", &[&"{}", &"b"]), "Copiando {} para b");
        assert_eq!(fill("{name} e {n:3}: {}", &[&2]), "{name} e {n:3}: 2");
        assert_eq!(fill("sem lacuna", &[]), "sem lacuna");
        assert_eq!(fill("{} de {}", &[&1]), "1 de {}");
    }
}
