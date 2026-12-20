//! "Reiniciar agora": abre a versão nova e deixa a atual sair.
//!
//! A janela antiga ainda escuta a instância única quando a nova sobe; sem a marca, a nova entregaria o pedido
//! a ela (`instance::forward`) e sairia, e as duas fechariam. No Linux, depois do `self-replace`,
//! `current_exe` aponta para o inode apagado ("arbor (deleted)"), que não dá para executar.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Variável que só o processo aberto por `restart` recebe; `take_restarted` a apaga logo no início.
const RESTARTED_ENV: &str = "ARBOR_RESTARTED";
const DELETED_SUFFIX: &str = " (deleted)";

/// Abre a versão nova com os mesmos argumentos; quem chama encerra o processo atual em seguida.
pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    command(&replaced_path(exe), std::env::args_os().skip(1)).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Este processo veio do "Reiniciar agora"? Apaga a marca para que programas abertos daqui não a herdem.
/// Chame antes de subir outras threads.
pub fn take_restarted() -> bool {
    let restarted = std::env::var_os(RESTARTED_ENV).is_some();
    std::env::remove_var(RESTARTED_ENV);
    restarted
}

fn command(exe: &Path, args: impl IntoIterator<Item = OsString>) -> Command {
    let mut cmd = Command::new(exe);
    cmd.args(args).env(RESTARTED_ENV, "1");
    cmd
}

/// O caminho onde o executável novo foi gravado, mesmo que o kernel marque o antigo como apagado.
fn replaced_path(exe: PathBuf) -> PathBuf {
    if exe.exists() {
        return exe;
    }
    match exe.to_str().and_then(|s| s.strip_suffix(DELETED_SUFFIX)) {
        Some(original) => PathBuf::from(original),
        None => exe,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_process_is_marked_so_it_does_not_hand_off_to_the_closing_window() {
        let cmd = command(Path::new("/opt/arbor"), [OsString::from("/home")]);
        let marked = cmd.get_envs().any(|(k, v)| k == RESTARTED_ENV && v.is_some());
        assert!(marked, "sem a marca a versão nova entrega a pasta à janela que está fechando e sai");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["/home"]);
    }

    #[test]
    fn a_replaced_executable_is_started_from_its_original_path() {
        let gone = std::env::temp_dir().join("arbor-que-nao-existe");
        let deleted = PathBuf::from(format!("{}{DELETED_SUFFIX}", gone.display()));
        assert_eq!(replaced_path(deleted), gone);
    }

    #[test]
    fn an_existing_path_is_kept_even_with_the_suffix_in_its_name() {
        let dir = std::env::temp_dir().join(format!("arbor-restart-{}", std::process::id()));
        let real = dir.join(format!("arbor{DELETED_SUFFIX}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&real, b"").unwrap();
        assert_eq!(replaced_path(real.clone()), real);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_mark_is_consumed_once() {
        std::env::set_var(RESTARTED_ENV, "1");
        assert!(take_restarted());
        assert!(!take_restarted());
    }
}
