//! Linha de comando sem janela: `arbor --json ls [pasta] [--all]` imprime um objeto JSON por linha.
//! Para scripts e integrações; usa o mesmo listador da interface (ordem natural, mesmos metadados).

use arbor_core::entry::{Entry, Sort};
use arbor_core::scan::scan_all;
use std::io::Write;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// `Some(código de saída)` quando os argumentos eram de CLI (o app não abre janela); `None` segue para a interface.
pub fn run(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some("--json") {
        return None;
    }
    if args.get(1).map(String::as_str) != Some("ls") {
        eprintln!("uso: arbor --json ls [pasta] [--all]");
        return Some(2);
    }
    let all = args.iter().any(|a| a == "--all");
    let dir = args[2..].iter().find(|a| !a.starts_with("--")).map_or(".", String::as_str);
    let snap = scan_all(Path::new(dir), Sort::default());
    if let Some(e) = snap.error {
        eprintln!("{e}");
        return Some(1);
    }
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for e in snap.entries.iter().filter(|e| all || !e.hidden) {
        // Pipe fechado (`| head`) não é erro nosso.
        if writeln!(out, "{}", entry_json(e)).is_err() {
            break;
        }
    }
    let _ = out.flush();
    Some(0)
}

fn entry_json(e: &Entry) -> serde_json::Value {
    let kind = if e.is_link {
        "link"
    } else if e.is_dir {
        "dir"
    } else {
        "file"
    };
    let modified = e.modified.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs());
    serde_json::json!({
        "name": e.name,
        "path": e.path.to_string_lossy(),
        "kind": kind,
        "size": e.size,
        "modified": modified,
        "hidden": e.hidden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn so_assume_argumentos_de_cli() {
        assert!(run(&s(&[])).is_none());
        assert!(run(&s(&["/tmp"])).is_none(), "um caminho abre a janela");
    }

    #[test]
    fn json_tem_tipo_tamanho_e_nome_com_unicode() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ação é 1.txt"), "abc").unwrap();
        std::fs::create_dir(d.path().join("pasta")).unwrap();
        let snap = scan_all(d.path(), Sort::default());
        let v: Vec<_> = snap.entries.iter().map(entry_json).collect();
        let file = v.iter().find(|x| x["kind"] == "file").unwrap();
        assert_eq!(file["name"], "ação é 1.txt");
        assert_eq!(file["size"], 3);
        assert!(file["modified"].is_u64());
        assert!(v.iter().any(|x| x["kind"] == "dir" && x["size"] == 0));
    }
}
