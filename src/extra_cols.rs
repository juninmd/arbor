//! Colunas calculadas só para as linhas visíveis (Criado, Dimensões): custam um `stat` ou a leitura
//! do cabeçalho da imagem, então nunca entram na listagem da pasta.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extra {
    pub created: Option<SystemTime>,
    pub dims: Option<(u32, u32)>,
}

/// Só lê o cabeçalho (PNG/JPEG): nada é decodificado.
pub fn read(path: &Path, want_dims: bool) -> Extra {
    let created = std::fs::metadata(path).ok().and_then(|m| m.created().ok());
    let dims = if want_dims { dimensions(path) } else { None };
    Extra { created, dims }
}

fn dimensions(path: &Path) -> Option<(u32, u32)> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
        return None;
    }
    image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}

pub fn dims_text(d: Option<(u32, u32)>) -> String {
    d.map(|(w, h)| format!("{w} × {h}")).unwrap_or_default()
}

pub async fn read_all(paths: Vec<PathBuf>, want_dims: bool) -> Vec<(PathBuf, Extra)> {
    tokio::task::spawn_blocking(move || paths.into_iter().map(|p| (read(&p, want_dims), p)).map(|(e, p)| (p, e)).collect())
        .await
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensoes_vem_do_cabecalho_e_texto_nao_tem() {
        let d = tempfile::tempdir().unwrap();
        let png = d.path().join("a.png");
        image::RgbImage::new(7, 3).save(&png).unwrap();
        let txt = d.path().join("a.txt");
        std::fs::write(&txt, "oi").unwrap();
        assert_eq!(read(&png, true).dims, Some((7, 3)));
        assert_eq!(read(&png, false).dims, None, "sem a coluna ligada não lê o arquivo");
        assert_eq!(read(&txt, true).dims, None);
        assert_eq!(dims_text(Some((7, 3))), "7 × 3");
        assert_eq!(dims_text(None), "");
        assert_eq!(read(&d.path().join("sumiu.png"), true), Extra::default());
    }
}
