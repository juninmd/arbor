//! Modelos 3D (STL e OBJ): desenhados em vista isométrica com sombreado plano, sem placa de vídeo.

use super::{picture, read_whole, row, size_row};
use crate::media::Preview;
use std::path::Path;

const WIDTH: usize = 960;
const HEIGHT: usize = 540;
const TRIANGLES_MAX: usize = 400_000;

type Point = [f32; 3];
type Triangle = [Point; 3];

fn binary_stl(data: &[u8]) -> Option<Vec<Triangle>> {
    let count = u32::from_le_bytes(data.get(80..84)?.try_into().ok()?) as usize;
    if count == 0 || count > TRIANGLES_MAX || data.len() != 84 + 50 * count {
        return None;
    }
    let float = |i: usize| f32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    Some((0..count).map(|t| std::array::from_fn(|v| std::array::from_fn(|a| float(84 + 50 * t + 12 + 12 * v + 4 * a)))).collect())
}

fn numbers<'a>(words: impl Iterator<Item = &'a str>) -> Option<Point> {
    let mut it = words.filter_map(|w| w.parse::<f32>().ok());
    Some([it.next()?, it.next()?, it.next()?])
}

fn ascii_stl(text: &str) -> Option<Vec<Triangle>> {
    let points: Vec<Point> = text
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("vertex "))
        .filter_map(|l| numbers(l.split_whitespace()))
        .take(TRIANGLES_MAX * 3)
        .collect();
    (points.len() >= 3).then(|| points.as_chunks::<3>().0.to_vec())
}

/// Vértices `v` e faces `f` (polígonos viram leques de triângulos).
fn obj(text: &str) -> Option<Vec<Triangle>> {
    let mut points: Vec<Point> = Vec::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => points.extend(numbers(words)),
            Some("f") => {
                let face: Vec<Point> = words
                    .filter_map(|w| {
                        let i: i64 = w.split('/').next()?.parse().ok()?;
                        // negativo conta a partir do fim
                        let i = if i < 0 { (points.len() as i64).checked_add(i)? } else { i - 1 };
                        points.get(usize::try_from(i).ok()?).copied()
                    })
                    .collect();
                for pair in face.get(1..).unwrap_or_default().windows(2) {
                    out.push([face[0], pair[0], pair[1]]);
                }
            }
            _ => {}
        }
        if out.len() >= TRIANGLES_MAX {
            break;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Gira para a vista isométrica (Z para cima, como em impressão 3D).
fn view([x, y, z]: Point) -> Point {
    let (s, c) = std::f32::consts::FRAC_PI_4.sin_cos();
    let (x, y) = (x * c - y * s, x * s + y * c);
    let (s, c) = 0.6155f32.sin_cos();
    [x, z * c + y * s, y * c - z * s]
}

/// Rasteriza com profundidade; fundo transparente.
fn render(triangles: &[Triangle], color: [f32; 3]) -> Option<Vec<u8>> {
    let seen: Vec<Triangle> = triangles.iter().map(|t| t.map(view)).filter(|t| t.iter().flatten().all(|v| v.is_finite())).collect();
    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in seen.iter().flatten() {
        for a in 0..3 {
            (min[a], max[a]) = (min[a].min(p[a]), max[a].max(p[a]));
        }
    }
    if seen.is_empty() || max[0] - min[0] + max[1] - min[1] <= 0.0 {
        return None;
    }
    let scale = ((WIDTH - 40) as f32 / (max[0] - min[0]).max(1e-9)).min((HEIGHT - 40) as f32 / (max[1] - min[1]).max(1e-9));
    let place = |p: Point| {
        [
            WIDTH as f32 / 2.0 + (p[0] - (min[0] + max[0]) / 2.0) * scale,
            HEIGHT as f32 / 2.0 - (p[1] - (min[1] + max[1]) / 2.0) * scale,
            p[2],
        ]
    };
    let mut pixels = vec![0u8; WIDTH * HEIGHT * 4];
    let mut depth = vec![f32::MAX; WIDTH * HEIGHT];
    // trabalho total limitado: triângulos enormes e sobrepostos não podem prender o processador
    let mut budget = 40_000_000usize;
    for t in &seen {
        let [a, b, c] = t.map(place);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let e = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
        let f = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        // luz vinda de cima e da frente; o sentido da face não importa
        let light = 0.3 + 0.7 * ((-0.3 * n[0] + 0.5 * n[1] - 0.8 * n[2]) / len).abs();
        let shade = color.map(|v| (v * light * 255.0).min(255.0) as u8);
        let range = |i: usize, limit: usize| {
            let (lo, hi) = (a[i].min(b[i]).min(c[i]), a[i].max(b[i]).max(c[i]));
            (lo.floor().max(0.0) as usize)..(hi.ceil().max(0.0) as usize).min(limit)
        };
        let (xs, ys) = (range(0, WIDTH), range(1, HEIGHT));
        budget = match budget.checked_sub(xs.len() * ys.len()) {
            Some(left) => left,
            None => break,
        };
        for y in ys {
            for x in xs.clone() {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((b[0] - px) * (c[1] - py) - (c[0] - px) * (b[1] - py)) / area;
                let w1 = ((c[0] - px) * (a[1] - py) - (a[0] - px) * (c[1] - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                let at = y * WIDTH + x;
                if z < depth[at] {
                    depth[at] = z;
                    pixels[at * 4..at * 4 + 4].copy_from_slice(&[shade[0], shade[1], shade[2], 255]);
                }
            }
        }
    }
    Some(pixels)
}

pub fn preview(path: &Path, ext: &str) -> Option<Preview> {
    let data = read_whole(path, 64 * 1024 * 1024)?;
    let triangles = match ext {
        "stl" => binary_stl(&data).or_else(|| ascii_stl(&String::from_utf8_lossy(&data)))?,
        _ => obj(&String::from_utf8_lossy(&data))?,
    };
    let accent = crate::theme::now().accent;
    let pixels = render(&triangles, [accent.r, accent.g, accent.b])?;
    let info = vec![row("Formato", ext.to_uppercase()), row("Triângulos", arbor_core::human_count(triangles.len())), size_row(path)];
    Some(picture(WIDTH as u32, HEIGHT as u32, pixels, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_obj_e_stl_e_desenha() {
        let square = obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n").unwrap();
        assert_eq!(square.len(), 2);
        assert_eq!(obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nf -3/1 -2 -1\n").unwrap().len(), 1);
        assert!(obj("f 1 2 3\n").is_none(), "face sem vértice");
        let text = "solid a\nfacet\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 0 1\nendloop\nendfacet\nendsolid\n";
        assert_eq!(ascii_stl(text).unwrap().len(), 1);
        let mut bin = vec![0u8; 84 + 50];
        bin[80] = 1;
        assert_eq!(binary_stl(&bin).unwrap().len(), 1);
        bin[80] = 200;
        assert!(binary_stl(&bin).is_none(), "contagem que não bate com o tamanho");
        let pixels = render(&square, [1.0, 0.5, 0.0]).unwrap();
        assert!(pixels.chunks(4).filter(|p| p[3] == 255).count() > 1000);
        assert!(render(&[[[f32::NAN; 3]; 3]], [1.0; 3]).is_none());
    }
}
