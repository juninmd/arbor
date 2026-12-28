//! Regras para o nome que o usuário digita (nova pasta, novo arquivo, renomear), conferidas antes de tocar no disco.

/// Aceita `name` como nome de um único item na pasta, ou diz por que não.
pub fn check(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(crate::msg::t("O nome não pode ficar vazio").into());
    }
    if name == "." || name == ".." {
        return Err(crate::msg::f("\"{}\" não pode ser usado como nome", &[&name]));
    }
    if name.contains(['/', '\\']) {
        return Err(crate::msg::t("O nome não pode ter barras").into());
    }
    if cfg!(windows) {
        check_windows(name)?;
    }
    Ok(())
}

/// O que o Windows recusa ou, pior, aceita com outro sentido: `a:b` cria um fluxo escondido em `a`, `NUL` engole o
/// conteúdo e o ponto ou espaço no fim some.
fn check_windows(name: &str) -> Result<(), String> {
    if name.contains(['<', '>', ':', '"', '|', '?', '*']) || name.chars().any(|c| c < ' ') {
        return Err(crate::msg::t("O Windows não aceita < > : \" | ? * em nomes").into());
    }
    if name.ends_with(['.', ' ']) {
        return Err(crate::msg::t("O Windows não aceita nome terminado em ponto ou espaço").into());
    }
    if is_device(name) {
        return Err(crate::msg::f("\"{}\" é um nome reservado do Windows", &[&name]));
    }
    Ok(())
}

/// `CON`, `NUL`, `COM1`..., também com extensão (`nul.txt`).
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    port.is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_never_leaves_the_folder() {
        for bad in ["", ".", "..", "../fora", "/tmp/x", "a/b", "a\\b"] {
            assert!(check(bad).is_err(), "{bad:?}");
        }
        for good in ["a", ".env", "ação & café.txt", "...", "日本"] {
            assert_eq!(check(good).is_ok(), !cfg!(windows) || good != "...", "{good:?}");
        }
    }

    #[test]
    fn windows_refuses_streams_devices_and_vanishing_endings() {
        for bad in ["C:x", "a:b", "o que?", "NUL", "nul.txt", "Com1", "LPT9.log", "fim.", "fim ", "a\tb"] {
            assert!(check_windows(bad).is_err(), "{bad:?}");
        }
        for good in ["console.log", "COM10", "comum", "nulo.txt", ".gitignore", "a.b.c"] {
            assert!(check_windows(good).is_ok(), "{good:?}");
        }
    }
}
