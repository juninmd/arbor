//! Índice de nomes opt-in da pasta pessoal: o motor de `arbor_core::index` num estado de processo (um só
//! índice, construído numa thread). Ligado, a "Busca no computador" responde dele em qualquer sistema,
//! sem precisar de Everything, Spotlight ou plocate. Fica só em memória: religar reconstrói.
//! Itens criados depois da varredura só aparecem ao religar; itens apagados somem sozinhos (cada resultado é conferido).

use arbor_core::index::NameIndex;
use arbor_core::search::Query;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const SETTING: &str = "name_index";

enum State {
    Off,
    Building(Arc<AtomicBool>),
    Ready(Arc<NameIndex>),
}

static STATE: Mutex<State> = Mutex::new(State::Off);

/// Resposta da consulta ao índice.
#[derive(Debug, PartialEq)]
pub enum Lookup {
    Off,
    Building,
    Found(Vec<PathBuf>),
}

pub fn enabled() -> bool {
    crate::session::setting(SETTING).as_deref() == Some("true")
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Começa a varredura da pasta pessoal numa thread, se ainda não há índice nem varredura.
pub fn start() {
    let mut st = state();
    if !matches!(*st, State::Off) {
        return;
    }
    let Some(root) = dirs::home_dir() else { return };
    let stop = Arc::new(AtomicBool::new(false));
    *st = State::Building(stop.clone());
    drop(st);
    let spawned = std::thread::Builder::new().name("arbor-name-index".into()).spawn(move || {
        let index = NameIndex::build(&root, &stop);
        let mut st = state();
        // Desligado no meio da varredura: o resultado é descartado.
        if !stop.load(Ordering::Relaxed) {
            *st = State::Ready(Arc::new(index));
        }
    });
    if spawned.is_err() {
        *state() = State::Off;
    }
}

/// Descarta o índice e cancela a varredura em andamento.
pub fn stop() {
    if let State::Building(flag) = &*state() {
        flag.store(true, Ordering::Relaxed);
    }
    *state() = State::Off;
}

pub fn lookup(query: &str, limit: usize) -> Lookup {
    let ix = match &*state() {
        State::Off => return Lookup::Off,
        State::Building(_) => return Lookup::Building,
        State::Ready(ix) => ix.clone(),
    };
    Lookup::Found(Query::parse(query).map(|q| ix.search(&q, limit)).unwrap_or_default())
}

/// "1.234.567 nomes, 48 MB", para a mensagem ao ligar/consultar.
pub fn summary() -> Option<String> {
    match &*state() {
        State::Ready(ix) => Some(format!(
            "{} nomes, {} MB{}",
            arbor_core::human_count(ix.len()),
            ix.memory() / (1024 * 1024),
            if ix.partial { " (parcial)" } else { "" }
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desligado_nao_responde_e_parar_e_idempotente() {
        stop();
        assert_eq!(lookup("qualquer", 10), Lookup::Off);
        assert_eq!(summary(), None);
        stop();
    }
}
