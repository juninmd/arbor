//! Descoberta nativa de aplicativos para "Abrir com…": lê arquivos `.desktop` no Linux e pacotes
//! `.app` no macOS (sempre fora da thread da interface).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    /// Executável (ou nome do `.app` no macOS), passado sem shell para `launch::open_with`.
    pub exec: String,
    pub mime_match: bool,
}

/// Faz o parse de um arquivo `.desktop` do freedesktop.
pub fn parse_desktop(content: &str, wanted_mime: Option<&str>) -> Option<AppEntry> {
    let mut in_entry = false;
    let mut name: Option<&str> = None;
    let mut exec: Option<&str> = None;
    let mut mimes: Option<&str> = None;
    let mut no_display = false;
    let mut hidden = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            name.get_or_insert(v.trim());
        } else if let Some(v) = line.strip_prefix("Exec=") {
            exec.get_or_insert(v.trim());
        } else if let Some(v) = line.strip_prefix("MimeType=") {
            mimes.get_or_insert(v.trim());
        } else if line == "NoDisplay=true" || line == "Type=Link" || line == "Type=Directory" {
            no_display = true;
        } else if line == "Hidden=true" {
            hidden = true;
        }
    }
    if no_display || hidden {
        return None;
    }
    let name = name.filter(|s| !s.is_empty())?;
    let program = clean_exec(exec?)?;
    let mime_match = wanted_mime.is_some_and(|w| mimes.is_some_and(|list| list.split(';').any(|m| m.trim() == w)));
    Some(AppEntry { name: name.to_string(), exec: program, mime_match })
}

/// Extrai o executável de `Exec=` removendo códigos de campo (`%f`, `%U`, etc.) e aspas.
fn clean_exec(raw: &str) -> Option<String> {
    let first = raw.split_whitespace().next()?;
    let stripped = first.trim_matches('"').trim_matches('\'');
    if stripped.is_empty() || stripped.starts_with('%') || stripped == "env" {
        return None;
    }
    Some(stripped.to_string())
}

/// MIME aproximado por extensão (para ranquear apps sem precisar invocar subprocesso).
pub fn guess_mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    Some(match ext.as_str() {
        "txt" | "log" | "md" | "markdown" | "rs" | "py" | "js" | "ts" | "toml" | "yaml" | "yml" | "json" | "xml" | "html" | "css" => {
            "text/plain"
        }
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "mp3" | "wav" | "flac" | "ogg" => "audio/mpeg",
        "mp4" | "mkv" | "webm" | "mov" => "video/mp4",
        "zip" => "application/zip",
        _ => return None,
    })
}

/// Lista aplicativos instalados compatíveis com `file` (sempre chamado em `spawn_blocking`).
pub fn discover(file: &Path) -> Vec<AppEntry> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        discover_linux(file)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = file;
        discover_macos()
    }
    #[cfg(windows)]
    {
        let _ = file;
        vec![]
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn discover_linux(file: &Path) -> Vec<AppEntry> {
    let mime = guess_mime(file);
    let mut dirs = Vec::new();
    if let Some(home) = dirs::data_local_dir() {
        dirs.push(home.join("applications"));
    }
    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for item in rd.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            if let Some(app) = parse_desktop(&text, mime) {
                if seen.insert(app.name.to_lowercase()) {
                    out.push(app);
                }
            }
        }
    }
    out.sort_by(|a, b| b.mime_match.cmp(&a.mime_match).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out.truncate(60);
    out
}

#[cfg(target_os = "macos")]
fn discover_macos() -> Vec<AppEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in ["/Applications", "/System/Applications"] {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for item in rd.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("app") {
                continue;
            }
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            if seen.insert(stem.to_lowercase()) {
                out.push(AppEntry { exec: stem.clone(), name: stem, mime_match: false });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.truncate(60);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_desktop_entry_and_matches_mime() {
        let raw = "\
[Desktop Entry]
Type=Application
Name=Visual Studio Code
Exec=\"/usr/bin/code\" --new-window %F
MimeType=text/plain;inode/directory;
";
        let app = parse_desktop(raw, Some("text/plain")).expect("app válido");
        assert_eq!(app.name, "Visual Studio Code");
        assert_eq!(app.exec, "/usr/bin/code");
        assert!(app.mime_match);
    }

    #[test]
    fn ignores_hidden_and_nodisplay_entries() {
        let raw = "\
[Desktop Entry]
Type=Application
Name=Hidden Tool
Exec=hidden %u
NoDisplay=true
";
        assert!(parse_desktop(raw, None).is_none());
    }

    #[test]
    fn guesses_common_mimes() {
        assert_eq!(guess_mime(Path::new("main.rs")), Some("text/plain"));
        assert_eq!(guess_mime(Path::new("photo.PNG")), Some("image/png"));
        assert_eq!(guess_mime(Path::new("doc.pdf")), Some("application/pdf"));
        assert_eq!(guess_mime(Path::new("noext")), None);
    }
}
