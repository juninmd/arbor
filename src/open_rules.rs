//! Abrir com por tipo: o arquivo `open` diz qual programa abre cada extensão no duplo clique, na ordem de preferência.
//! O primeiro que existir abre; se nenhum existir, vale o app padrão do sistema. Os padrões do sistema não são tocados.
//!
//! ```text
//! # extensões = programas (o primeiro que existir abre)
//! rs,toml = code | nvim-qt
//! pdf = zathura
//! ```

use std::path::{Path, PathBuf};

fn file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("arbor").join("open"))
}

/// Programas, na ordem, para a extensão do arquivo (sem diferenciar maiúsculas). A última regra que cita a extensão vale.
pub fn programs_for(text: &str, path: &Path) -> Vec<String> {
    let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_lowercase()) else { return vec![] };
    let mut found = vec![];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Some((exts, programs)) = line.split_once('=') else { continue };
        if exts.split(',').any(|e| e.trim().trim_start_matches('.').to_lowercase() == ext) {
            found = programs.split('|').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        }
    }
    found
}

/// Tenta os programas configurados para este arquivo; `true` se algum abriu.
pub fn try_open(path: &Path) -> bool {
    let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return false };
    programs_for(&text, path).iter().any(|p| crate::launch::open_with(p, path).is_ok())
}

/// Cria o arquivo com exemplos comentados, se ainda não existe.
pub fn ensure_file() -> Result<PathBuf, String> {
    let f = file().ok_or("sem pasta de configuração")?;
    if !f.exists() {
        if let Some(dir) = f.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = "# Abrir com por tipo: extensões = programas. O primeiro que existir abre no duplo clique.\n\
                    # Só o arbor segue esta lista; os padrões do sistema não mudam.\n#\n\
                    # rs,toml = code | nvim-qt\n# pdf = zathura\n";
        std::fs::write(&f, text).map_err(|e| e.to_string())?;
    }
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# comentário\nrs, .TOML = code | nvim-qt\npdf = zathura\n\nlinha sem igual\nrs = vim\n";

    #[test]
    fn programas_na_ordem_e_ultima_regra_vale() {
        assert_eq!(programs_for(TEXT, Path::new("a/b.toml")), ["code", "nvim-qt"]);
        assert_eq!(programs_for(TEXT, Path::new("x.RS")), ["vim"], "a última regra que cita a extensão vale");
        assert_eq!(programs_for(TEXT, Path::new("l.pdf")), ["zathura"]);
    }

    #[test]
    fn sem_regra_ou_sem_extensao_nada() {
        assert!(programs_for(TEXT, Path::new("a.txt")).is_empty());
        assert!(programs_for(TEXT, Path::new("Makefile")).is_empty());
        assert!(programs_for("", Path::new("a.rs")).is_empty());
    }
}
