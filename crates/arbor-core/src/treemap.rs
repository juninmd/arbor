//! Mapa de uso de disco (treemap): o tamanho de cada item da pasta vira um retângulo de área
//! proporcional, no algoritmo "squarified" (Bruls, Huizing, van Wijk) que mantém os retângulos
//! próximos de quadrados. Tudo aqui é puro, exceto `children`, que mede a pasta no disco.

use crate::du;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Um item da pasta medida. `rest` é o bloco que junta os itens pequenos demais para ter retângulo próprio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub is_dir: bool,
    pub rest: bool,
    pub complete: bool,
}

/// Pior proporção (lado maior / lado menor) de uma faixa de áreas `row` encostada num lado de comprimento `side`.
fn worst(row: &[f64], sum: f64, side: f64) -> f64 {
    let (min, max) = row.iter().fold((f64::MAX, 0.0_f64), |(lo, hi), &a| (lo.min(a), hi.max(a)));
    let s2 = side * side;
    (s2 * max / (sum * sum)).max(sum * sum / (s2 * min))
}

/// Retângulos (na ordem de `sizes`) que preenchem `bounds`. Tamanho zero ganha retângulo vazio.
pub fn layout(sizes: &[u64], bounds: Rect) -> Vec<Rect> {
    let mut out = vec![Rect::default(); sizes.len()];
    let total: u64 = sizes.iter().sum();
    if total == 0 || bounds.w <= 0.0 || bounds.h <= 0.0 {
        return out;
    }
    let mut order: Vec<usize> = (0..sizes.len()).filter(|&i| sizes[i] > 0).collect();
    order.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]));
    let scale = f64::from(bounds.w) * f64::from(bounds.h) / total as f64;
    let areas: Vec<f64> = order.iter().map(|&i| sizes[i] as f64 * scale).collect();
    let mut rest = bounds;
    let mut start = 0;
    while start < order.len() {
        let wide = rest.w >= rest.h;
        let side = f64::from(if wide { rest.h } else { rest.w });
        let (mut end, mut sum) = (start + 1, areas[start]);
        let mut best = worst(&areas[start..end], sum, side);
        while end < order.len() {
            let next = sum + areas[end];
            let w = worst(&areas[start..=end], next, side);
            if w > best {
                break;
            }
            (best, sum, end) = (w, next, end + 1);
        }
        let last = end == order.len();
        // A faixa cobre a sobra inteira quando é a última: sem fresta por arredondamento.
        let thick = if last {
            if wide {
                rest.w
            } else {
                rest.h
            }
        } else {
            (sum / side) as f32
        };
        let mut at = if wide { rest.y } else { rest.x };
        for (k, i) in order[start..end].iter().enumerate() {
            let len = if start + k + 1 == order.len() {
                (if wide { rest.y + rest.h } else { rest.x + rest.w }) - at
            } else {
                (areas[start + k] / f64::from(thick)) as f32
            };
            out[*i] = if wide { Rect { x: rest.x, y: at, w: thick, h: len } } else { Rect { x: at, y: rest.y, w: len, h: thick } };
            at += len;
        }
        if wide {
            rest.x += thick;
            rest.w -= thick;
        } else {
            rest.y += thick;
            rest.h -= thick;
        }
        start = end;
    }
    out
}

/// Mantém os `max - 1` maiores e junta o resto num bloco "outros": centenas de retângulos de 1 px não ajudam.
pub fn fold_tail(mut nodes: Vec<Node>, max: usize, dir: &Path) -> Vec<Node> {
    nodes.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    if nodes.len() <= max.max(2) {
        return nodes;
    }
    let tail = nodes.split_off(max.max(2) - 1);
    nodes.push(Node {
        name: crate::msg::f("outros {} itens", &[&tail.len()]),
        path: dir.to_path_buf(),
        bytes: tail.iter().map(|n| n.bytes).sum(),
        is_dir: false,
        rest: true,
        complete: tail.iter().all(|n| n.complete),
    });
    nodes
}

/// Itens diretos de `dir` com o tamanho (pastas somadas por inteiro, em paralelo); links ficam de fora.
/// `None` se `stop` ligou no meio.
pub fn children(dir: &Path, stop: &AtomicBool) -> Option<Vec<Node>> {
    let entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().collect();
    let nodes: Vec<Option<Node>> = entries
        .par_iter()
        .map(|e| {
            let meta = e.path().symlink_metadata().ok()?;
            if meta.is_symlink() {
                return None;
            }
            let (bytes, complete) = if meta.is_dir() {
                let s = du::dir_size(&e.path(), stop);
                (s.bytes, s.complete)
            } else {
                (meta.len(), true)
            };
            Some(Node {
                name: e.file_name().to_string_lossy().into_owned(),
                path: e.path(),
                bytes,
                is_dir: meta.is_dir(),
                rest: false,
                complete,
            })
        })
        .collect();
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    Some(nodes.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Rect = Rect { x: 10.0, y: 20.0, w: 600.0, h: 400.0 };

    fn area(r: &Rect) -> f64 {
        f64::from(r.w) * f64::from(r.h)
    }

    #[test]
    fn area_e_proporcional_ao_tamanho_e_preenche_tudo() {
        let sizes = [600, 300, 200, 100, 50, 25, 25];
        let rects = layout(&sizes, B);
        let total: u64 = sizes.iter().sum();
        let bound = area(&B);
        for (s, r) in sizes.iter().zip(&rects) {
            let want = bound * *s as f64 / total as f64;
            assert!((area(r) - want).abs() < want * 0.01 + 1.0, "{s}: {} vs {want}", area(r));
        }
        let sum: f64 = rects.iter().map(area).sum();
        assert!((sum - bound).abs() < 1.0, "sem fresta nem sobreposição de área: {sum} vs {bound}");
    }

    #[test]
    fn nada_sai_do_retangulo_e_nada_se_sobrepoe() {
        let sizes = [900, 500, 500, 400, 300, 120, 80, 40, 9, 1];
        let rects = layout(&sizes, B);
        for r in &rects {
            assert!(r.x >= B.x - 0.01 && r.y >= B.y - 0.01 && r.x + r.w <= B.x + B.w + 0.01 && r.y + r.h <= B.y + B.h + 0.01, "{r:?}");
        }
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(ox <= 0.01 || oy <= 0.01, "{a:?} e {b:?} se sobrepõem");
            }
        }
    }

    #[test]
    fn fica_mais_quadrado_que_fatiar_em_linha() {
        let sizes = [500, 400, 300, 200, 100, 100, 50, 50];
        let worst_ratio =
            |rs: &[Rect]| rs.iter().filter(|r| r.w > 0.0 && r.h > 0.0).map(|r| (r.w / r.h).max(r.h / r.w)).fold(0.0, f32::max);
        assert!(worst_ratio(&layout(&sizes, B)) < 4.0, "squarified evita tiras finas");
    }

    #[test]
    fn zero_vazio_e_limites_ruins_nao_quebram() {
        assert!(layout(&[], B).is_empty());
        let r = layout(&[0, 5, 0], B);
        assert_eq!((r[0].w, r[2].h), (0.0, 0.0));
        assert!((area(&r[1]) - area(&B)).abs() < 1.0, "um item só ocupa tudo");
        assert!(layout(&[1, 2], Rect { w: 0.0, ..B }).iter().all(|r| area(r) == 0.0));
    }

    #[test]
    fn cauda_vira_um_bloco_outros() {
        let n = |name: &str, b| Node { name: name.into(), path: PathBuf::from(name), bytes: b, is_dir: false, rest: false, complete: true };
        let nodes: Vec<Node> = (1..=10).map(|i| n(&format!("f{i}"), i)).collect();
        let out = fold_tail(nodes, 4, Path::new("/d"));
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].bytes, 10);
        let rest = out.last().unwrap();
        assert!(rest.rest && rest.bytes == 1 + 2 + 3 + 4 + 5 + 6 + 7, "{rest:?}");
        assert_eq!(rest.name, "outros 7 itens");
    }

    #[test]
    fn mede_pasta_real_sem_seguir_link() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.bin"), vec![0u8; 3000]).unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join("sub").join("b.bin"), vec![0u8; 5000]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.path().join("sub"), d.path().join("link")).unwrap();
        let mut nodes = children(d.path(), &AtomicBool::new(false)).unwrap();
        nodes.sort_by_key(|n| n.bytes);
        assert_eq!(
            nodes.iter().map(|n| (n.name.as_str(), n.bytes, n.is_dir)).collect::<Vec<_>>(),
            [("a.bin", 3000, false), ("sub", 5000, true)]
        );
        assert!(children(d.path(), &AtomicBool::new(true)).is_none());
    }
}
