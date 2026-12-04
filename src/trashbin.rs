//! "Lixeira" como local navegável, como no Explorer: lista o que foi apagado, restaura, exclui de vez
//! e esvazia. Usa a lixeira do sistema (Windows e freedesktop); no macOS (onde o crate `trash` não lista) lê `~/.Trash` direto.

use arbor_core::entry::natural_key;
use arbor_core::{Entry, Ext};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

pub const TITLE: &str = "Lixeira";
const SENTINEL: &str = "arbor:trash";

pub fn path() -> PathBuf {
    PathBuf::from(SENTINEL)
}

pub fn is(p: &Path) -> bool {
    p.as_os_str() == SENTINEL
}

pub const SUPPORTED: bool = cfg!(any(windows, unix));

fn entry(name: &str, original: PathBuf, is_dir: bool, size: u64, deleted: i64) -> Entry {
    Entry {
        name: name.to_string(),
        path: original,
        is_dir,
        is_link: false,
        hidden: false,
        size,
        modified: u64::try_from(deleted).ok().map(|s| UNIX_EPOCH + Duration::from_secs(s)),
        ext: if is_dir { Ext::default() } else { Path::new(name).extension().and_then(|e| e.to_str()).map(Ext::new).unwrap_or_default() },
        key: natural_key(name),
    }
}

#[cfg(any(windows, all(unix, not(target_os = "macos"), not(target_os = "ios"), not(target_os = "android"))))]
mod sys {
    use super::*;
    use trash::os_limited;
    use trash::{TrashItem, TrashItemSize};

    /// Itens da lixeira como entradas; `path` é o caminho original (a "data" é a da exclusão).
    pub fn list() -> Result<Vec<Entry>, String> {
        let items = os_limited::list().map_err(|e| e.to_string())?;
        Ok(items
            .iter()
            .map(|i| {
                let (is_dir, size) = match os_limited::metadata(i).map(|m| m.size) {
                    Ok(TrashItemSize::Entries(_)) => (true, 0),
                    Ok(TrashItemSize::Bytes(b)) => (false, b),
                    Err(_) => (false, 0),
                };
                entry(&i.name.to_string_lossy(), i.original_path(), is_dir, size, i.time_deleted)
            })
            .collect())
    }

    /// O item mais recente de cada caminho original pedido.
    fn pick(paths: &[PathBuf]) -> Result<Vec<TrashItem>, String> {
        let items = os_limited::list().map_err(|e| e.to_string())?;
        Ok(paths.iter().filter_map(|p| items.iter().filter(|i| i.original_path() == *p).max_by_key(|i| i.time_deleted).cloned()).collect())
    }

    pub fn restore(paths: &[PathBuf]) -> Result<usize, String> {
        let items = pick(paths)?;
        let n = items.len();
        os_limited::restore_all(items).map_err(|e| e.to_string())?;
        Ok(n)
    }

    pub fn purge(paths: &[PathBuf]) -> Result<usize, String> {
        let items = pick(paths)?;
        let n = items.len();
        os_limited::purge_all(items).map_err(|e| e.to_string())?;
        Ok(n)
    }

    pub fn empty() -> Result<usize, String> {
        let items = os_limited::list().map_err(|e| e.to_string())?;
        let n = items.len();
        os_limited::purge_all(items).map_err(|e| e.to_string())?;
        Ok(n)
    }
}

#[cfg(any(target_os = "macos", test))]
mod folder {
    //! Lixeira do macOS como pasta (`~/.Trash`). O caminho original fica só no `.DS_Store` do Finder, então
    //! aqui `path` é o do próprio item e restaurar é com o "Colocar de volta" do Finder.
    use super::*;

    fn items(dir: &Path) -> Result<Vec<PathBuf>, String> {
        let rd = std::fs::read_dir(dir).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                "sem acesso à Lixeira: libere o Acesso Total ao Disco para o arbor em Ajustes do Sistema".to_string()
            } else {
                e.to_string()
            }
        })?;
        Ok(rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != ".DS_Store")).collect())
    }

    pub fn list(dir: &Path) -> Result<Vec<Entry>, String> {
        Ok(items(dir)?
            .into_iter()
            .filter_map(|p| {
                let meta = std::fs::symlink_metadata(&p).ok()?;
                let deleted = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some(entry(&name, p, meta.is_dir(), if meta.is_dir() { 0 } else { meta.len() }, i64::try_from(deleted).ok()?))
            })
            .collect())
    }

    /// Só apaga o que está dentro da Lixeira, nunca um caminho de fora.
    pub fn purge(dir: &Path, paths: &[PathBuf]) -> Result<usize, String> {
        for p in paths {
            if p.parent() != Some(dir) {
                return Err(format!("{}: fora da Lixeira", p.display()));
            }
            arbor_core::transfer::remove_tree(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Ok(paths.len())
    }

    pub fn empty(dir: &Path) -> Result<usize, String> {
        purge(dir, &items(dir)?)
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos"), not(target_os = "ios"), not(target_os = "android")))))]
mod sys {
    use super::*;

    fn dir() -> Result<PathBuf, String> {
        dirs::home_dir().map(|h| h.join(".Trash")).ok_or_else(|| "pasta pessoal não encontrada".to_string())
    }
    pub fn list() -> Result<Vec<Entry>, String> {
        folder::list(&dir()?)
    }
    pub fn restore(_: &[PathBuf]) -> Result<usize, String> {
        Err("restaurar só pelo Finder (Colocar de volta); aqui dá para excluir e esvaziar".into())
    }
    pub fn purge(paths: &[PathBuf]) -> Result<usize, String> {
        folder::purge(&dir()?, paths)
    }
    pub fn empty() -> Result<usize, String> {
        folder::empty(&dir()?)
    }
}

pub use sys::{empty, list, purge, restore};

/// Shift+Delete fora da Lixeira: apaga de vez, sem passar por ela (o diálogo de confirmação vem antes).
pub fn delete_now(paths: &[PathBuf]) -> Result<usize, String> {
    for p in paths {
        std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        arbor_core::transfer::remove_tree(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(paths.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentinela_nao_colide_com_este_computador() {
        assert!(is(&path()) && !crate::computer::is(&path()) && !is(&crate::computer::path()));
    }

    #[test]
    fn entrada_usa_caminho_original_e_data_da_exclusao() {
        let e = entry("foto.PNG", PathBuf::from("/home/x/foto.PNG"), false, 10, 60);
        assert_eq!(e.path, PathBuf::from("/home/x/foto.PNG"));
        assert_eq!(e.ext.as_str(), "png");
        assert_eq!(e.modified, Some(UNIX_EPOCH + Duration::from_secs(60)));
        assert_eq!(entry("x", PathBuf::new(), true, 0, -5).modified, None, "data negativa não vira data falsa");
    }

    #[test]
    fn lixeira_em_pasta_lista_exclui_so_de_dentro_e_esvazia() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join(".Trash");
        std::fs::create_dir_all(dir.join("pasta")).unwrap();
        std::fs::write(dir.join("a.txt"), "xx").unwrap();
        std::fs::write(dir.join(".DS_Store"), "x").unwrap();
        let mut names: Vec<_> = folder::list(&dir).unwrap().into_iter().map(|e| e.name).collect();
        names.sort();
        assert_eq!(names, ["a.txt", "pasta"], ".DS_Store não aparece");
        let fora = t.path().join("fora.txt");
        std::fs::write(&fora, "x").unwrap();
        assert!(folder::purge(&dir, std::slice::from_ref(&fora)).is_err() && fora.exists(), "caminho fora da Lixeira é recusado");
        assert_eq!(folder::purge(&dir, &[dir.join("a.txt")]), Ok(1));
        assert_eq!(folder::empty(&dir), Ok(1));
        assert!(!dir.join("pasta").exists());
    }

    #[test]
    fn excluir_de_vez_apaga_arquivo_e_pasta_e_falha_no_inexistente() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("a.txt");
        let d = t.path().join("dir");
        std::fs::write(&f, "x").unwrap();
        std::fs::create_dir_all(d.join("sub")).unwrap();
        assert_eq!(delete_now(&[f.clone(), d.clone()]), Ok(2));
        assert!(!f.exists() && !d.exists());
        assert!(delete_now(&[f]).is_err());
    }
}
