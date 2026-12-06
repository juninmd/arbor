//! Espiar um ZIP sem extrair: nomes dos membros e os bytes de um deles (capa, miniatura embutida, listagem).
//! Serve a formatos que são ZIPs com outro nome (docx, odt, epub, cbz...), então não depende da extensão.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// Nomes dos membros (arquivos, sem pastas), no máximo `limit`; `None` se não for um ZIP legível.
pub fn names(path: &Path, limit: usize) -> Option<Vec<String>> {
    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
    let mut out = Vec::new();
    for i in 0..zip.len().min(limit) {
        let f = zip.by_index_raw(i).ok()?;
        // Nome ilegível (codificação inválida) não serve de capa: some da lista em vez de derrubar tudo.
        if let (false, Ok(name)) = (f.is_dir(), f.name()) {
            out.push(name.into_owned());
        }
    }
    Some(out)
}

/// Bytes do membro `name`, lendo no máximo `max` (bomba de descompressão: acima disso é `None`).
pub fn read(path: &Path, name: &str, max: u64) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
    let f = zip.by_name(name).ok()?;
    if f.size() > max {
        return None;
    }
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.take(max + 1).read_to_end(&mut buf).ok()?;
    (buf.len() as u64 <= max).then_some(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn sample(dir: &Path) -> std::path::PathBuf {
        let p = dir.join("a.docx");
        let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.add_directory("docProps/", o).unwrap();
        z.start_file("docProps/thumbnail.jpeg", o).unwrap();
        z.write_all(b"JPEGDATA").unwrap();
        z.start_file("word/document.xml", o).unwrap();
        z.write_all(&[b'x'; 5000]).unwrap();
        z.finish().unwrap();
        p
    }

    #[test]
    fn lista_so_arquivos_e_le_um_membro() {
        let d = tempfile::tempdir().unwrap();
        let p = sample(d.path());
        assert_eq!(names(&p, 100).unwrap(), ["docProps/thumbnail.jpeg", "word/document.xml"]);
        assert_eq!(read(&p, "docProps/thumbnail.jpeg", 1024).unwrap(), b"JPEGDATA");
        assert_eq!(read(&p, "nao/existe", 1024), None);
    }

    #[test]
    fn membro_maior_que_o_teto_e_recusado() {
        let d = tempfile::tempdir().unwrap();
        let p = sample(d.path());
        assert_eq!(read(&p, "word/document.xml", 4000), None);
        assert_eq!(read(&p, "word/document.xml", 5000).unwrap().len(), 5000);
    }

    #[test]
    fn nao_zip_e_none() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.docx");
        std::fs::write(&p, b"nao sou zip").unwrap();
        assert_eq!(names(&p, 10), None);
        assert_eq!(read(&p, "a", 10), None);
    }
}
