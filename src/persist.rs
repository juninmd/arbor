//! Gravação de arquivos pequenos de configuração fora da thread de interface, com troca atômica e ordem
//! garantida: salvamentos seguidos não disputam o mesmo `.tmp` nem deixam a versão mais velha por cima da nova.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

static SEQ: AtomicU64 = AtomicU64::new(0);
static LANDED: LazyLock<Mutex<HashMap<PathBuf, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Grava `text` em `file` numa thread à parte; falhas são ignoradas (é configuração acessória).
pub fn spawn(file: PathBuf, text: String) {
    let seq = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new().name("arbor-config-save".into()).spawn(move || {
        let _ = write_ordered(&file, &text, seq);
    });
}

fn write_ordered(file: &Path, text: &str, seq: u64) -> std::io::Result<()> {
    let mut landed = LANDED.lock().unwrap_or_else(|e| e.into_inner());
    if landed.get(file).is_some_and(|&last| last >= seq) {
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = file.file_name().unwrap_or_default();
    let tmp = file.with_file_name(format!(".{}.{}.{seq}.tmp", name.to_string_lossy(), std::process::id()));
    let result = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, file));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    } else {
        landed.insert(file.to_path_buf(), seq);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escrita_mais_nova_vence_e_a_atrasada_e_ignorada() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("settings");
        write_ordered(&f, "novo\n", 2).unwrap();
        write_ordered(&f, "velho\n", 1).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "novo\n");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "sem .tmp sobrando");
    }

    #[test]
    fn gravacoes_concorrentes_terminam_com_a_ultima() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("config");
        let handles: Vec<_> = (1..=16u64)
            .map(|i| {
                let (f, text) = (f.clone(), format!("versao {i}\n"));
                std::thread::spawn(move || write_ordered(&f, &text, i).unwrap())
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "versao 16\n");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }
}
