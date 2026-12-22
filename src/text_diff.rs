//! Diff de texto entre dois arquivos, no formato do `git diff`: trechos com contexto, linhas removidas e adicionadas.
//! Só cálculo e leitura, sempre fora da thread da interface; a tela fica em `view/diff_view.rs`.

use arbor_core::materialize;
use similar::{DiffOp, TextDiff as Lines};
use std::path::Path;
use std::time::Duration;

/// Maior arquivo comparado na prévia; acima disso, só na ferramenta externa.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Linhas guardadas para mostrar; o resto só entra na contagem.
pub const MAX_ROWS: usize = 50_000;
/// Uma linha de arquivo minificado não pode alargar a tela sem fim.
const MAX_COLS: usize = 1000;
/// Linhas iguais em volta de cada mudança, como no git.
const CONTEXT: usize = 3;
/// Arquivos muito diferentes: depois disso o resultado é aproximado, mas continua correto.
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Same,
    Removed,
    Added,
}

/// Uma linha da tela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// Começo de um trecho: `@@ -1,3 +1,4 @@`.
    Hunk(String),
    /// `old` e `new` são os números da linha em cada lado (a partir de 1).
    Line { kind: Kind, old: Option<usize>, new: Option<usize>, text: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub rows: Vec<Row>,
    pub added: usize,
    pub removed: usize,
    /// Colunas da linha mais larga e dígitos do maior número de linha, para a largura da tela.
    pub cols: usize,
    pub digits: usize,
    /// Passou de `MAX_ROWS`: o fim ficou de fora.
    pub cut: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Identical,
    /// As linhas são iguais; mudam só quebras de linha, codificação ou BOM.
    OnlyEncoding,
    Changed(Diff),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Pelo menos um dos dois é binário.
    NotText,
    TooBig,
    Io(String),
}

pub fn load(old: &Path, new: &Path) -> Result<Outcome, Failure> {
    let (a, b) = (read(old)?, read(new)?);
    let (Some(ta), Some(tb)) = (crate::media::decode_text(old, &a), crate::media::decode_text(new, &b)) else {
        return Err(Failure::NotText);
    };
    if a == b {
        return Ok(Outcome::Identical);
    }
    Ok(compare(&ta, &tb).map_or(Outcome::OnlyEncoding, Outcome::Changed))
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    use std::io::Read;
    let io = |e: std::io::Error| Failure::Io(e.to_string());
    let real = materialize::real(path).map_err(|e| Failure::Io(e.to_string()))?;
    let mut bytes = Vec::new();
    std::fs::File::open(real).map_err(io)?.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(io)?;
    // binário grande continua sendo "não é texto": a prévia comum sabe mostrá-lo
    if bytes.len() as u64 > MAX_BYTES {
        return Err(if bytes[..8192].contains(&0) { Failure::NotText } else { Failure::TooBig });
    }
    Ok(bytes)
}

/// `None` quando todas as linhas são iguais.
pub fn compare(old: &str, new: &str) -> Option<Diff> {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let lines = Lines::configure().timeout(TIMEOUT).diff_slices(&a, &b);
    let mut diff = Diff { rows: vec![], added: 0, removed: 0, cols: 0, digits: a.len().max(b.len()).max(1).to_string().len(), cut: false };
    for group in lines.grouped_ops(CONTEXT) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else { continue };
        let old_range = first.old_range().start..last.old_range().end;
        let new_range = first.new_range().start..last.new_range().end;
        if diff.rows.len() < MAX_ROWS {
            diff.rows.push(Row::Hunk(format!("@@ -{} +{} @@", span(old_range), span(new_range))));
        }
        for op in group {
            let (o, n) = (op.old_range(), op.new_range());
            if matches!(op, DiffOp::Equal { .. }) {
                diff.push(Kind::Same, &a[o.clone()], Some(o.start), Some(n.start));
            } else {
                diff.removed += o.len();
                diff.added += n.len();
                diff.push(Kind::Removed, &a[o.clone()], Some(o.start), None);
                diff.push(Kind::Added, &b[n.clone()], None, Some(n.start));
            }
        }
    }
    (diff.added + diff.removed > 0).then_some(diff)
}

impl Diff {
    fn push(&mut self, kind: Kind, lines: &[&str], old: Option<usize>, new: Option<usize>) {
        let shown = lines.len().min(MAX_ROWS.saturating_sub(self.rows.len()));
        self.cut |= shown < lines.len();
        for (i, line) in lines[..shown].iter().enumerate() {
            let text = printable(line);
            self.cols = self.cols.max(columns(&text));
            self.rows.push(Row::Line { kind, old: old.map(|o| o + i + 1), new: new.map(|n| n + i + 1), text });
        }
    }
}

/// `início,quantidade` como o git escreve: sem a quantidade quando é 1, e a linha anterior quando é 0.
fn span(r: std::ops::Range<usize>) -> String {
    match r.len() {
        0 => format!("{},0", r.start),
        1 => format!("{}", r.start + 1),
        n => format!("{},{n}", r.start + 1),
    }
}

/// Tabulação vira espaços; outros controles (que poderiam quebrar a linha na tela) viram `·`.
fn printable(line: &str) -> String {
    let mut out: String = line.replace('\t', "    ").chars().take(MAX_COLS + 1).collect();
    if out.chars().count() > MAX_COLS {
        out.truncate(out.char_indices().nth(MAX_COLS - 1).map_or(out.len(), |(i, _)| i));
        out.push('…');
    }
    out.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { '·' } else { c }).collect()
}

/// Largura aproximada em colunas: ideogramas e emoji ocupam duas.
fn columns(line: &str) -> usize {
    line.chars().map(|c| if (c as u32) < 0x1100 || ('\u{2000}'..='\u{2bff}').contains(&c) { 1 } else { 2 }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(d: &Diff) -> Vec<String> {
        let show = |r: &Row| match r {
            Row::Hunk(h) => h.clone(),
            Row::Line { kind: Kind::Same, text, .. } => format!(" {text}"),
            Row::Line { kind: Kind::Removed, text, .. } => format!("-{text}"),
            Row::Line { kind: Kind::Added, text, .. } => format!("+{text}"),
        };
        d.rows.iter().map(show).collect()
    }

    #[test]
    fn sai_igual_ao_git_diff() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n";
        let new = "1\n2\n3\n4\ncinco\n6\n7\n8\n9\n10\n11\n12\n13\n";
        let d = compare(old, new).unwrap();
        let want = "@@ -2,7 +2,7 @@| 2| 3| 4|-5|+cinco| 6| 7| 8|@@ -10,3 +10,4 @@| 10| 11| 12|+13";
        assert_eq!(rows(&d).join("|"), want);
        assert_eq!((d.added, d.removed, d.cut), (2, 1, false));
        let number = |i: usize| match &d.rows[i] {
            Row::Line { old, new, .. } => (*old, *new),
            Row::Hunk(_) => panic!("esperava uma linha"),
        };
        assert_eq!([number(4), number(5)], [(Some(5), None), (None, Some(5))], "cada lado só numera as próprias linhas");
        assert_eq!(number(12), (Some(12), Some(12)));
    }

    #[test]
    fn mudancas_distantes_viram_trechos_separados() {
        let old: String = (1..=40).map(|i| format!("{i}\n")).collect();
        let new = old.replace("\n3\n", "\ntres\n").replace("\n38\n", "\n");
        let d = compare(&old, &new).unwrap();
        let hunks: Vec<_> = rows(&d).into_iter().filter(|r| r.starts_with("@@")).collect();
        assert_eq!(hunks, ["@@ -1,6 +1,6 @@", "@@ -35,6 +35,5 @@"]);
    }

    #[test]
    fn arquivo_vazio_e_linhas_estranhas() {
        let d = compare("", "a\tb\u{7}\n日本\n").unwrap();
        assert_eq!(rows(&d), ["@@ -0,0 +1,2 @@", "+a    b·", "+日本"]);
        let long = "x".repeat(MAX_COLS * 3);
        let d = compare("", &long).unwrap();
        assert_eq!(d.cols, MAX_COLS, "linha minificada é encurtada");
        assert!(rows(&d)[1].ends_with('…'));
        assert_eq!(compare("a\nb", "a\nb\n"), None);
    }

    #[test]
    fn diff_enorme_corta_a_tela_mas_conta_tudo() {
        let new: String = (0..MAX_ROWS + 500).map(|i| format!("{i}\n")).collect();
        let d = compare("", &new).unwrap();
        assert!(d.cut);
        assert_eq!(d.added, MAX_ROWS + 500);
        assert_eq!(d.rows.len(), MAX_ROWS);
    }

    #[test]
    fn le_do_disco_e_distingue_cada_caso() {
        let dir = tempfile::tempdir().unwrap();
        let w = |n: &str, b: &[u8]| {
            let p = dir.path().join(n);
            std::fs::write(&p, b).unwrap();
            p
        };
        let a = w("a.txt", b"um\ndois\n");
        assert_eq!(load(&a, &w("b.txt", b"um\ndois\n")), Ok(Outcome::Identical));
        assert_eq!(load(&a, &w("c.txt", b"um\r\ndois\r\n")), Ok(Outcome::OnlyEncoding), "CRLF não pinta o arquivo todo");
        assert!(matches!(load(&a, &w("d.txt", b"um\ntres\n")), Ok(Outcome::Changed(d)) if (d.added, d.removed) == (1, 1)));
        assert!(matches!(load(&a, &w("vazio.txt", b"")), Ok(Outcome::Changed(d)) if d.removed == 2));
        assert_eq!(load(&a, &w("e.bin", &[0, 1, 2])), Err(Failure::NotText));
        let mut big = vec![b'x'; MAX_BYTES as usize + 1];
        assert_eq!(load(&a, &w("grande.txt", &big)), Err(Failure::TooBig));
        big[0] = 0;
        assert_eq!(load(&a, &w("grande.bin", &big)), Err(Failure::NotText), "binário grande cai na prévia comum");
        assert!(matches!(load(&a, &dir.path().join("sumiu.txt")), Err(Failure::Io(_))));
    }
}
