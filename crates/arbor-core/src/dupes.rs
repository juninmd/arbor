//! Localizar arquivos duplicados (Directory Opus, XYplorer, Spacedrive): agrupa por tamanho, depois por um
//! hash dos primeiros 64 KB, depois pelo conteúdo inteiro, e confirma byte a byte contra o primeiro do grupo.
//! Assim só lê por completo quem tem chance real de ser cópia, e nunca acusa falso positivo.

use crate::entry::Entry;
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Consulta especial da aba de resultados (como `search::FLAT`): ninguém digita um caractere de controle.
pub const QUERY: &str = "\u{1}duplicados";

/// Mais que isso a varredura vira um índice, fora do escopo.
pub const MAX_FILES: usize = 500_000;
const HEAD: usize = 64 * 1024;

#[derive(Debug, Default)]
pub struct Dupes {
    /// Grupos de arquivos idênticos, do que mais desperdiça espaço para o que menos.
    pub groups: Vec<Vec<Entry>>,
    /// Bytes que sobrariam mantendo uma cópia de cada grupo.
    pub wasted: u64,
    pub truncated: bool,
}

fn collect(dir: &Path, show_hidden: bool, out: &Mutex<Vec<Entry>>, stop: &(dyn Fn() -> bool + Sync)) {
    if stop() || out.lock().map(|v| v.len() >= MAX_FILES).unwrap_or(true) {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut subdirs = vec![];
    let mut files = vec![];
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && !show_hidden {
            continue;
        }
        let Ok(ft) = item.file_type() else { continue };
        if ft.is_dir() {
            subdirs.push(item.path());
        } else if ft.is_file() {
            if let Ok(meta) = item.metadata() {
                if meta.len() > 0 {
                    files.push(Entry::new(name, item.path(), &meta, false));
                }
            }
        }
    }
    if let Ok(mut v) = out.lock() {
        v.extend(files);
    }
    subdirs.par_iter().for_each(|d| collect(d, show_hidden, out, stop));
}

const HASH_BUF: usize = 256 * 1024;

fn hash(path: &Path, limit: Option<usize>) -> Option<u64> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let size = limit.unwrap_or(HASH_BUF).clamp(1, HASH_BUF);
    let mut buf = vec![0u8; size];
    let mut left = limit.unwrap_or(usize::MAX);
    while left > 0 {
        let want = buf.len().min(left);
        let n = f.read(&mut buf[..want]).ok()?;
        if n == 0 {
            break;
        }
        h.write(&buf[..n]);
        left -= n;
    }
    Some(h.finish())
}

fn same_bytes(a: &Path, b: &Path, ba: &mut [u8], bb: &mut [u8]) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    streams_equal_with(&mut fa, &mut fb, ba, bb)
}

/// Preenche `buf` até o fim ou até o EOF, insistindo em `read`s curtos (storage lento/rede, FUSE).
fn fill<R: Read>(r: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Compara dois streams com buffers do chamador, sem presumir que `read` encha o buffer.
fn streams_equal_with<A: Read, B: Read>(a: &mut A, b: &mut B, ba: &mut [u8], bb: &mut [u8]) -> bool {
    loop {
        let (Ok(na), Ok(nb)) = (fill(a, ba), fill(b, bb)) else { return false };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na < ba.len() {
            // Os dois chegaram ao EOF no mesmo ponto do bloco.
            return true;
        }
    }
}

/// Compara dois streams em blocos de memória limitada.
#[cfg(test)]
fn streams_equal<A: Read, B: Read>(a: &mut A, b: &mut B) -> bool {
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    streams_equal_with(a, b, &mut ba, &mut bb)
}

/// Divide `files` em grupos com a mesma chave; descarta grupos de um só.
fn split<K: std::hash::Hash + Eq + Send>(files: Vec<Entry>, key: impl Fn(&Entry) -> Option<K> + Sync) -> Vec<Vec<Entry>> {
    let keyed: Vec<(K, Entry)> = files.into_par_iter().filter_map(|e| key(&e).map(|k| (k, e))).collect();
    let mut map: HashMap<K, Vec<Entry>> = HashMap::new();
    for (k, e) in keyed {
        map.entry(k).or_default().push(e);
    }
    map.into_values().filter(|g| g.len() > 1).collect()
}

pub fn find(root: &Path, show_hidden: bool, stop: &(dyn Fn() -> bool + Sync)) -> Option<Dupes> {
    let all = Mutex::new(Vec::new());
    collect(root, show_hidden, &all, stop);
    if stop() {
        return None;
    }
    let all = all.into_inner().ok()?;
    let truncated = all.len() >= MAX_FILES;
    let by_size = split(all, |e| Some(e.size));
    let mut groups = vec![];
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    for g in by_size {
        if stop() {
            return None;
        }
        for g in split(g, |e| hash(&e.path, Some(HEAD))) {
            // Par: comparar direto lê cada arquivo uma vez; hash dos dois e depois a comparação leria duas.
            let direct = g[0].size as usize <= HEAD || g.len() == 2;
            let full = if direct { vec![g] } else { split(g, |e| hash(&e.path, None)) };
            for g in full {
                let first: PathBuf = g[0].path.clone();
                let confirmed: Vec<Entry> =
                    g.into_iter().filter(|e| e.path == first || same_bytes(&first, &e.path, &mut ba, &mut bb)).collect();
                if confirmed.len() > 1 {
                    groups.push(confirmed);
                }
            }
        }
    }
    let waste = |g: &Vec<Entry>| g[0].size * (g.len() as u64 - 1);
    groups.sort_by_key(|g| std::cmp::Reverse(waste(g)));
    for g in &mut groups {
        g.sort_by(|a, b| a.path.cmp(&b.path));
    }
    let wasted = groups.iter().map(waste).sum();
    Some(Dupes { groups, wasted, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn acha_copias_em_subpastas_e_ignora_mesmo_tamanho_com_conteudo_diferente() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut other = big.clone();
        other[150_000] ^= 1; // mesmo tamanho e mesmo começo, fim diferente
        fs::write(d.path().join("x.bin"), &big).unwrap();
        fs::write(d.path().join("a/b/x-copia.bin"), &big).unwrap();
        fs::write(d.path().join("a/quase.bin"), &other).unwrap();
        fs::write(d.path().join("p1.txt"), "oi").unwrap();
        fs::write(d.path().join("a/p2.txt"), "oi").unwrap();
        fs::write(d.path().join("vazio1"), "").unwrap();
        fs::write(d.path().join("vazio2"), "").unwrap();
        let r = find(d.path(), false, &|| false).unwrap();
        let names: Vec<Vec<String>> = r.groups.iter().map(|g| g.iter().map(|e| e.name.clone()).collect()).collect();
        assert_eq!(names, [vec!["x-copia.bin".to_string(), "x.bin".into()], vec!["p2.txt".into(), "p1.txt".into()]]);
        assert_eq!(r.wasted, 200_002);
        assert!(find(d.path(), false, &|| true).is_none());
    }

    /// `Read` que devolve no máximo `max` bytes por chamada, para expor leituras curtas.
    struct ShortReader<'a> {
        data: &'a [u8],
        pos: usize,
        max: usize,
    }

    impl Read for ShortReader<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.max.min(buf.len()).min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    fn equal(a: &[u8], b: &[u8], max_a: usize, max_b: usize) -> bool {
        streams_equal(&mut ShortReader { data: a, pos: 0, max: max_a }, &mut ShortReader { data: b, pos: 0, max: max_b })
    }

    #[test]
    fn streams_iguais_com_leituras_curtas() {
        let data: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        for (max_a, max_b) in [(1, 1), (1, 3), (3, 7), (7, 1), (64, 64)] {
            assert!(equal(&data, &data, max_a, max_b), "max {max_a}/{max_b}");
        }
        assert!(equal(&[], &[], 1, 1));
    }

    #[test]
    fn streams_diferentes_no_primeiro_meio_e_ultimo_byte() {
        let data: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        for pos in [0, data.len() / 2, data.len() - 1] {
            let mut other = data.clone();
            other[pos] ^= 1;
            for (max_a, max_b) in [(1, 1), (1, 7), (3, 64)] {
                assert!(!equal(&data, &other, max_a, max_b), "pos {pos}, max {max_a}/{max_b}");
                assert!(!equal(&other, &data, max_a, max_b), "pos {pos}, max {max_a}/{max_b}");
            }
        }
    }

    #[test]
    fn streams_de_comprimentos_diferentes_nao_sao_iguais() {
        let data: Vec<u8> = (0..1_000u32).map(|i| (i % 251) as u8).collect();
        for (max_a, max_b) in [(1, 1), (1, 3), (7, 64)] {
            assert!(!equal(&data, &data[..999], max_a, max_b));
            assert!(!equal(&data[..999], &data, max_a, max_b));
            assert!(!equal(&[], &data, max_a, max_b));
            assert!(!equal(&data, &[], max_a, max_b));
        }
    }
}
