//! Preview do que não é imagem nem texto: capa ou página renderizada (PDF, vídeo, áudio, Office, EPUB...), dados de
//! áudio e vídeo (ffprobe), conteúdo de compactados e, por último, os primeiros bytes em hexadecimal.

use super::{player, Preview};
use arbor_core::{archive, human_size, zip_peek};
use iced::widget::image::Handle;
use std::fmt::Write;
use std::io::Read;
use std::path::Path;

/// Lado maior da capa ou página mostrada no preview (o máximo que o cache de miniaturas aceita).
const RENDER: u32 = 1024;
/// ZIPs com outro nome que não têm capa mas têm um conteúdo que vale listar.
const ZIPLIKE: &[&str] =
    &["jar", "war", "ear", "apk", "aab", "whl", "egg", "nupkg", "vsix", "xpi", "crx", "aar", "zipx", "appx", "msix", "ipa"];

fn base_info(path: &Path, meta: &std::fs::Metadata) -> Vec<(String, String)> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_uppercase();
    let mut info = Vec::new();
    if !ext.is_empty() {
        info.push(("Formato".to_string(), ext));
    }
    info.push(("Tamanho".into(), human_size(meta.len())));
    info.push(("Modificado".into(), arbor_core::human_time(meta.modified().ok())));
    info
}

/// Capa, página ou quadro renderizado; sem a imagem (programa externo ausente), só os dados de mídia.
pub fn media(path: &Path, meta: &std::fs::Metadata) -> Option<Preview> {
    if !crate::thumbs::supported(path) {
        return None;
    }
    let mut info = base_info(path, meta);
    let mut streams = None;
    if crate::thumbs::is_av(path) {
        if let Ok(json) = crate::thumbs::probe(path) {
            info.extend(probe_rows(&json));
            streams = Some(Streams::read(&json));
        }
    }
    if let Some(s) = streams.filter(|s| s.sound || s.frame.is_some()) {
        let poster = crate::thumbs::generate(&crate::thumbs::cache_dir(), path, RENDER).ok().and_then(decoded);
        // Só a do cache: gerar decodifica o áudio inteiro, então vem depois, sem segurar a prévia (`wave`).
        let wave = (s.frame.is_none() && meta.len() <= WAVE_MAX)
            .then(|| crate::thumbs::cached_waveform(&crate::thumbs::cache_dir(), path))
            .flatten()
            .and_then(decoded);
        return Some(Preview::Media { poster, wave, info, duration: s.duration, frame: s.frame, sound: s.sound, looping: false });
    }
    let rendered =
        crate::thumbs::generate(&crate::thumbs::cache_dir(), path, RENDER).ok().and_then(|bytes| image::load_from_memory(&bytes).ok());
    Some(match rendered {
        Some(img) => {
            let rgba = img.to_rgba8();
            let (width, height) = rgba.dimensions();
            Preview::Image { handle: Handle::from_rgba(width, height, rgba.into_raw()), width, height, info }
        }
        None if crate::thumbs::is_av(path) && info.len() > 3 => Preview::Other { info },
        None => return None,
    })
}

/// Pixels prontos: decodificar aqui, fora da interface, mostra a imagem já no primeiro quadro.
fn decoded(bytes: Vec<u8>) -> Option<Handle> {
    let img = image::load_from_memory(&bytes).ok()?;
    // acima de 2 MiB o iced envia à placa em segundo plano e a imagem pisca (ver `player::MAX_W`)
    let img = if img.width() > player::MAX_W || img.height() > player::MAX_H { img.thumbnail(player::MAX_W, player::MAX_H) } else { img };
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(Handle::from_rgba(width, height, rgba.into_raw()))
}

/// Forma de onda só até este tamanho.
const WAVE_MAX: u64 = 300 * 1024 * 1024;

/// Forma de onda gerada (ou lida do cache); `None` com arquivo grande demais ou sem o ffmpeg.
pub fn wave(path: &Path) -> Option<Handle> {
    std::fs::metadata(path).ok().filter(|m| m.len() <= WAVE_MAX)?;
    crate::thumbs::waveform(&crate::thumbs::cache_dir(), path).and_then(decoded)
}

/// O que dá para tocar, segundo o ffprobe.
#[derive(Debug, Default, PartialEq)]
struct Streams {
    duration: f64,
    frame: Option<(u32, u32)>,
    sound: bool,
}

impl Streams {
    fn read(json: &[u8]) -> Self {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(json) else { return Self::default() };
        let mut out = Streams { duration: num(&v["format"]["duration"]).unwrap_or(0.0).max(0.0), ..Self::default() };
        for s in v["streams"].as_array().map_or(&[][..], |a| a.as_slice()) {
            match s["codec_type"].as_str() {
                Some("audio") => out.sound = true,
                // a capa de um MP3 também é um "vídeo": não conta
                Some("video") if s["disposition"]["attached_pic"] != 1 && out.frame.is_none() => {
                    let (Some(w), Some(h)) = (s["width"].as_u64(), s["height"].as_u64()) else { continue };
                    let aspect = s["sample_aspect_ratio"]
                        .as_str()
                        .and_then(|r| r.split_once(':'))
                        .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?))
                        .filter(|r| r.is_finite() && *r > 0.0)
                        .unwrap_or(1.0);
                    let turn = s["side_data_list"].as_array().and_then(|l| l.iter().find_map(|d| num(&d["rotation"]))).unwrap_or(0.0);
                    out.frame = Some(player::frame_size(w, h, aspect, (turn.abs() as u64) % 180 == 90));
                }
                _ => {}
            }
        }
        out
    }
}

/// GIF e APNG com mais de um quadro: tocam em loop. Sem o ffmpeg, seguem como imagem parada.
pub fn animation(path: &Path, meta: &std::fs::Metadata) -> Option<Preview> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "gif" | "apng") {
        return None;
    }
    let json = crate::thumbs::probe(path).ok()?;
    let streams = Streams::read(&json);
    let frame = streams.frame.filter(|_| streams.duration > 0.1)?;
    let poster = crate::thumbs::generate(&crate::thumbs::cache_dir(), path, RENDER).ok().and_then(decoded);
    let info = base_info(path, meta);
    Some(Preview::Media { poster, wave: None, info, duration: streams.duration, frame: Some(frame), sound: false, looping: true })
}

pub fn clock(seconds: f64) -> String {
    let s = seconds.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn num(v: &serde_json::Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

/// Linhas (rótulo, valor) a partir do JSON do ffprobe: duração, formato, codecs e tags.
pub fn probe_rows(json: &[u8]) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(json) else { return vec![] };
    let mut rows = Vec::new();
    let format = &v["format"];
    if let Some(d) = num(&format["duration"]).filter(|d| *d > 0.0) {
        rows.push(("Duração".to_string(), clock(d)));
    }
    if let Some(name) = format["format_long_name"].as_str() {
        rows.push(("Contêiner".into(), name.to_string()));
    }
    if let Some(b) = num(&format["bit_rate"]).filter(|b| *b > 0.0) {
        rows.push(("Taxa de bits".into(), format!("{:.0} kb/s", b / 1000.0)));
    }
    let streams = v["streams"].as_array().map_or(&[][..], |a| a.as_slice());
    for s in streams {
        let codec = s["codec_name"].as_str().unwrap_or("?");
        match s["codec_type"].as_str() {
            Some("video") if s["disposition"]["attached_pic"] != 1 && !rows.iter().any(|(k, _)| k == "Vídeo") => {
                let size = match (s["width"].as_u64(), s["height"].as_u64()) {
                    (Some(w), Some(h)) => format!(" · {w}×{h}"),
                    _ => String::new(),
                };
                let fps = s["avg_frame_rate"].as_str().and_then(|r| {
                    let (a, b) = r.split_once('/')?;
                    let (a, b) = (a.parse::<f64>().ok()?, b.parse::<f64>().ok()?);
                    (b > 0.0 && a > 0.0).then(|| format!(" · {:.0} fps", a / b))
                });
                rows.push(("Vídeo".into(), format!("{codec}{size}{}", fps.unwrap_or_default())));
            }
            Some("audio") if !rows.iter().any(|(k, _)| k == "Áudio") => {
                let hz = num(&s["sample_rate"]).map(|h| format!(" · {:.1} kHz", h / 1000.0)).unwrap_or_default();
                let ch = s["channels"].as_u64().map(|c| format!(" · {c} canais")).unwrap_or_default();
                rows.push(("Áudio".into(), format!("{codec}{hz}{ch}")));
            }
            _ => {}
        }
    }
    // Tags do contêiner ou da primeira faixa de áudio; as chaves variam de caixa entre formatos (FLAC usa maiúsculas).
    let tag = |key: &str| {
        std::iter::once(&format["tags"]).chain(streams.iter().map(|s| &s["tags"])).find_map(|t| {
            t.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
        })
    };
    for (key, label) in
        [("title", "Título"), ("artist", "Artista"), ("album", "Álbum"), ("date", "Data"), ("genre", "Gênero"), ("track", "Faixa")]
    {
        if let Some(t) = tag(key) {
            rows.push((label.to_string(), t.chars().take(120).collect()));
        }
    }
    rows
}

/// Conteúdo de um compactado (ou ZIP com outro nome), uma linha por membro.
pub fn listing(path: &Path) -> Option<Preview> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let mut items: Vec<(String, u64, bool)> = if archive::is_archive(path) {
        archive::members(path).ok()?.into_iter().map(|m| (m.path.to_string_lossy().replace('\\', "/"), m.size, m.is_dir)).collect()
    } else if ZIPLIKE.contains(&ext.as_str()) || crate::thumbs::supported(path) {
        zip_peek::names(path, 100_000)?.into_iter().map(|n| (n, 0, false)).collect()
    } else {
        return None;
    };
    items.sort();
    let list_limit = crate::prefs::number("preview_list_limit");
    let total: u64 = items.iter().map(|i| i.1).sum();
    let mut out = format!("{} itens · {}\n\n", items.len(), human_size(total));
    for (name, size, dir) in items.iter().take(list_limit) {
        let size = if *dir || *size == 0 { String::new() } else { human_size(*size) };
        let _ = writeln!(out, "{size:>10}  {name}{}", if *dir && !name.ends_with('/') { "/" } else { "" });
    }
    if items.len() > list_limit {
        let _ = write!(out, "\n… e mais {}", items.len() - list_limit);
    }
    Some(Preview::Text { content: out, truncated: false })
}

/// Últimos recurso: os primeiros bytes em hexadecimal, no formato `offset  bytes  |texto|`.
pub fn hex(path: &Path, len: u64) -> Option<Preview> {
    let hex_bytes = crate::prefs::number("preview_hex_bytes");
    let mut buf = Vec::with_capacity(hex_bytes);
    std::fs::File::open(path).ok()?.take(hex_bytes as u64).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    let mut out = crate::i18n::tr("Hexadecimal · primeiros {} de {}\n\n").replacen("{}", &human_size(buf.len() as u64), 1).replacen(
        "{}",
        &human_size(len),
        1,
    );
    for (i, row) in buf.chunks(16).enumerate() {
        let bytes: String = (0..16).map(|j| row.get(j).map_or("   ".to_string(), |b| format!("{b:02x} "))).collect();
        let ascii: String = row.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
        let _ = writeln!(out, "{:08x}  {bytes} |{ascii}|", i * 16);
    }
    Some(Preview::Text { content: out, truncated: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dados_de_audio_e_video_do_ffprobe() {
        let json = br#"{"streams":[
            {"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"avg_frame_rate":"30000/1001"},
            {"codec_type":"audio","codec_name":"aac","sample_rate":"48000","channels":2}],
          "format":{"duration":"3725.4","format_long_name":"QuickTime / MOV","bit_rate":"4096000","tags":{"TITLE":"Aula 1","artist":""}}}"#;
        let rows: std::collections::HashMap<_, _> = probe_rows(json).into_iter().collect();
        assert_eq!(rows["Duração"], "1:02:05");
        assert_eq!(rows["Vídeo"], "h264 · 1920×1080 · 30 fps");
        assert_eq!(rows["Áudio"], "aac · 48.0 kHz · 2 canais");
        assert_eq!(rows["Taxa de bits"], "4096 kb/s");
        assert_eq!(rows["Título"], "Aula 1", "chave em maiúsculas também vale");
        assert!(!rows.contains_key("Artista"), "tag vazia não aparece");
        assert!(probe_rows(b"nao json").is_empty());
        assert_eq!(clock(59.6), "1:00");
    }

    #[test]
    fn faixas_que_dao_para_tocar() {
        let json =
            br#"{"streams":[{"codec_type":"audio"},{"codec_type":"video","width":1920,"height":1080,"disposition":{"attached_pic":0}}],
            "format":{"duration":"12.5"}}"#;
        assert_eq!(Streams::read(json), Streams { duration: 12.5, frame: Some((960, 540)), sound: true });
        let capa =
            br#"{"streams":[{"codec_type":"audio"},{"codec_type":"video","width":500,"height":500,"disposition":{"attached_pic":1}}]}"#;
        assert_eq!(Streams::read(capa).frame, None, "capa de MP3 não é vídeo");
        assert_eq!(Streams::read(b"x"), Streams::default());
    }

    #[test]
    fn capa_anexada_nao_conta_como_video() {
        let json = br#"{"streams":[{"codec_type":"audio","codec_name":"mp3"},
            {"codec_type":"video","codec_name":"mjpeg","width":500,"height":500,"disposition":{"attached_pic":1}}],"format":{"duration":"61"}}"#;
        let rows = probe_rows(json);
        assert!(rows.iter().all(|(k, _)| k != "Vídeo"), "{rows:?}");
        assert_eq!(rows[0], ("Duração".to_string(), "1:01".to_string()));
    }

    #[test]
    fn pdf_vira_pagina_renderizada_quando_ha_pdftoppm() {
        if std::process::Command::new("pdftoppm").arg("-v").output().is_err() {
            eprintln!("pdftoppm ausente: teste de PDF não roda nesta máquina");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.pdf");
        std::fs::write(&p, crate::thumbs::tests::TINY_PDF).unwrap();
        let meta = std::fs::metadata(&p).unwrap();
        let Some(Preview::Image { width, height, info, .. }) = media(&p, &meta) else { panic!("imagem") };
        assert!(width > height, "página 200×100 é mais larga que alta");
        assert!(info.iter().any(|(k, v)| k == "Formato" && v == "PDF"));
        assert!(media(&d.path().join("x.txt"), &meta).is_none(), "texto não passa por aqui");
    }

    #[test]
    fn hexadecimal_com_texto_ao_lado() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.bin");
        std::fs::write(&p, b"Hello, arbor!\x00\x01\xff").unwrap();
        let Some(Preview::Text { content, .. }) = hex(&p, 16) else { panic!("texto") };
        assert!(content.contains("00000000  48 65 6c 6c 6f 2c 20 61 72 62 6f 72 21 00 01 ff  |Hello, arbor!...|"), "{content}");
        std::fs::write(&p, b"").unwrap();
        assert!(hex(&p, 0).is_none(), "vazio não tem o que mostrar");
    }

    #[test]
    fn lista_o_conteudo_do_compactado() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("docs/b.txt", o).unwrap();
        z.write_all(&[b'x'; 2048]).unwrap();
        z.start_file("a.txt", o).unwrap();
        z.write_all(b"oi").unwrap();
        z.finish().unwrap();
        let Some(Preview::Text { content, .. }) = listing(&p) else { panic!("texto") };
        assert!(content.starts_with("2 itens"), "{content}");
        assert!(content.find("a.txt").unwrap() < content.find("docs/b.txt").unwrap(), "ordenado");
        assert!(content.contains("2.0 KB") || content.contains("2 KB"), "{content}");
        assert!(listing(&d.path().join("x.txt")).is_none());
    }
}
