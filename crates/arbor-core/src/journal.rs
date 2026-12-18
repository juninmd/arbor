//! Diário de uma cópia grande, para retomar depois de uma queda: um arquivo de texto só de acréscimo, uma linha por
//! registro (`crc32<TAB>tipo<TAB>campos`). Uma linha com soma errada, e tudo depois dela, é ignorada na leitura:
//! um registro cortado por queda de energia não é confiado.
//!
//! * `M pasta`: pasta a criar. `F origem destino`: arquivo a copiar (o plano, gravado e sincronizado antes do 1º byte).
//! * `D n`: o arquivo de índice `n` terminou. O diário é apagado quando a cópia acaba, com sucesso, erro ou cancelamento;
//!   só uma queda o deixa para trás.

use std::collections::HashSet;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Planos menores que isto não valem o custo do diário.
pub const MIN_FILES: usize = 50;
pub const MIN_BYTES: u64 = 64 << 20;

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

fn line(kind: char, fields: &[&str]) -> String {
    let body = format!("{kind}\t{}", fields.iter().map(|f| esc(f)).collect::<Vec<_>>().join("\t"));
    format!("{:08x}\t{body}\n", crc32(body.as_bytes()))
}

pub struct Journal {
    path: PathBuf,
    out: BufWriter<fs::File>,
    since_flush: usize,
}

impl Journal {
    /// Grava o plano e o sincroniza no disco antes de devolver.
    pub fn create(dir: &Path, dirs: &[PathBuf], files: &[(PathBuf, PathBuf)]) -> io::Result<Journal> {
        fs::create_dir_all(dir)?;
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = dir.join(format!("{ms}-{}.job", std::process::id()));
        let file = fs::File::create_new(&path)?;
        let mut out = BufWriter::new(file);
        for d in dirs {
            out.write_all(line('M', &[&d.to_string_lossy()]).as_bytes())?;
        }
        for (from, to) in files {
            out.write_all(line('F', &[&from.to_string_lossy(), &to.to_string_lossy()]).as_bytes())?;
        }
        out.flush()?;
        out.get_ref().sync_all()?;
        Ok(Journal { path, out, since_flush: 0 })
    }

    pub fn mark_done(&mut self, index: usize) {
        let _ = self.out.write_all(line('D', &[&index.to_string()]).as_bytes());
        self.since_flush += 1;
        if self.since_flush >= 32 {
            let _ = self.out.flush();
            self.since_flush = 0;
        }
    }

    /// A cópia acabou: não há o que retomar.
    pub fn finish(self) {
        let path = self.path.clone();
        drop(self);
        let _ = fs::remove_file(path);
    }
}

#[derive(Debug, PartialEq)]
pub struct Pending {
    pub path: PathBuf,
    pub dirs: Vec<PathBuf>,
    pub files: Vec<(PathBuf, PathBuf)>,
    pub done: HashSet<usize>,
}

impl Pending {
    pub fn remaining(&self) -> usize {
        self.files.len() - self.done.len().min(self.files.len())
    }
}

pub fn parse(path: &Path, text: &str) -> Pending {
    let mut p = Pending { path: path.to_path_buf(), dirs: vec![], files: vec![], done: HashSet::new() };
    for l in text.lines() {
        let Some((crc, body)) = l.split_once('\t') else { break };
        if u32::from_str_radix(crc, 16).ok() != Some(crc32(body.as_bytes())) {
            break;
        }
        let mut f = body.split('\t');
        match (f.next(), f.next(), f.next()) {
            (Some("M"), Some(d), None) => p.dirs.push(PathBuf::from(unesc(d))),
            (Some("F"), Some(a), Some(b)) => p.files.push((PathBuf::from(unesc(a)), PathBuf::from(unesc(b)))),
            (Some("D"), Some(n), None) => p.done.extend(n.parse::<usize>()),
            _ => break,
        }
    }
    p
}

pub fn read(path: &Path) -> io::Result<Pending> {
    Ok(parse(path, &String::from_utf8_lossy(&fs::read(path)?)))
}

/// Diários deixados por cópias que não terminaram (o mais antigo primeiro). Os vazios ou ilegíveis são apagados.
pub fn interrupted(dir: &Path) -> Vec<Pending> {
    let mut found: Vec<Pending> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "job"))
        .filter_map(|p| match read(&p) {
            Ok(j) if j.remaining() > 0 => Some(j),
            _ => {
                let _ = fs::remove_file(&p);
                None
            }
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plano_e_progresso_voltam_iguais() {
        let d = tempfile::tempdir().unwrap();
        let files = vec![(PathBuf::from("/a/x\ty"), PathBuf::from("/b/x\ty")), (PathBuf::from("/a/z"), PathBuf::from("/b/z"))];
        let mut j = Journal::create(d.path(), &[PathBuf::from("/b")], &files).unwrap();
        j.mark_done(0);
        drop(j);
        let found = interrupted(d.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].files, files);
        assert_eq!(found[0].dirs, [PathBuf::from("/b")]);
        assert_eq!(found[0].remaining(), 1, "o arquivo 0 já terminou");
    }

    #[test]
    fn terminar_apaga_o_diario() {
        let d = tempfile::tempdir().unwrap();
        let j = Journal::create(d.path(), &[], &[(PathBuf::from("a"), PathBuf::from("b"))]).unwrap();
        j.finish();
        assert!(interrupted(d.path()).is_empty());
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[test]
    fn linha_cortada_ou_adulterada_para_a_leitura() {
        let good = line('F', &["a", "b"]);
        let bad = good.replacen("a\tb", "a\tc", 1);
        let text = format!("{good}{}{bad}{}", line('D', &["0"]), line('D', &["1"]));
        let p = parse(Path::new("x"), &text);
        assert_eq!(p.files.len(), 1);
        assert_eq!(p.done, HashSet::from([0]), "nada depois da linha ruim é confiado");
        let torn = &good[..good.len() - 4];
        assert!(parse(Path::new("x"), torn).files.is_empty());
    }

    #[test]
    fn caminho_com_retorno_de_carro_volta_igual() {
        let d = tempfile::tempdir().unwrap();
        let files = vec![(PathBuf::from("/a/x\ry"), PathBuf::from("/b/fim\r")), (PathBuf::from("/a/z"), PathBuf::from("/b/z"))];
        let mut j = Journal::create(d.path(), &[], &files).unwrap();
        j.mark_done(0);
        drop(j);
        let found = interrupted(d.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].files, files);
        assert_eq!(found[0].done, HashSet::from([0]));
    }

    #[test]
    fn crc_conhecido() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
