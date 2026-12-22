//! Comandos na barra de endereço (Ctrl+L): `code .`, `wt`, `cmd`... + Enter, como no Explorer.
//!
//! O texto é lido primeiro como um lugar (caminho, `~`); só quando não existe esse lugar a primeira palavra vira
//! programa, procurado no PATH pelo nome e iniciado na pasta aberta. Nada é iniciado a partir de uma sugestão, não
//! passa por shell (os argumentos vão separados) e só nomes simples valem: `./x` e `/bin/x` são caminhos, não comandos.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// Separa por espaços; aspas duplas agrupam (`code "minha pasta"`).
pub fn split_args(text: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

fn is_bare_name(word: &str) -> bool {
    !word.is_empty() && !word.contains(['/', '\\', ':']) && !word.starts_with('.') && !word.starts_with('~')
}

fn is_runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// O programa `name` nas pastas de `path_var` (no Windows, também com as extensões de `exts`).
pub fn find_program(name: &str, path_var: &std::ffi::OsStr, exts: &[&str]) -> Option<PathBuf> {
    std::env::split_paths(path_var).find_map(|dir| {
        std::iter::once(String::new())
            .chain(exts.iter().map(|e| e.to_string()))
            .map(|e| dir.join(format!("{name}{e}")))
            .find(|p| is_runnable(p))
    })
}

/// Extensões que o Windows executa sem que se digitem (`code` é `code.cmd`).
pub fn exts() -> Vec<&'static str> {
    if cfg!(windows) {
        vec![".exe", ".cmd", ".bat", ".com"]
    } else {
        vec![]
    }
}

pub fn parse(text: &str, path_var: &std::ffi::OsStr) -> Option<Launch> {
    let words = split_args(text.trim());
    let (first, rest) = words.split_first()?;
    if !is_bare_name(first) {
        return None;
    }
    let program = find_program(first, path_var, &exts())?;
    Some(Launch { program, args: rest.to_vec() })
}

/// Inicia o comando digitado em `dir`, se a primeira palavra for um programa do PATH.
pub fn start(text: &str, dir: &Path) -> Option<Result<(), String>> {
    let launch = parse(text, &std::env::var_os("PATH")?)?;
    Some(
        Command::new(&launch.program)
            .args(&launch.args)
            .current_dir(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("{}: {e}", launch.program.display())),
    )
}

/// Ligado por padrão; `address_commands=false` em `settings` desliga.
pub fn enabled() -> bool {
    crate::session::setting("address_commands").as_deref() != Some("false")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspas_agrupam_argumentos() {
        assert_eq!(split_args(r#"code "minha pasta" -n"#), ["code", "minha pasta", "-n"]);
        assert_eq!(split_args("  a   b "), ["a", "b"]);
        assert_eq!(split_args(r#"x """#), ["x", ""]);
        assert!(split_args("   ").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn so_programa_do_path_com_nome_simples() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("meuprog");
        std::fs::write(&exe, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(d.path().join("semexec"), "x").unwrap();
        let path = std::env::join_paths([d.path()]).unwrap();
        assert_eq!(parse("meuprog -a b", &path), Some(Launch { program: exe, args: vec!["-a".into(), "b".into()] }));
        assert_eq!(parse("semexec", &path), None, "sem permissão de execução não é programa");
        assert_eq!(parse("naoexiste", &path), None);
        assert_eq!(parse("./meuprog", &path), None, "caminho não é comando");
        assert_eq!(parse(&format!("{}/meuprog", d.path().display()), &path), None);
        assert_eq!(parse("", &path), None);
    }
}
