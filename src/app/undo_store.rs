//! Desfazer que sobrevive ao fechar o arbor: a pilha vai para `~/.config/arbor/undo` a cada mudança
//! e volta na abertura (formato e validade em `arbor_core::undo_log`).

use arbor_core::ops::{Op, Undo};
use arbor_core::undo_log;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("arbor").join("undo"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn load() -> Vec<(Undo, Option<Op>, u64)> {
    let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return vec![] };
    undo_log::decode(&text, now()).into_iter().map(|(u, at)| (u, None, at)).collect()
}

/// Grava a pilha; falha de disco não atrapalha a operação (o desfazer em memória continua valendo).
pub fn save(stack: &[(Undo, Option<Op>, u64)]) {
    let Some(f) = file() else { return };
    let entries: Vec<(Undo, u64)> = stack.iter().map(|(u, _, at)| (u.clone(), *at)).collect();
    let text = undo_log::encode(&entries);
    let result = if text.is_empty() {
        std::fs::remove_file(&f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&f, text))
    };
    if let Err(e) = result {
        log::warn!("não gravei o histórico de desfazer em {}: {e}", f.display());
    }
}
