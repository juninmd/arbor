//! Um arquivo comprimido sozinho (`notas.txt.gz`, `dump.sql.zst`) mostra o conteúdo; os `.tar.bz2` e
//! `.tar.zst`, que o arbor ainda não abre como pasta, mostram a lista.

use super::lower_name;
use crate::media::Preview;
use arbor_core::human_size;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::Path;

fn decoder(path: &Path, ext: &str) -> Option<Box<dyn Read>> {
    let file = BufReader::new(File::open(path).ok()?);
    Some(match ext {
        "gz" => Box::new(flate2::read::MultiGzDecoder::new(file)),
        "bz2" | "tbz2" => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        "zst" | "tzst" => Box::new(zstd::stream::read::Decoder::new(file).ok()?),
        _ => return None,
    })
}

/// Guarda até `limit` bytes e então recusa o resto, para o descompressor parar.
struct Capped {
    out: Vec<u8>,
    limit: usize,
}

impl Write for Capped {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let room = self.limit - self.out.len();
        if room == 0 {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        let n = buf.len().min(room);
        self.out.extend_from_slice(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// O começo do conteúdo e se havia mais.
fn start(path: &Path, ext: &str, limit: usize) -> Option<(Vec<u8>, bool)> {
    let mut out = if ext == "xz" {
        let mut sink = Capped { out: Vec::new(), limit: limit + 1 };
        let result = lzma_rs::xz_decompress(&mut BufReader::new(File::open(path).ok()?), &mut sink);
        if result.is_err() && sink.out.len() <= limit {
            return None;
        }
        sink.out
    } else {
        let mut out = Vec::new();
        decoder(path, ext)?.take(limit as u64 + 1).read_to_end(&mut out).ok()?;
        out
    };
    let more = out.len() > limit;
    out.truncate(limit);
    Some((out, more))
}

fn tar_listing(path: &Path, ext: &str) -> Option<Preview> {
    let mut tar = tar::Archive::new(decoder(path, ext)?);
    let limit = crate::prefs::number("preview_list_limit");
    let (mut out, mut count) = (String::new(), 0usize);
    // descomprime em sequência: o teto de itens limita o trabalho
    for entry in tar.entries().ok()? {
        let entry = entry.ok()?;
        count += 1;
        if count > limit {
            out.push_str("…\n");
            break;
        }
        let size = if entry.size() == 0 { String::new() } else { human_size(entry.size()) };
        let _ = writeln!(out, "{size:>10}  {}", entry.path().ok()?.to_string_lossy().replace('\\', "/"));
    }
    (count > 0).then_some(Preview::Text { content: out, truncated: false })
}

pub fn preview(path: &Path, name: &str, ext: &str) -> Option<Preview> {
    if matches!(ext, "tbz2" | "tzst") || name.ends_with(".tar.bz2") || name.ends_with(".tar.zst") {
        return tar_listing(path, ext);
    }
    // .tar.gz e .tar.xz já são listados como compactados
    if name.ends_with(".tar.gz") || name.ends_with(".tar.xz") {
        return None;
    }
    let (mut bytes, truncated) = start(path, ext, super::super::textual::limit())?;
    // um caractere cortado no fim não faz do arquivo um binário
    if let Err(e) = std::str::from_utf8(&bytes) {
        if e.error_len().is_none() {
            bytes.truncate(e.valid_up_to());
        }
    }
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => {
            let inner = lower_name(path);
            let inner = Path::new(inner.trim_end_matches(&format!(".{ext}")));
            Some(super::super::format::render(inner, &text, truncated).unwrap_or(Preview::Text { content: text, truncated }))
        }
        other => {
            let bytes = other.map_or_else(|e| e.into_bytes(), String::into_bytes);
            let mut out = format!("{}\n\n", human_size(bytes.len() as u64));
            for (i, row) in bytes.chunks(16).take(64).enumerate() {
                let hex: String = row.iter().map(|b| format!("{b:02x} ")).collect();
                let _ = writeln!(out, "{:08x}  {hex}", i * 16);
            }
            Some(Preview::Text { content: out, truncated })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mostra_o_conteudo_de_cada_compressao() {
        let d = tempfile::tempdir().unwrap();
        let text = "nome,nota\nana,10\n".as_bytes();
        let gz = d.path().join("a.csv.gz");
        let mut e = flate2::write::GzEncoder::new(File::create(&gz).unwrap(), flate2::Compression::default());
        e.write_all(text).unwrap();
        e.finish().unwrap();
        assert!(matches!(preview(&gz, "a.csv.gz", "gz"), Some(Preview::Table { .. })), "o nome de dentro decide o formato");
        let bz = d.path().join("a.txt.bz2");
        let mut e = bzip2::write::BzEncoder::new(File::create(&bz).unwrap(), bzip2::Compression::default());
        e.write_all("ação\n".as_bytes()).unwrap();
        e.finish().unwrap();
        assert_eq!(preview(&bz, "a.txt.bz2", "bz2").unwrap().head(1).unwrap(), "ação");
        let zst = d.path().join("a.txt.zst");
        std::fs::write(&zst, zstd::encode_all(&b"ola"[..], 1).unwrap()).unwrap();
        assert_eq!(preview(&zst, "a.txt.zst", "zst").unwrap().head(1).unwrap(), "ola");
        let xz = d.path().join("a.txt.xz");
        let mut out = Vec::new();
        lzma_rs::xz_compress(&mut &"x".repeat(300_000).into_bytes()[..], &mut out).unwrap();
        std::fs::write(&xz, out).unwrap();
        let (bytes, more) = start(&xz, "xz", 100).unwrap();
        assert_eq!((bytes.len(), more), (100, true), "para no teto");
    }

    #[test]
    fn lista_o_tar_comprimido() {
        let d = tempfile::tempdir().unwrap();
        let mut tar = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(2);
        h.set_cksum();
        tar.append_data(&mut h, "docs/a.txt", &b"oi"[..]).unwrap();
        let bytes = tar.into_inner().unwrap();
        let p = d.path().join("a.tar.zst");
        std::fs::write(&p, zstd::encode_all(&bytes[..], 1).unwrap()).unwrap();
        assert!(preview(&p, "a.tar.zst", "zst").unwrap().head(2).unwrap().contains("docs/a.txt"));
    }
}
