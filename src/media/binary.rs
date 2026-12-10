//! Prévia de formatos binários que, sem isto, cairiam em hexadecimal: fontes, bancos SQLite, executáveis,
//! modelos 3D, torrents, plist binário e arquivos comprimidos sozinhos (`.gz`, `.bz2`, `.zst`, `.xz`).
//! Tudo é lido com teto de tamanho: um arquivo forjado não pode travar nem estourar a memória.

mod compressed;
mod font;
mod model;
mod program;
mod sqlite;
mod torrent;

use super::Preview;
use iced::widget::image::Handle;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Maior arquivo lido inteiro para a memória (fontes, modelos, torrents).
const WHOLE_MAX: u64 = 64 * 1024 * 1024;

fn lower_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn read_whole(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > max.min(WHOLE_MAX) {
        return None;
    }
    let mut out = Vec::new();
    file.take(max).read_to_end(&mut out).ok()?;
    Some(out)
}

fn head(path: &Path, len: u64) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    File::open(path).ok()?.take(len).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Imagem desenhada aqui (pixels RGBA) com os dados ao lado.
fn picture(width: u32, height: u32, rgba: Vec<u8>, info: Vec<(String, String)>) -> Preview {
    Preview::Image { handle: Handle::from_rgba(width, height, rgba), width, height, info }
}

fn row(key: &str, value: impl Into<String>) -> (String, String) {
    (key.to_string(), value.into())
}

fn size_row(path: &Path) -> (String, String) {
    row("Tamanho", arbor_core::human_size(std::fs::metadata(path).map_or(0, |m| m.len())))
}

/// `None` quando não é um destes formatos, ou quando o arquivo não é o que a extensão promete.
pub fn load(path: &Path) -> Option<Preview> {
    let name = lower_name(path);
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "ttf" | "otf" | "ttc" | "otc" | "woff" => font::preview(path),
        "db" | "sqlite" | "sqlite3" | "db3" => sqlite::preview(path),
        "stl" | "obj" => model::preview(path, ext),
        "torrent" => torrent::preview(path),
        "exe" | "dll" | "sys" | "so" | "dylib" | "o" | "elf" | "wasm" | "class" | "efi" => program::preview(path),
        "gz" | "bz2" | "zst" | "xz" | "tbz2" | "tzst" => compressed::preview(path, &name, ext),
        "plist" | "strings" => binary_plist(path),
        // programas do Linux costumam não ter extensão
        "" => program::preview(path),
        _ => None,
    }
}

/// Plist binário (macOS/iOS) vira o XML equivalente; o plist de texto segue o caminho normal.
fn binary_plist(path: &Path) -> Option<Preview> {
    if head(path, 8)? != b"bplist00" {
        return None;
    }
    let bytes = read_whole(path, 4 * 1024 * 1024)?;
    let value = plist::Value::from_reader(std::io::Cursor::new(bytes)).ok()?;
    let mut xml = Vec::new();
    value.to_writer_xml(&mut xml).ok()?;
    let mut source = String::from_utf8(xml).ok()?;
    let limit = super::textual::limit();
    let truncated = source.len() > limit;
    if truncated {
        let end = (0..=limit).rev().find(|i| source.is_char_boundary(*i)).unwrap_or(0);
        source.truncate(end);
    }
    Some(match super::format::highlight(&source, "xml") {
        Some(spans) => Preview::Code { spans, source, truncated },
        None => Preview::Text { content: source, truncated },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_binario_vira_xml() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.plist");
        let mut dict = plist::Dictionary::new();
        dict.insert("Nome".into(), plist::Value::String("arbor".into()));
        plist::Value::Dictionary(dict).to_file_binary(&p).unwrap();
        let preview = load(&p).expect("plist");
        assert!(preview.head(20).unwrap().contains("<string>arbor</string>"));
        std::fs::write(&p, "<plist/>").unwrap();
        assert!(load(&p).is_none(), "plist de texto segue o caminho normal");
    }

    #[test]
    fn extensao_sem_o_conteudo_certo_nao_vira_nada() {
        let d = tempfile::tempdir().unwrap();
        for name in ["a.ttf", "a.sqlite", "a.stl", "a.torrent", "a.exe", "a.gz", "a.zst", "semextensao"] {
            let p = d.path().join(name);
            std::fs::write(&p, b"isto nao e o formato").unwrap();
            assert!(load(&p).is_none(), "{name}");
        }
    }
}
