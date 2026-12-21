//! Itens de dentro de um compactado viram arquivos de verdade numa pasta de cache, para quem só sabe ler
//! do disco: a prévia, o player, abrir no app do sistema e a área de transferência.
//!
//! Cada item fica em `root/<chave do compactado>/<caminho interno>`; a chave muda quando o compactado
//! muda (caminho, tamanho e data), então um zip regravado não devolve a cópia velha. A extração vai para
//! uma pasta provisória e só então é renomeada para o lugar, para ninguém ler um arquivo pela metade.

use crate::archive::{extract, split};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn key(archive: &Path) -> io::Result<String> {
    let meta = fs::metadata(archive)?;
    let mut h = DefaultHasher::new();
    archive.hash(&mut h);
    meta.len().hash(&mut h);
    meta.modified().ok().hash(&mut h);
    Ok(format!("{:016x}", h.finish()))
}

/// Cache comum a todas as janelas do arbor; o sistema limpa a pasta temporária.
pub fn root() -> PathBuf {
    std::env::temp_dir().join("arbor-compactados")
}

/// [`materialize`] no cache padrão.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    materialize(path, &root())
}

/// Onde `path` (de dentro de um compactado) fica no cache, sem extrair. `None` fora de compactados.
pub fn cached(path: &Path, root: &Path) -> Option<PathBuf> {
    let (archive, inner) = split(path)?;
    if inner.as_os_str().is_empty() {
        return None;
    }
    Some(root.join(key(&archive).ok()?).join(inner))
}

/// O arquivo de verdade para `path`: ele mesmo fora de compactados, senão a cópia extraída em `root`.
pub fn materialize(path: &Path, root: &Path) -> io::Result<PathBuf> {
    let Some(target) = cached(path, root) else { return Ok(path.to_path_buf()) };
    if fs::symlink_metadata(&target).is_ok() {
        return Ok(target);
    }
    let (archive, inner) = split(path).expect("cached já achou o compactado");
    let parent = target.parent().expect("o alvo fica dentro de root");
    fs::create_dir_all(parent)?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let staging = parent.join(format!(".arbor-part-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir(&staging)?;
    let result = extract(&archive, &[inner], &staging, |_, _| true).and_then(|out| {
        let made = out.into_iter().next().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "item não está no compactado"))?;
        match fs::rename(&made, &target) {
            Ok(()) => Ok(()),
            // Outro pedido terminou antes: fica a cópia dele.
            Err(_) if fs::symlink_metadata(&target).is_ok() => Ok(()),
            Err(e) => Err(e),
        }
    });
    let _ = fs::remove_dir_all(&staging);
    result.map(|()| target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::compress_zip;

    fn zip_with_video(dir: &Path) -> PathBuf {
        let src = dir.join("src");
        fs::create_dir_all(src.join("clipes")).unwrap();
        fs::write(src.join("clipes/ferias.mp4"), b"\0\0\0\x18ftypmp42video").unwrap();
        fs::write(src.join("clipes/leia.txt"), "oi").unwrap();
        let zip = dir.join("pacote.zip");
        compress_zip(&[src.join("clipes")], &zip, |_, _| true).unwrap();
        zip
    }

    #[test]
    fn item_do_zip_vira_arquivo_legivel_e_e_reaproveitado() {
        let d = tempfile::tempdir().unwrap();
        let zip = zip_with_video(d.path());
        let root = d.path().join("cache");
        let inside = zip.join("clipes/ferias.mp4");
        // sem isto a prévia e o player recebiam um caminho que não existe no disco
        assert!(fs::metadata(&inside).is_err());
        let real = materialize(&inside, &root).unwrap();
        assert!(real.starts_with(&root));
        assert_eq!(real.file_name().unwrap(), "ferias.mp4");
        assert_eq!(fs::read(&real).unwrap(), b"\0\0\0\x18ftypmp42video");
        assert_eq!(cached(&inside, &root).as_deref(), Some(real.as_path()));
        // de novo: mesmo arquivo, sem "ferias (2).mp4" ao lado
        assert_eq!(materialize(&inside, &root).unwrap(), real);
        let names: Vec<_> = fs::read_dir(real.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["ferias.mp4"]);
    }

    #[test]
    fn pasta_do_zip_vem_com_o_conteudo() {
        let d = tempfile::tempdir().unwrap();
        let zip = zip_with_video(d.path());
        let real = materialize(&zip.join("clipes"), &d.path().join("cache")).unwrap();
        assert_eq!(fs::read_to_string(real.join("leia.txt")).unwrap(), "oi");
        assert!(real.join("ferias.mp4").is_file());
    }

    #[test]
    fn fora_de_compactado_e_o_proprio_caminho_e_o_zip_nao_e_extraido() {
        let d = tempfile::tempdir().unwrap();
        let zip = zip_with_video(d.path());
        let root = d.path().join("cache");
        assert_eq!(materialize(&zip, &root).unwrap(), zip);
        let plain = d.path().join("src/clipes/leia.txt");
        assert_eq!(materialize(&plain, &root).unwrap(), plain);
        assert!(!root.exists());
    }

    #[test]
    fn item_que_nao_existe_da_erro_e_nao_deixa_lixo() {
        let d = tempfile::tempdir().unwrap();
        let zip = zip_with_video(d.path());
        let root = d.path().join("cache");
        assert!(materialize(&zip.join("clipes/sumiu.mp4"), &root).is_err());
        let left: Vec<_> = fs::read_dir(root.join(key(&zip).unwrap()).join("clipes")).unwrap().collect();
        assert!(left.is_empty());
    }

    #[test]
    fn zip_regravado_nao_devolve_a_copia_velha() {
        let d = tempfile::tempdir().unwrap();
        let zip = zip_with_video(d.path());
        let root = d.path().join("cache");
        let inside = zip.join("clipes/leia.txt");
        let old = materialize(&inside, &root).unwrap();
        fs::write(d.path().join("src/clipes/leia.txt"), "versão nova e maior").unwrap();
        fs::remove_file(&zip).unwrap();
        compress_zip(&[d.path().join("src/clipes")], &zip, |_, _| true).unwrap();
        let new = materialize(&inside, &root).unwrap();
        assert_ne!(old, new);
        assert_eq!(fs::read_to_string(new).unwrap(), "versão nova e maior");
    }
}
