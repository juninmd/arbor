//! Único ponto de criação de processos auxiliares cuja saída o arbor lê (git, ffmpeg, powershell...).

use std::ffi::OsStr;
use std::process::Command;

/// Comando que roda em segundo plano: no Windows, sem abrir janela de console (CREATE_NO_WINDOW).
/// Não use para programas que o usuário deve ver (terminal, aplicativos, diff).
pub fn background(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_program_and_args() {
        let mut cmd = background("git");
        cmd.arg("--version");
        assert_eq!(cmd.get_program(), "git");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--version"]);
    }
}
