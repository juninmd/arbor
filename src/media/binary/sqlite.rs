//! Bancos SQLite: as tabelas, índices, visões e gatilhos do esquema, lidos direto do formato do arquivo.
//! Só leitura, sem executar nada.

use crate::media::Preview;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Tetos contra arquivos enormes ou forjados (páginas que apontam em círculo).
const PAGES_MAX: usize = 2000;
const OBJECTS_MAX: usize = 300;
const RECORD_MAX: usize = 64 * 1024;

struct Db {
    file: File,
    page: usize,
    usable: usize,
    visited: usize,
}

fn varint(data: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    for i in 0..9 {
        let byte = *data.get(*at)?;
        *at += 1;
        if i == 8 {
            return Some((value << 8) | u64::from(byte));
        }
        value = (value << 7) | u64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            break;
        }
    }
    Some(value)
}

fn be(data: &[u8], at: usize, len: usize) -> Option<u64> {
    Some(data.get(at..at.checked_add(len)?)?.iter().fold(0, |v, &b| (v << 8) | u64::from(b)))
}

impl Db {
    fn page(&mut self, number: u64) -> Option<Vec<u8>> {
        self.visited += 1;
        if number == 0 || self.visited > PAGES_MAX {
            return None;
        }
        self.file.seek(SeekFrom::Start((number - 1).checked_mul(self.page as u64)?)).ok()?;
        let mut out = vec![0; self.page];
        self.file.read_exact(&mut out).ok()?;
        Some(out)
    }

    /// O registro de uma célula de folha, juntando as páginas de estouro.
    fn payload(&mut self, page: &[u8], cell: usize) -> Option<Vec<u8>> {
        let mut at = cell;
        let size = (varint(page, &mut at)?.min(RECORD_MAX as u64)) as usize;
        varint(page, &mut at)?;
        let max = self.usable.checked_sub(35)?;
        if size <= max {
            return page.get(at..at + size).map(<[u8]>::to_vec);
        }
        let min = (self.usable.checked_sub(12)? * 32 / 255).checked_sub(23)?;
        let chunk = self.usable.checked_sub(4)?;
        let mut local = min + size.saturating_sub(min) % chunk;
        if local > max {
            local = min;
        }
        let mut out = page.get(at..at + local)?.to_vec();
        let mut next = be(page, at + local, 4)?;
        while out.len() < size && next != 0 {
            let more = self.page(next)?;
            next = be(&more, 0, 4)?;
            let take = (size - out.len()).min(chunk);
            out.extend(more.get(4..4 + take)?);
        }
        Some(out)
    }

    /// Percorre a árvore do esquema (começa na página 1, depois do cabeçalho do arquivo).
    fn walk(&mut self, number: u64, depth: u8, rows: &mut Vec<Vec<String>>) -> Option<()> {
        if depth > 12 || rows.len() >= OBJECTS_MAX {
            return None;
        }
        let page = self.page(number)?;
        let base = if number == 1 { 100 } else { 0 };
        let kind = *page.get(base)?;
        let cells = be(&page, base + 3, 2)? as usize;
        let pointers = base + if kind == 0x05 { 12 } else { 8 };
        for i in 0..cells {
            let cell = be(&page, pointers + 2 * i, 2)? as usize;
            match kind {
                0x05 => {
                    self.walk(be(&page, cell, 4)?, depth + 1, rows);
                }
                0x0d => {
                    if let Some(row) = self.payload(&page, cell).and_then(|r| schema_row(&r)) {
                        if rows.len() < OBJECTS_MAX {
                            rows.push(row);
                        }
                    }
                }
                _ => return None,
            }
        }
        if kind == 0x05 {
            self.walk(be(&page, base + 8, 4)?, depth + 1, rows);
        }
        Some(())
    }
}

/// `sqlite_schema` é (type, name, tbl_name, rootpage, sql): devolve tipo, nome e definição.
fn schema_row(record: &[u8]) -> Option<Vec<String>> {
    let mut at = 0;
    let header = varint(record, &mut at)?.min(RECORD_MAX as u64) as usize;
    let mut types = Vec::new();
    while at < header && types.len() < 8 {
        types.push(varint(record, &mut at)?);
    }
    let mut body = header;
    let mut values = Vec::new();
    for t in types {
        let len = match t {
            0 | 8 | 9 => 0,
            1..=4 => t as usize,
            5 => 6,
            6 | 7 => 8,
            n if n >= 12 => ((n - 12) / 2).min(RECORD_MAX as u64) as usize,
            _ => return None,
        };
        let bytes = record.get(body..body.saturating_add(len).min(record.len()))?;
        values.push(if t >= 13 && t % 2 == 1 { String::from_utf8_lossy(bytes).into_owned() } else { String::new() });
        body = body.saturating_add(len);
    }
    let sql = values.get(4).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
    Some(vec![values.first()?.clone(), values.get(1)?.clone(), sql])
}

pub fn preview(path: &Path) -> Option<Preview> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 100];
    file.read_exact(&mut header).ok()?;
    if !header.starts_with(b"SQLite format 3\0") {
        return None;
    }
    let page = match be(&header, 16, 2)? {
        1 => 65536,
        n if n >= 512 && n.is_power_of_two() => n as usize,
        _ => return None,
    };
    let usable = page - usize::from(header[20]);
    let mut db = Db { file, page, usable, visited: 0 };
    let mut rows = Vec::new();
    db.walk(1, 0, &mut rows);
    // índices automáticos não têm definição: só poluem
    rows.retain(|r| !r[1].starts_with("sqlite_autoindex"));
    rows.sort_by(|a, b| (a[0] != "table", &a[0], &a[1]).cmp(&(b[0] != "table", &b[0], &b[1])));
    if rows.is_empty() {
        return Some(Preview::Text { content: crate::i18n::tr("Banco SQLite sem tabelas").to_string(), truncated: false });
    }
    rows.insert(0, ["Tipo", "Nome", "Definição"].map(|t| crate::i18n::tr(t).to_string()).to_vec());
    crate::media::format::table(rows, 0, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_do_sqlite() {
        let mut at = 0;
        assert_eq!(varint(&[0x81, 0x00], &mut at), Some(128));
        assert_eq!(at, 2);
        assert_eq!(varint(&[0x81], &mut 0), None, "cortado");
    }

    /// Um banco de uma página, montado à mão como o formato descreve.
    #[test]
    fn le_o_esquema() {
        let sql = "CREATE TABLE   pessoas(nome TEXT)";
        let fields = ["table", "pessoas", "pessoas"];
        let mut types: Vec<u8> = fields.iter().map(|f| (13 + 2 * f.len()) as u8).collect();
        types.push(1);
        types.push((13 + 2 * sql.len()) as u8);
        let mut record = vec![types.len() as u8 + 1];
        record.extend(&types);
        fields.iter().for_each(|f| record.extend(f.as_bytes()));
        record.push(2);
        record.extend(sql.as_bytes());
        let mut cell = vec![record.len() as u8, 1];
        cell.extend(&record);
        let mut page = vec![0u8; 512];
        page[..16].copy_from_slice(b"SQLite format 3\0");
        page[16] = 2;
        let at = 512 - cell.len();
        page[at..].copy_from_slice(&cell);
        page[100] = 0x0d;
        page[104] = 1;
        page[108..110].copy_from_slice(&(at as u16).to_be_bytes());
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.db");
        std::fs::write(&p, &page).unwrap();
        let Some(Preview::Table { rows, .. }) = preview(&p) else { panic!("tabela") };
        assert_eq!(rows, [["table", "pessoas", "CREATE TABLE pessoas(nome TEXT)"]]);
        // página interna apontando para si mesma: termina
        page[100] = 0x05;
        page[108..112].copy_from_slice(&1u32.to_be_bytes());
        std::fs::write(&p, &page).unwrap();
        assert!(preview(&p).is_some());
    }
}
