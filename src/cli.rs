//! Linha de comando sem janela: `arbor --json ls [pasta] [--all]` imprime um objeto JSON por linha.
//! Para scripts e integrações; usa o mesmo listador da interface (ordem natural, mesmos metadados).

use arbor_core::entry::{Entry, Sort};
use arbor_core::scan::scan_all;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

/// Argumentos já validados de `--json ls`.
#[derive(Debug, PartialEq)]
struct Ls {
    dir: PathBuf,
    all: bool,
}

/// `None` se os argumentos não são de CLI (a interface abre); `Some(Err)` se são mas estão errados.
fn parse(args: &[OsString]) -> Option<Result<Ls, ()>> {
    if args.first().and_then(|a| a.to_str()) != Some("--json") {
        return None;
    }
    if args.get(1).and_then(|a| a.to_str()) != Some("ls") {
        return Some(Err(()));
    }
    let (mut dir, mut all) = (None, false);
    for a in &args[2..] {
        match a.to_str() {
            Some("--all") => all = true,
            Some(f) if f.starts_with("--") => return Some(Err(())),
            _ if dir.is_none() => dir = Some(PathBuf::from(a)),
            _ => return Some(Err(())),
        }
    }
    Some(Ok(Ls { dir: dir.unwrap_or_else(|| PathBuf::from(".")), all }))
}

const USAGE: &str = "\
uso: arbor [pasta ou arquivo] [--new-window]
     arbor --json ls [pasta] [--all]
     arbor --help | --version";

/// Opções que não abrem a janela. Uma desconhecida é erro: antes virava uma aba nova na janela aberta.
fn option(args: &[OsString]) -> Option<Result<String, String>> {
    args.iter().map_while(|a| a.to_str()).find(|a| a.starts_with('-')).and_then(|a| match a {
        "--help" | "-h" => Some(Ok(USAGE.into())),
        "--version" | "-V" => Some(Ok(format!("arbor {}", crate::update::CURRENT))),
        "--new-window" | "--json" => None,
        a => Some(Err(format!("opção desconhecida: {a}\n{USAGE}"))),
    })
}

/// `Some(código de saída)` quando os argumentos eram de CLI (o app não abre janela); `None` segue para a interface.
pub fn run(args: &[OsString]) -> Option<i32> {
    match option(args) {
        Some(Ok(text)) => {
            println!("{text}");
            return Some(0);
        }
        Some(Err(text)) => {
            eprintln!("{text}");
            return Some(2);
        }
        None => {}
    }
    let Ls { dir, all } = match parse(args)? {
        Ok(ls) => ls,
        Err(()) => {
            eprintln!("uso: arbor --json ls [pasta] [--all]");
            return Some(2);
        }
    };
    let snap = scan_all(&dir, Sort::default());
    if let Some(e) = snap.error {
        eprintln!("{e}");
        return Some(1);
    }
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let written =
        snap.entries.iter().filter(|e| all || !e.hidden).try_for_each(|e| writeln!(out, "{}", entry_json(e))).and_then(|()| out.flush());
    match written {
        // Pipe fechado (`| head`) não é erro nosso; disco cheio e afins são.
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            eprintln!("{e}");
            Some(1)
        }
        _ => Some(0),
    }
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

    fn s(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn so_assume_argumentos_de_cli() {
        assert!(parse(&s(&[])).is_none());
        assert!(parse(&s(&["/tmp"])).is_none(), "um caminho abre a janela");
    }

    #[test]
    fn help_answers_and_an_unknown_option_never_opens_a_window() {
        assert!(option(&s(&["--help"])).unwrap().unwrap().contains("--new-window"));
        assert!(option(&s(&["-V"])).unwrap().unwrap().starts_with("arbor "));
        assert!(option(&s(&["--bogus"])).unwrap().unwrap_err().contains("--bogus"));
        for opens in [&[][..], &["/tmp"], &["--new-window", "/tmp"], &["--json", "ls", "--all"]] {
            assert!(option(&s(opens)).is_none(), "{opens:?}");
        }
    }

    #[test]
    fn parser_e_estrito() {
        assert_eq!(parse(&s(&["--json", "ls"])), Some(Ok(Ls { dir: ".".into(), all: false })));
        assert_eq!(parse(&s(&["--json", "ls", "/x", "--all"])), Some(Ok(Ls { dir: "/x".into(), all: true })));
        for bad in [
            &["--json"][..],
            &["--json", "foo"],
            &["--json", "ls", ".", "--bogus"],
            &["--json", "ls", ".", "extra"],
            &["--json", "ls", "--al"],
        ] {
            assert_eq!(parse(&s(bad)), Some(Err(())), "{bad:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn caminho_nao_utf8_nao_vira_erro_de_uso() {
        use std::os::unix::ffi::OsStringExt;
        let args = vec![OsString::from("--json"), OsString::from("ls"), OsString::from_vec(vec![b'/', 0xff])];
        assert_eq!(parse(&args), Some(Ok(Ls { dir: PathBuf::from(OsString::from_vec(vec![b'/', 0xff])), all: false })));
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
