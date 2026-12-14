//! Pilha de "desfazer" gravada em disco, para o Ctrl+Z valer depois de fechar e reabrir o arbor.
//!
//! Texto simples, uma operação por linha: `segundos<TAB>tipo<TAB>caminho<TAB>caminho...`, com `\`, tab e quebra de
//! linha escapados. Pares (mover, renomear) vêm achatados: origem, destino, origem, destino... Linhas que não
//! entendemos, com caminho que não é UTF-8 ou mais velhas que `MAX_AGE` ficam de fora: desfazer depois de muito
//! tempo mexeria em arquivos que o usuário já pode ter trocado.

use crate::ops::Undo;
use std::path::PathBuf;
use std::time::Duration;

/// Quantas operações ficam no disco.
pub const KEEP: usize = 20;
/// Idade máxima de uma operação gravada.
pub const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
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

fn paths(list: &[PathBuf]) -> Option<Vec<String>> {
    list.iter().map(|p| p.to_str().map(esc)).collect()
}

fn pairs(list: &[(PathBuf, PathBuf)]) -> Option<Vec<String>> {
    let mut out = Vec::with_capacity(list.len() * 2);
    for (a, b) in list {
        out.push(esc(a.to_str()?));
        out.push(esc(b.to_str()?));
    }
    Some(out)
}

/// Uma linha para `undo`, gravada com a hora `at` (segundos desde 1970); `None` se algum caminho não é UTF-8.
pub fn encode_one(undo: &Undo, at: u64) -> Option<String> {
    let (kind, fields) = match undo {
        Undo::Created(p) => ("C", paths(p)?),
        Undo::Trashed(p) => ("T", paths(p)?),
        Undo::Moved(p) => ("M", pairs(p)?),
        Undo::Renamed(p) => ("R", pairs(p)?),
    };
    Some(std::iter::once(at.to_string()).chain(std::iter::once(kind.to_string())).chain(fields).collect::<Vec<_>>().join("\t"))
}

/// O arquivo inteiro para as últimas `KEEP` operações (a mais velha primeiro).
pub fn encode(entries: &[(Undo, u64)]) -> String {
    let lines: Vec<String> = entries.iter().filter_map(|(u, at)| encode_one(u, *at)).collect();
    let skip = lines.len().saturating_sub(KEEP);
    lines[skip..].iter().map(|l| format!("{l}\n")).collect()
}

fn decode_line(line: &str) -> Option<(Undo, u64)> {
    let mut f = line.split('\t');
    let at: u64 = f.next()?.parse().ok()?;
    let kind = f.next()?;
    let list: Vec<PathBuf> = f.map(|s| PathBuf::from(unesc(s))).collect();
    if list.is_empty() {
        return None;
    }
    let to_pairs = |l: Vec<PathBuf>| -> Option<Vec<(PathBuf, PathBuf)>> {
        l.len().is_multiple_of(2).then(|| l.chunks(2).map(|c| (c[0].clone(), c[1].clone())).collect())
    };
    let undo = match kind {
        "C" => Undo::Created(list),
        "T" => Undo::Trashed(list),
        "M" => Undo::Moved(to_pairs(list)?),
        "R" => Undo::Renamed(to_pairs(list)?),
        _ => return None,
    };
    Some((undo, at))
}

/// Lê o arquivo, descartando linhas ilegíveis e operações mais velhas que `MAX_AGE` em relação a `now`.
pub fn decode(text: &str, now: u64) -> Vec<(Undo, u64)> {
    let mut out: Vec<_> = text.lines().filter_map(decode_line).filter(|(_, at)| *at <= now && now - *at <= MAX_AGE.as_secs()).collect();
    let skip = out.len().saturating_sub(KEEP);
    out.drain(..skip);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn ida_e_volta_de_todos_os_tipos() {
        let all = vec![
            (Undo::Created(vec![p("/a/b"), p("/a/c")]), 100),
            (Undo::Trashed(vec![p("/x/y z.txt")]), 101),
            (Undo::Moved(vec![(p("/a/1"), p("/b/1")), (p("/a/2"), p("/b/2"))]), 102),
            (Undo::Renamed(vec![(p("/a/velho"), p("/a/novo"))]), 103),
        ];
        assert_eq!(decode(&encode(&all), 200), all);
    }

    #[test]
    fn nomes_com_tab_quebra_e_barra_sobrevivem() {
        let u = Undo::Trashed(vec![p("/a/com\ttab"), p("/a/com\nquebra"), p("/a/barra\\n")]);
        let text = encode(&[(u.clone(), 5)]);
        assert_eq!(text.lines().count(), 1, "uma operação, uma linha");
        assert_eq!(decode(&text, 6), vec![(u, 5)]);
    }

    #[test]
    fn descarta_o_velho_o_futuro_e_o_ilegivel() {
        let velho = MAX_AGE.as_secs() + 1;
        let text = format!(
            "1\tT\t/velho\n{}\tT\t/ok\n{}\tT\t/futuro\nlixo\n5\tX\t/tipo-desconhecido\n7\tM\t/impar\n8\tT\n",
            velho,
            velho * 2 + 10
        );
        let got = decode(&text, velho + 1);
        assert_eq!(got, vec![(Undo::Trashed(vec![p("/ok")]), velho)]);
    }

    #[test]
    fn guarda_so_as_ultimas() {
        let all: Vec<_> = (0..KEEP as u64 + 5).map(|i| (Undo::Created(vec![p(&format!("/f{i}"))]), i)).collect();
        let got = decode(&encode(&all), KEEP as u64 + 10);
        assert_eq!(got.len(), KEEP);
        assert_eq!(got[0].1, 5);
        assert_eq!(got.last().unwrap().1, KEEP as u64 + 4);
    }

    #[cfg(unix)]
    #[test]
    fn caminho_que_nao_e_utf8_nao_e_gravado() {
        use std::os::unix::ffi::OsStrExt;
        let feio = PathBuf::from(std::ffi::OsStr::from_bytes(b"/a/\xff"));
        assert_eq!(encode_one(&Undo::Trashed(vec![feio]), 1), None);
    }
}
