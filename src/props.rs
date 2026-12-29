//! "Propriedades" de um item para o painel de detalhes: tipo, local, datas, atributos e permissões.

use crate::i18n::tr;
use arbor_core::{human_size, human_time};
use std::path::Path;

pub fn props(path: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(link) = std::fs::symlink_metadata(path) else { return vec![("Erro".into(), "não foi possível ler".into())] };
    let meta = std::fs::metadata(path).unwrap_or_else(|_| link.clone());
    let kind = if link.file_type().is_symlink() {
        "Atalho (link simbólico)".to_string()
    } else if meta.is_dir() {
        "Pasta".to_string()
    } else {
        match path.extension() {
            Some(e) => format!("Arquivo {}", e.to_string_lossy().to_uppercase()),
            None => "Arquivo".to_string(),
        }
    };
    out.push(("Tipo".into(), kind));
    if link.file_type().is_symlink() {
        if let Ok(target) = std::fs::read_link(path) {
            out.push(("Destino".into(), target.display().to_string()));
        }
    }
    if let Some(parent) = path.parent() {
        out.push(("Local".into(), parent.display().to_string()));
    }
    if !meta.is_dir() {
        out.push(("Tamanho".into(), format!("{} ({} bytes)", human_size(meta.len()), arbor_core::human_count(meta.len() as usize))));
    }
    for (label, t) in [("Criado", meta.created().ok()), ("Modificado", meta.modified().ok()), ("Acessado", meta.accessed().ok())] {
        if t.is_some() {
            out.push((label.into(), human_time(t)));
        }
    }
    if meta.is_dir() && is_repo(path) {
        out.push(("Repositório git".into(), "Sim".into()));
    }
    out.push(("Somente leitura".into(), if meta.permissions().readonly() { "Sim" } else { "Não" }.into()));
    attributes(&meta, &mut out);
    out
}

/// Liga ou desliga "somente leitura" e devolve o novo estado. No Unix mexe nos bits de escrita (liga: tira; desliga: devolve ao dono);
/// no Windows troca o atributo.
pub fn toggle_readonly(path: &Path) -> Result<bool, String> {
    let mut perm = std::fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    let now = !perm.readonly();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = perm.mode();
        perm.set_mode(if now { mode & !0o222 } else { mode | 0o200 });
    }
    #[cfg(not(unix))]
    perm.set_readonly(now);
    std::fs::set_permissions(path, perm).map_err(|e| e.to_string())?;
    Ok(now)
}

/// Inverte um bit de permissão (`0o400`, `0o020`...) e devolve o modo novo. Só existe no Unix.
#[cfg(unix)]
pub fn toggle_mode_bit(path: &Path, bit: u32) -> Result<u32, String> {
    use std::os::unix::fs::PermissionsExt;
    if bit == 0 || bit > 0o777 || !bit.is_power_of_two() {
        return Err("bit de permissão inválido".into());
    }
    let mut perm = std::fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    let mode = perm.mode() ^ bit;
    perm.set_mode(mode);
    std::fs::set_permissions(path, perm).map_err(|e| e.to_string())?;
    Ok(mode & 0o777)
}

/// Valor de uma propriedade no idioma atual: "Pasta", "Sim" e o tipo com extensão ("Arquivo PDF").
pub fn shown_kind(pt: &str) -> String {
    match pt.strip_prefix("Arquivo ") {
        Some(ext) => tr("Arquivo {}").replace("{}", ext),
        None => tr(pt).to_string(),
    }
}

/// Valor de uma linha de propriedades no idioma atual. Só os textos do próprio arbor mudam: caminho, destino
/// de link e etiqueta de mídia são do usuário, mesmo quando coincidem com um termo da tabela ("Documentos").
pub fn shown_value(key: &str, value: &str) -> String {
    match key {
        "Tipo" => shown_kind(value),
        _ if is_own_text(key) => tr(value).to_string(),
        _ => value.to_string(),
    }
}

fn is_own_text(key: &str) -> bool {
    matches!(key, "Tipo" | "Repositório git" | "Somente leitura")
}

/// `.git` pode ser pasta (clone normal) ou arquivo (worktree e submódulo apontam para outro lugar).
pub fn is_repo(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(".git")).is_ok()
}

/// SHA-256 do arquivo em hexadecimal, lido em blocos para não carregar arquivos grandes na memória.
pub fn sha256(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(unix)]
fn attributes(meta: &std::fs::Metadata, out: &mut Vec<(String, String)>) {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mode = meta.permissions().mode();
    let bits: String = (0..9).rev().map(|i| if mode & (1 << i) == 0 { '-' } else { b"xwr"[i % 3] as char }).collect();
    out.push(("Permissões".into(), format!("{bits} ({:o})", mode & 0o777)));
    out.push(("Dono".into(), format!("uid {} · gid {}", meta.uid(), meta.gid())));
}

#[cfg(windows)]
fn attributes(meta: &std::fs::Metadata, out: &mut Vec<(String, String)>) {
    use std::os::windows::fs::MetadataExt;
    let a = meta.file_attributes();
    let names = [(0x2, "oculto"), (0x4, "sistema"), (0x20, "arquivo"), (0x800, "compactado"), (0x4000, "criptografado")];
    let set: Vec<&str> = names.iter().filter(|(bit, _)| a & bit != 0).map(|(_, n)| *n).collect();
    if !set.is_empty() {
        out.push(("Atributos".into(), set.join(", ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(p: &'a [(String, String)], k: &str) -> Option<&'a str> {
        p.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn so_os_textos_do_arbor_sao_traduzidos() {
        assert!(["Tipo", "Repositório git", "Somente leitura"].into_iter().all(is_own_text));
        // link para "Documentos" e música chamada "Hoje" aparecem como o usuário escreveu
        assert!(!["Destino", "Local", "Local original", "Título", "Artista"].into_iter().any(is_own_text));
    }

    #[test]
    fn arquivo_tem_tipo_tamanho_e_local() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("nota.txt");
        std::fs::write(&f, vec![b'a'; 2048]).unwrap();
        let p = props(&f);
        assert_eq!(get(&p, "Tipo"), Some("Arquivo TXT"));
        assert_eq!(get(&p, "Tamanho"), Some("2.0 KB (2.048 bytes)"));
        assert_eq!(get(&p, "Local"), Some(dir.path().to_string_lossy().as_ref()));
        assert_eq!(get(&p, "Somente leitura"), Some("Não"));
    }

    #[cfg(unix)]
    #[test]
    fn toggling_readonly_and_mode_bits_changes_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.txt");
        std::fs::write(&f, "x").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(toggle_readonly(&f), Ok(true));
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o444);
        assert_eq!(toggle_readonly(&f), Ok(false));
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(toggle_mode_bit(&f, 0o100), Ok(0o744));
        assert!(toggle_mode_bit(&f, 0o3).is_err());
    }

    #[test]
    fn pasta_sem_tamanho_e_caminho_inexistente_avisa() {
        let dir = tempfile::tempdir().unwrap();
        let p = props(dir.path());
        assert_eq!(get(&p, "Tipo"), Some("Pasta"));
        assert!(get(&p, "Tamanho").is_none());
        assert!(get(&props(&dir.path().join("x")), "Erro").is_some());
    }

    #[test]
    fn sha256_matches_the_known_digest_and_reports_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("abc.txt");
        std::fs::write(&f, "abc").unwrap();
        assert_eq!(sha256(&f).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(sha256(&dir.path().join("sumiu")).is_err());
    }
}
