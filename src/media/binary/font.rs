//! Fontes: uma amostra desenhada com os próprios contornos da fonte, sem instalá-la.

use super::{picture, read_whole, row, size_row};
use crate::media::Preview;
use resvg::{tiny_skia, usvg};
use std::fmt::Write;
use std::io::Read;
use std::path::Path;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const MARGIN: f32 = 36.0;
/// (texto, altura em pixels)
const LINES: &[(&str, f32)] = &[
    ("AaBbCcDdEeFfGg", 86.0),
    ("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 40.0),
    ("abcdefghijklmnopqrstuvwxyz", 40.0),
    ("0123456789  !?@#$%*()[]{}", 40.0),
    ("Um pequeno jabuti xereta viu dez cegonhas felizes.", 30.0),
    ("ÀÉÎÕÜÇ àéîõüç  The quick brown fox jumps over the lazy dog.", 22.0),
];

/// Contornos em coordenadas da fonte para um `path` de SVG.
#[derive(Default)]
struct Svg(String);

impl OutlineBuilder for Svg {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "M{x} {y}");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "L{x} {y}");
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let _ = write!(self.0, "Q{a} {b} {x} {y}");
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let _ = write!(self.0, "C{a} {b} {c} {d} {x} {y}");
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

/// WOFF 1 é um sfnt com as tabelas comprimidas: remonta o sfnt.
fn from_woff(data: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |i: usize| data.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let u32_at = |i: usize| data.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let count = u16_at(12)?;
    let mut out = Vec::new();
    out.extend(data.get(4..8)?);
    out.extend(count.to_be_bytes());
    out.extend([0; 6]);
    let mut offset = 12 + 16 * usize::from(count);
    let mut bodies = Vec::new();
    for i in 0..usize::from(count) {
        let entry = 44 + 20 * i;
        let (start, packed, size) = (u32_at(entry + 4)? as usize, u32_at(entry + 8)? as usize, u32_at(entry + 12)? as usize);
        if size > 32 * 1024 * 1024 || bodies.len() > 64 * 1024 * 1024 {
            return None;
        }
        let raw = data.get(start..start.checked_add(packed)?)?;
        let mut table = Vec::new();
        if packed < size {
            flate2::read::ZlibDecoder::new(raw).take(size as u64).read_to_end(&mut table).ok()?;
        } else {
            table = raw.to_vec();
        }
        out.extend(data.get(entry..entry + 4)?);
        out.extend([0; 4]);
        out.extend((offset as u32).to_be_bytes());
        out.extend((table.len() as u32).to_be_bytes());
        table.resize(table.len().div_ceil(4) * 4, 0);
        offset += table.len();
        bodies.extend(table);
    }
    out.extend(bodies);
    Some(out)
}

fn name(face: &Face, id: u16) -> Option<String> {
    face.names().into_iter().filter(|n| n.name_id == id).find_map(|n| n.to_string()).filter(|s| !s.is_empty())
}

/// A amostra como SVG; linhas largas demais encolhem para caber.
fn sample(face: &Face, color: &str) -> String {
    let em = f32::from(face.units_per_em().max(1));
    let mut svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">"#);
    let mut y = MARGIN;
    for &(text, size) in LINES {
        let glyphs: Vec<GlyphId> = text.chars().map(|c| face.glyph_index(c).unwrap_or(GlyphId(0))).collect();
        let advance = |g: &GlyphId| f32::from(face.glyph_hor_advance(*g).unwrap_or(0));
        let wide: f32 = glyphs.iter().map(advance).sum::<f32>() * size / em;
        let size = size * ((WIDTH as f32 - 2.0 * MARGIN) / wide.max(1.0)).min(1.0);
        let scale = size / em;
        y += size;
        let mut x = MARGIN;
        for g in &glyphs {
            let mut path = Svg::default();
            if face.outline_glyph(*g, &mut path).is_some() && !path.0.is_empty() {
                // a fonte cresce para cima; o SVG, para baixo
                let _ = write!(svg, r#"<path fill="{color}" transform="matrix({scale} 0 0 {} {x} {y})" d="{}"/>"#, -scale, path.0);
            }
            x += advance(g) * scale;
        }
        y += size * 0.45;
    }
    svg.push_str("</svg>");
    svg
}

/// Pixels RGBA retos (o tiny-skia entrega premultiplicados).
fn rasterize(svg: &str) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(WIDTH, HEIGHT)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    let mut out = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for p in pixmap.pixels() {
        let c = p.demultiply();
        out.extend([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some(out)
}

pub fn preview(path: &Path) -> Option<Preview> {
    let mut data = read_whole(path, 32 * 1024 * 1024)?;
    if data.starts_with(b"wOFF") {
        data = from_woff(&data)?;
    }
    let faces = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    let face = Face::parse(&data, 0).ok()?;
    let ink = crate::theme::now().ink;
    let byte = |v: f32| (v * 255.0).round() as u8;
    let color = format!("#{:02x}{:02x}{:02x}", byte(ink.r), byte(ink.g), byte(ink.b));
    let mut info = Vec::new();
    for (id, label) in [(1, "Família"), (2, "Estilo"), (5, "Versão"), (9, "Autor")] {
        if let Some(v) = name(&face, id) {
            info.push(row(label, v.chars().take(80).collect::<String>()));
        }
    }
    info.push(row("Glifos", face.number_of_glyphs().to_string()));
    if faces > 1 {
        info.push(row("Fontes no arquivo", faces.to_string()));
    }
    info.push(size_row(path));
    Some(picture(WIDTH, HEIGHT, rasterize(&sample(&face, &color))?, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amostra_da_fonte_do_proprio_app() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
        let font = std::fs::read_dir(path).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "ttf"));
        let Some(Preview::Image { width, height, info, .. }) = preview(&font.expect("uma fonte em assets")) else { panic!("imagem") };
        assert_eq!((width, height), (WIDTH, HEIGHT));
        assert!(info.iter().any(|(k, _)| k == "Família"), "{info:?}");
        let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
        assert!(Face::parse(&data, 0).is_err());
        assert!(from_woff(b"wOFF").is_none(), "cortado não entra em pânico");
    }
}
