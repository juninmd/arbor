//! Ajustes de cópia guardados em `settings`: verificar byte a byte, limite de velocidade e o diário que permite
//! retomar uma cópia grande depois de uma queda.

use arbor_core::{journal, transfer::Options};
use std::path::PathBuf;

/// Limites oferecidos, em MB/s (0 = sem limite). A paleta alterna entre eles.
const LIMITS: [u64; 4] = [0, 10, 50, 100];

pub fn jobs_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("arbor").join("jobs"))
}

fn verify() -> bool {
    crate::session::setting("copy_verify").as_deref() == Some("true")
}

fn limit_mb() -> u64 {
    crate::session::setting("copy_limit_mbps").and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn options() -> Options {
    Options { verify: verify(), limit_bps: Some(limit_mb()).filter(|&m| m > 0).map(|m| m << 20), journal_dir: jobs_dir() }
}

pub fn toggle_verify() -> Result<bool, String> {
    let on = !verify();
    crate::session::set_setting("copy_verify", if on { "true" } else { "false" })?;
    Ok(on)
}

/// Passa para o próximo limite da lista e devolve o novo valor em MB/s (0 = sem limite).
pub fn cycle_limit() -> Result<u64, String> {
    let next = next_limit(limit_mb());
    crate::session::set_setting("copy_limit_mbps", &next.to_string())?;
    Ok(next)
}

fn next_limit(current: u64) -> u64 {
    LIMITS.iter().position(|&l| l == current).map_or(LIMITS[1], |i| LIMITS[(i + 1) % LIMITS.len()])
}

/// O diário mais antigo de uma cópia interrompida, com quantos arquivos faltam.
pub fn interrupted() -> Option<(PathBuf, usize)> {
    journal::interrupted(&jobs_dir()?).into_iter().next().map(|p| (p.path.clone(), p.remaining()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limites_giram_e_voltam_ao_sem_limite() {
        assert_eq!(next_limit(0), 10);
        assert_eq!(next_limit(10), 50);
        assert_eq!(next_limit(100), 0);
        assert_eq!(next_limit(37), 10, "valor editado à mão cai no primeiro limite");
    }
}
