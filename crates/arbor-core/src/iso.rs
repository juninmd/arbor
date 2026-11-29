//! Leitor mínimo de ISO 9660 (só leitura): lista a árvore e dá a posição de cada arquivo. Usa os nomes longos do
//! Joliet quando o disco os tem; Rock Ridge e imagens de várias sessões ficam de fora.
//!
//! Imagem malformada vira erro, nunca pânico nem laço: profundidade, quantidade de itens e extensões são limitadas
//! e conferidas contra o tamanho do arquivo.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SECTOR: u64 = 2048;
const MAX_DEPTH: usize = 64;
const MAX_ITEMS: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Caminho interno com `/`.
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub extent: u64,
    pub modified: Option<SystemTime>,
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("ISO inválida: {msg}"))
}

fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn read_at(f: &mut File, sector: u64, len: u64, total: u64) -> io::Result<Vec<u8>> {
    let start = sector.checked_mul(SECTOR).ok_or_else(|| bad("posição"))?;
    if start.checked_add(len).is_none_or(|end| end > total) {
        return Err(bad("extensão fora da imagem"));
    }
    let mut buf = vec![0u8; len as usize];
    f.seek(SeekFrom::Start(start))?;
    f.read_exact(&mut buf)?;
    Ok(buf)
}

fn date(rec: &[u8]) -> Option<SystemTime> {
    let (y, m, d) = (rec[18] as i64 + 1900, rec[19] as u32, rec[20] as u32);
    let days =
        chrono::NaiveDate::from_ymd_opt(y as i32, m, d)?.signed_duration_since(chrono::NaiveDate::from_ymd_opt(1970, 1, 1)?).num_days();
    let secs = days * 86400 + rec[21] as i64 * 3600 + rec[22] as i64 * 60 + rec[23] as i64;
    u64::try_from(secs).ok().map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

fn name_of(raw: &[u8], joliet: bool) -> String {
    let mut s = if joliet {
        let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    };
    if let Some(i) = s.rfind(';') {
        s.truncate(i);
    }
    if s.ends_with('.') && s.len() > 1 {
        s.pop();
    }
    s
}

/// Segmentos de nome seguros: nada de `/`, `\`, `..` (a imagem não escolhe onde o arquivo vai parar).
fn safe(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

pub fn read_index(file: &mut File) -> io::Result<Vec<Item>> {
    let total = file.metadata()?.len();
    let mut root = None;
    let mut joliet = false;
    for n in 16..64u64 {
        let Ok(vd) = read_at(file, n, SECTOR, total) else { break };
        if &vd[1..6] != b"CD001" {
            return Err(bad("sem CD001"));
        }
        match vd[0] {
            255 => break,
            1 if root.is_none() => root = Some(vd[156..190].to_vec()),
            2 if matches!(&vd[88..91], b"%/@" | b"%/C" | b"%/E") => {
                root = Some(vd[156..190].to_vec());
                joliet = true;
            }
            _ => {}
        }
    }
    let root = root.ok_or_else(|| bad("sem descritor primário"))?;
    let mut out = Vec::new();
    walk(file, total, joliet, u32le(&root, 2) as u64, u32le(&root, 10) as u64, "", 0, &mut out)?;
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk(f: &mut File, total: u64, joliet: bool, extent: u64, size: u64, prefix: &str, depth: usize, out: &mut Vec<Item>) -> io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(bad("pastas demais aninhadas"));
    }
    let data = read_at(f, extent, size, total)?;
    let mut pos = 0usize;
    while pos < data.len() {
        let len = data[pos] as usize;
        if len == 0 {
            // O registro não atravessa setores: o resto do setor é enchimento.
            pos = (pos / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let rec = data.get(pos..pos + len).filter(|r| r.len() >= 34).ok_or_else(|| bad("registro cortado"))?;
        pos += len;
        let name_len = rec[32] as usize;
        let Some(raw) = rec.get(33..33 + name_len) else { return Err(bad("nome cortado")) };
        if raw == [0] || raw == [1] {
            continue;
        }
        let name = name_of(raw, joliet);
        if !safe(&name) {
            continue;
        }
        if out.len() >= MAX_ITEMS {
            return Err(bad("itens demais"));
        }
        let (is_dir, ext, sz) = (rec[25] & 2 != 0, u32le(rec, 2) as u64, u32le(rec, 10) as u64);
        let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        out.push(Item { path: path.clone(), is_dir, size: if is_dir { 0 } else { sz }, extent: ext, modified: date(rec) });
        if is_dir {
            walk(f, total, joliet, ext, sz, &path, depth + 1, out)?;
        }
    }
    Ok(())
}

/// Leitor do conteúdo de um arquivo da imagem.
pub fn open_item<'a>(file: &'a mut File, item: &Item) -> io::Result<impl Read + 'a> {
    let total = file.metadata()?.len();
    let start = item.extent.checked_mul(SECTOR).ok_or_else(|| bad("posição"))?;
    if start.checked_add(item.size).is_none_or(|end| end > total) {
        return Err(bad("arquivo fora da imagem"));
    }
    file.seek(SeekFrom::Start(start))?;
    Ok(file.take(item.size))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    fn rec(name: &[u8], extent: u32, size: u32, dir: bool) -> Vec<u8> {
        let mut r = vec![0u8; 33 + name.len()];
        r[0] = r.len() as u8 + (r.len() % 2) as u8;
        r[2..6].copy_from_slice(&extent.to_le_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[18..24].copy_from_slice(&[126, 11, 29, 1, 2, 3]);
        r[25] = if dir { 2 } else { 0 };
        r[32] = name.len() as u8;
        r[33..].copy_from_slice(name);
        r.resize(r[0] as usize, 0);
        r
    }

    /// ISO mínima: raiz com `A.TXT;1` e a pasta `SUB` com `B.BIN;1`.
    pub(crate) fn build(dir: &std::path::Path) -> std::path::PathBuf {
        let mut img = vec![0u8; 24 * 2048];
        let root =
            [rec(&[0], 20, 2048, true), rec(&[1], 20, 2048, true), rec(b"A.TXT;1", 22, 5, false), rec(b"SUB", 21, 2048, true)].concat();
        let sub = [rec(&[0], 21, 2048, true), rec(&[1], 20, 2048, true), rec(b"B.BIN;1", 23, 3, false)].concat();
        let pvd = &mut img[16 * 2048..17 * 2048];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[156..190].copy_from_slice(&rec(&[0], 20, 2048, true)[..34]);
        img[17 * 2048] = 255;
        img[17 * 2048 + 1..17 * 2048 + 6].copy_from_slice(b"CD001");
        img[20 * 2048..20 * 2048 + root.len()].copy_from_slice(&root);
        img[21 * 2048..21 * 2048 + sub.len()].copy_from_slice(&sub);
        img[22 * 2048..22 * 2048 + 5].copy_from_slice(b"ola\n!");
        img[23 * 2048..23 * 2048 + 3].copy_from_slice(&[1, 2, 3]);
        let p = dir.join("t.iso");
        std::fs::File::create(&p).unwrap().write_all(&img).unwrap();
        p
    }

    #[test]
    fn lista_e_le_arquivos() {
        let d = tempfile::tempdir().unwrap();
        let mut f = File::open(build(d.path())).unwrap();
        let items = read_index(&mut f).unwrap();
        let paths: Vec<_> = items.iter().map(|i| (i.path.as_str(), i.is_dir, i.size)).collect();
        assert_eq!(paths, [("A.TXT", false, 5), ("SUB", true, 0), ("SUB/B.BIN", false, 3)]);
        let mut s = String::new();
        open_item(&mut f, &items[0]).unwrap().read_to_string(&mut s).unwrap();
        assert_eq!(s, "ola\n!");
        assert!(items[0].modified.is_some());
    }

    #[test]
    fn imagem_estragada_da_erro() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.iso");
        std::fs::write(&p, vec![0u8; 20 * 2048]).unwrap();
        assert!(read_index(&mut File::open(&p).unwrap()).is_err());
        // Pasta que aponta para si mesma: a profundidade limita, não trava.
        let good = build(d.path());
        let mut img = std::fs::read(&good).unwrap();
        let sub = [rec(&[0], 21, 2048, true), rec(&[1], 20, 2048, true), rec(b"LOOP", 21, 2048, true)].concat();
        img[21 * 2048..21 * 2048 + sub.len()].copy_from_slice(&sub);
        std::fs::write(&good, img).unwrap();
        assert!(read_index(&mut File::open(&good).unwrap()).is_err());
    }

    #[test]
    fn nome_de_arquivo_nao_escapa() {
        assert!(!safe("..") && !safe("a/b") && !safe("a\\b") && safe("ok"));
        assert_eq!(name_of(b"README.;1", false), "README");
    }
}
