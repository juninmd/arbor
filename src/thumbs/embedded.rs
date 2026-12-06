//! Miniatura que o próprio arquivo já traz: documentos do Office e do OpenDocument, EPUB, quadrinhos (CBZ) e
//! projetos de desenho são ZIPs com uma imagem de capa dentro. Lê só esse membro, sem extrair nada.

use arbor_core::zip_peek;
use std::path::Path;

/// Uma capa maior que isso é lixo ou ataque.
const MAX_IMAGE: u64 = 16 * 1024 * 1024;
/// Quadrinhos têm centenas de páginas, mas a primeira está sempre entre os primeiros nomes.
const MAX_NAMES: usize = 4096;

/// Extensões cujo ZIP traz capa, e onde ela costuma estar (comparação sem diferenciar caixa).
const KNOWN: &[(&[&str], &[&str])] = &[
    (
        &["docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "potx", "ppsx", "vsdx", "xps", "oxps"],
        &["docProps/thumbnail.jpeg", "docProps/thumbnail.jpg", "docProps/thumbnail.png", "thumbnail.jpg"],
    ),
    (
        &["odt", "ods", "odp", "odg", "odf", "ott", "ots", "otp", "otg", "fodt", "sxw", "sxc", "sxi"],
        &["Thumbnails/thumbnail.png", "Thumbnails/thumbnail.jpg"],
    ),
    (&["pages", "numbers", "key"], &["QuickLook/Thumbnail.jpg", "QuickLook/Thumbnail.png", "preview.jpg"]),
    (&["ora", "kra"], &["mergedimage.png", "Thumbnails/thumbnail.png", "preview.png"]),
    (&["sketch"], &["previews/preview.png"]),
    (&["3mf"], &["Metadata/thumbnail.png"]),
];
const COMIC: &[&str] = &["cbz"];
const EPUB: &[&str] = &["epub"];
const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "webp", "gif"];

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

pub fn supported(path: &Path) -> bool {
    let e = ext(path);
    KNOWN.iter().any(|(exts, _)| exts.contains(&e.as_str())) || COMIC.contains(&e.as_str()) || EPUB.contains(&e.as_str())
}

fn is_image_name(name: &str) -> bool {
    Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXT.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Bytes da imagem de capa (JPEG, PNG...), se o arquivo tiver uma.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    let e = ext(path);
    let names = zip_peek::names(path, MAX_NAMES)?;
    let find = |wanted: &str| names.iter().find(|n| n.eq_ignore_ascii_case(wanted));
    let pick = if let Some((_, candidates)) = KNOWN.iter().find(|(exts, _)| exts.contains(&e.as_str())) {
        candidates.iter().find_map(|c| find(c))?
    } else if COMIC.contains(&e.as_str()) {
        // Primeira página na ordem dos nomes ("001.jpg" < "002.jpg"), ignorando lixo de sistema.
        names.iter().filter(|n| is_image_name(n) && !n.starts_with("__MACOSX")).min()?
    } else {
        // EPUB: a capa quase sempre tem "cover" no nome; sem isso, melhor sem miniatura que uma figura qualquer.
        names.iter().filter(|n| is_image_name(n) && n.to_ascii_lowercase().contains("cover")).min()?
    };
    zip_peek::read(path, pick, MAX_IMAGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(path: &Path, members: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, b) in members {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn capa_de_cada_familia() {
        let d = tempfile::tempdir().unwrap();
        let docx = d.path().join("A.DOCX");
        zip_with(&docx, &[("word/document.xml", b"x"), ("docProps/thumbnail.jpeg", b"DOC")]);
        assert_eq!(read(&docx).unwrap(), b"DOC");
        let odt = d.path().join("a.odt");
        zip_with(&odt, &[("Thumbnails/thumbnail.png", b"ODT")]);
        assert_eq!(read(&odt).unwrap(), b"ODT");
        let cbz = d.path().join("a.cbz");
        zip_with(&cbz, &[("__MACOSX/000.jpg", b"LIXO"), ("02.jpg", b"P2"), ("01.jpg", b"P1"), ("nota.txt", b"t")]);
        assert_eq!(read(&cbz).unwrap(), b"P1", "primeira página, não o lixo do macOS");
        let epub = d.path().join("a.epub");
        zip_with(&epub, &[("OEBPS/img/fig1.png", b"FIG"), ("OEBPS/img/Cover.jpg", b"CAPA")]);
        assert_eq!(read(&epub).unwrap(), b"CAPA");
        let sem = d.path().join("b.epub");
        zip_with(&sem, &[("OEBPS/img/fig1.png", b"FIG")]);
        assert_eq!(read(&sem), None, "sem capa identificável não chuta uma figura");
    }

    #[test]
    fn extensao_decide_e_arquivo_quebrado_e_none() {
        assert!(supported(Path::new("x.XLSX")) && supported(Path::new("x.cbz")) && supported(Path::new("x.epub")));
        assert!(!supported(Path::new("x.zip")) && !supported(Path::new("x.txt")));
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.docx");
        std::fs::write(&p, b"nao zip").unwrap();
        assert_eq!(read(&p), None);
    }
}
