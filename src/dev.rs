//! Atalhos para quem programa: formas de copiar um caminho e "Abrir no editor".

use crate::commands::Cmd;
use std::path::{Path, PathBuf};

/// Editores com janela própria, na ordem de preferência. `editor = programa` em settings vem antes.
const EDITORS: [&str; 5] = ["code", "cursor", "codium", "zed", "subl"];

/// O texto que cada "Copiar…" põe na área de transferência, um item por linha. `root` é a raiz do repositório.
pub fn clip_text(cmd: Cmd, paths: &[PathBuf], root: Option<&Path>) -> String {
    let one = |p: &PathBuf| -> String {
        let full = p.to_string_lossy();
        let name = |s: Option<&std::ffi::OsStr>| s.map_or_else(|| full.to_string(), |n| n.to_string_lossy().into_owned());
        match cmd {
            Cmd::CopyQuoted => format!("\"{full}\""),
            Cmd::CopyName => name(p.file_name()),
            Cmd::CopyStem => name(p.file_stem()),
            Cmd::CopyDir => p.parent().map_or_else(|| full.to_string(), |d| d.to_string_lossy().into_owned()),
            // barras normais, como o git e os arquivos de configuração esperam
            Cmd::CopyRelative => match root.and_then(|r| p.strip_prefix(r).ok()) {
                Some(rest) if rest.as_os_str().is_empty() => ".".into(),
                Some(rest) => rest.to_string_lossy().replace('\\', "/"),
                None => full.to_string(),
            },
            Cmd::CopyUrl => file_url(&full),
            _ => full.to_string(),
        }
    };
    paths.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// Caminho absoluto como URL `file://`, com os caracteres reservados escapados.
fn file_url(path: &str) -> String {
    let path = if cfg!(windows) { path.replace('\\', "/") } else { path.to_string() };
    // `\\servidor\pasta` já traz o servidor; `C:/…` precisa da terceira barra
    let (prefix, rest) = match path.strip_prefix("//") {
        Some(rest) => ("file://", rest),
        None if path.starts_with('/') => ("file://", path.as_str()),
        None => ("file:///", path.as_str()),
    };
    let mut url = prefix.to_string();
    for b in rest.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'.' | b'_' | b'~' => url.push(b as char),
            _ => url.push_str(&format!("%{b:02X}")),
        }
    }
    url
}

/// Abre os caminhos no editor. Procura no PATH, então chame fora da thread da interface.
pub fn open_in_editor(paths: Vec<PathBuf>) -> Result<(), String> {
    let custom = crate::session::setting("editor").filter(|s| !s.is_empty());
    let exe = match &custom {
        Some(c) => Some(crate::diff::in_path(c).unwrap_or_else(|| PathBuf::from(c))),
        None => EDITORS.iter().find_map(|name| crate::diff::in_path(name)),
    };
    let exe = exe.ok_or("nenhum editor encontrado (instale o VS Code, Cursor, Zed ou Sublime, ou defina editor = programa em settings)")?;
    crate::proc::background(&exe).args(paths).spawn().map(drop).map_err(|e| format!("{}: {e}", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_forma_de_copiar() {
        let root = Path::new("/repo");
        let p = [root.join("src").join("meu arquivo.tar.gz")];
        let text = |cmd| clip_text(cmd, &p, Some(root));
        assert_eq!(text(Cmd::CopyName), "meu arquivo.tar.gz");
        assert_eq!(text(Cmd::CopyStem), "meu arquivo.tar");
        assert_eq!(text(Cmd::CopyRelative), "src/meu arquivo.tar.gz");
        assert_eq!(text(Cmd::CopyQuoted), format!("\"{}\"", p[0].display()));
        assert_eq!(text(Cmd::CopyDir), root.join("src").display().to_string());
        assert_eq!(clip_text(Cmd::CopyRelative, &[root.to_path_buf()], Some(root)), ".");
    }

    #[test]
    fn url_de_arquivo_escapa_o_que_precisa() {
        assert_eq!(file_url("/a/b c#.txt"), "file:///a/b%20c%23.txt");
        assert_eq!(file_url("/ç"), "file:///%C3%A7");
        if cfg!(windows) {
            assert_eq!(file_url(r"C:\a b"), "file:///C:/a%20b");
            assert_eq!(file_url(r"\\srv\pasta"), "file://srv/pasta");
        }
    }
}
