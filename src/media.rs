//! Preview (Espaço) e miniaturas, gerados pelo vislo-core fora da thread da interface.

use iced::widget::image::Handle;
use iced::widget::markdown;
use iced::Color;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use tokio::sync::Semaphore;
use vislo_core::{decode, exif_info, formats, resize};

pub const THUMB_SIZE: u32 = 256;
const PREVIEW_MAX: u32 = 2048;

mod binary;
mod document;
mod format;
mod markup;
pub mod player;
mod rich;
mod textual;
pub use rich::clock;
pub use textual::decode_text;

#[derive(Debug, Clone)]
pub enum Preview {
    #[allow(dead_code)] // largura/altura reais da imagem decodificada; usadas nos testes
    Image {
        handle: Handle,
        width: u32,
        height: u32,
        info: Vec<(String, String)>,
    },
    Text {
        content: String,
        truncated: bool,
    },
    /// Código ou dados com realce: trechos (texto, cor); `source` é o mesmo texto sem cores.
    Code {
        spans: Vec<(String, Color)>,
        source: String,
        truncated: bool,
    },
    Markdown {
        items: Vec<markdown::Item>,
        source: String,
        truncated: bool,
    },
    Table {
        header: Vec<String>,
        rows: Vec<Vec<String>>,
        /// Linhas que não couberam na prévia.
        more: usize,
        truncated: bool,
    },
    Folder {
        dirs: usize,
        files: usize,
        bytes: u64,
        more: bool,
    },
    /// Áudio, vídeo ou GIF que dá para tocar na prévia.
    Media {
        /// Capa ou um quadro.
        poster: Option<Handle>,
        /// Forma de onda (só áudio).
        wave: Option<Handle>,
        info: Vec<(String, String)>,
        /// Segundos; 0 quando o arquivo não informa.
        duration: f64,
        /// Tamanho dos quadros ao tocar; `None` é só áudio.
        frame: Option<(u32, u32)>,
        sound: bool,
        /// GIF: toca sozinho, sem parar.
        looping: bool,
    },
    Other {
        info: Vec<(String, String)>,
    },
    Error(String),
}

/// Decodificações pesadas em paralelo, mas sem afogar a máquina.
static SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8)));

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let _permit = SLOTS.acquire().await.ok()?;
    tokio::task::spawn_blocking(f).await.ok()
}

impl Preview {
    /// Só áudio, ainda sem a forma de onda: ela vem numa segunda leitura (`wave`).
    pub fn needs_wave(&self) -> bool {
        matches!(self, Preview::Media { wave: None, frame: None, sound: true, .. })
    }

    /// Começo do conteúdo em texto simples, para o painel de detalhes.
    pub fn head(&self, lines: usize) -> Option<String> {
        let first = |s: &str| s.lines().take(lines).collect::<Vec<_>>().join("\n");
        match self {
            Preview::Text { content, .. } => Some(first(content)),
            Preview::Code { source, .. } | Preview::Markdown { source, .. } => Some(first(source)),
            Preview::Table { header, rows, .. } => {
                Some(std::iter::once(header).chain(rows).take(lines).map(|r| r.join(" | ")).collect::<Vec<_>>().join("\n"))
            }
            _ => None,
        }
    }
}

/// Onde um arquivo está sendo mostrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    Preview,
    Details,
}

/// O arquivo mostrado agora em cada lugar. Passando rápido pelos arquivos, o pedido de quem já ficou para trás desiste
/// antes de começar, em vez de ocupar a fila na frente do arquivo onde o usuário parou.
static FOCUS: LazyLock<Mutex<HashMap<Spot, PathBuf>>> = LazyLock::new(Mutex::default);

pub fn focus(spot: Spot, path: &Path) {
    if let Ok(mut f) = FOCUS.lock() {
        f.insert(spot, path.to_path_buf());
    }
}

pub fn in_focus(path: &Path) -> bool {
    FOCUS.lock().map_or(true, |f| f.values().any(|p| p == path))
}

/// `raw` pede o arquivo como está no disco (texto, ou hexadecimal se for binário), sem formatação.
pub fn preview(path: PathBuf, raw: bool) -> impl std::future::Future<Output = Preview> {
    focus(Spot::Preview, &path);
    async move {
        let job = move || {
            if !in_focus(&path) {
                // descartado na chegada: a prévia já mostra outro arquivo
                Preview::Error(String::new())
            } else if raw {
                load_raw(&path)
            } else {
                load_preview(&path)
            }
        };
        blocking(job).await.unwrap_or_else(|| Preview::Error("falhou".into()))
    }
}

/// Forma de onda de um áudio, depois da prévia: decodificar o arquivo inteiro leva ~1 s a cada 5 min de música.
pub async fn wave(path: PathBuf) -> Option<Handle> {
    blocking(move || in_focus(&path).then(|| rich::wave(&path)).flatten()).await.flatten()
}

/// Resultado de um pedido de miniatura.
#[derive(Debug, Clone)]
pub enum Thumb {
    Ready(Handle),
    /// Sem miniatura para este arquivo; não adianta pedir de novo.
    Failed,
    /// O arquivo saiu da janela visível antes de começar: nada foi gerado.
    Skipped,
}

/// Janela visível de cada aba. Com a roda rápida a fila enche de pedidos de linhas que já passaram; sem isto
/// a miniatura da linha onde o usuário parou esperaria atrás de todas elas.
static WINDOWS: LazyLock<Mutex<HashMap<u64, HashSet<PathBuf>>>> = LazyLock::new(Mutex::default);

/// Declara o que a aba `tab` mostra agora (substitui a janela anterior).
pub fn want(tab: u64, paths: &[PathBuf]) {
    if let Ok(mut w) = WINDOWS.lock() {
        w.insert(tab, paths.iter().cloned().collect());
    }
}

fn is_wanted(path: &Path) -> bool {
    WINDOWS.lock().map_or(true, |w| w.values().any(|set| set.contains(path)))
}

pub async fn thumbnail(path: PathBuf) -> Thumb {
    let cache = crate::thumbs::cache_dir();
    let task = blocking(move || {
        if !is_wanted(&path) {
            return Thumb::Skipped;
        }
        let _ = std::fs::create_dir_all(&cache);
        match crate::thumbs::generate(&cache, &path, THUMB_SIZE) {
            Ok(bytes) => Thumb::Ready(Handle::from_bytes(bytes)),
            Err(_) => Thumb::Failed,
        }
    });
    task.await.unwrap_or(Thumb::Failed)
}

pub fn is_image(path: &Path) -> bool {
    formats::is_image(path)
}

pub fn load_preview(path: &Path) -> Preview {
    let path = &match arbor_core::materialize::real(path) {
        Ok(p) => p,
        Err(e) => return Preview::Error(format!("não foi possível ler: {e}")),
    };
    let Ok(meta) = std::fs::metadata(path) else { return Preview::Error("não foi possível ler".into()) };
    if meta.is_dir() {
        return folder(path);
    }
    if formats::is_image(path) {
        if let Some(p) = rich::animation(path, &meta) {
            return p;
        }
        return match image(path) {
            Ok(p) => p,
            Err(e) => Preview::Error(e),
        };
    }
    // O conteúdo de documentos vem antes da capa.
    if let Some(p) = document::package(path) {
        return p;
    }
    // Formatos binários com leitor próprio (fontes, SQLite, 3D...).
    if let Some(p) = binary::load(path) {
        return p;
    }
    // Capa ou página renderizada, depois texto, depois o conteúdo de compactados, e por último os bytes crus.
    if let Some(p) = rich::media(path, &meta) {
        return p;
    }
    if let Some(p) = rich::listing(path) {
        return p;
    }
    if let Some(p) = textual::load(path) {
        return p;
    }
    if let Some(p) = rich::hex(path, meta.len()) {
        return p;
    }
    bare(&meta)
}

/// Só tamanho e data: arquivo vazio ou ilegível.
fn bare(meta: &std::fs::Metadata) -> Preview {
    let mut info = vec![("Tamanho".into(), arbor_core::human_size(meta.len()))];
    info.push(("Modificado".into(), arbor_core::human_time(meta.modified().ok())));
    Preview::Other { info }
}

pub fn load_raw(path: &Path) -> Preview {
    let path = &match arbor_core::materialize::real(path) {
        Ok(p) => p,
        Err(e) => return Preview::Error(format!("não foi possível ler: {e}")),
    };
    let Ok(meta) = std::fs::metadata(path) else { return Preview::Error("não foi possível ler".into()) };
    if meta.is_dir() {
        return folder(path);
    }
    textual::raw(path).or_else(|| rich::hex(path, meta.len())).unwrap_or_else(|| bare(&meta))
}

fn image(path: &Path) -> Result<Preview, String> {
    let img = decode::load_fit(path, PREVIEW_MAX, PREVIEW_MAX)?;
    let img = resize::fit_owned(img, PREVIEW_MAX, PREVIEW_MAX, fast_image_resize::FilterType::CatmullRom)?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let meta = exif_info::info(path);
    let mut info = vec![
        ("Formato".to_string(), meta.format.clone()),
        ("Dimensões".to_string(), format!("{} × {}", meta.width.unwrap_or(width), meta.height.unwrap_or(height))),
        ("Tamanho".to_string(), arbor_core::human_size(meta.size)),
    ];
    if let Some(c) = meta.color {
        info.push(("Cor".into(), c));
    }
    info.extend(meta.rows.into_iter().take(14).map(|r| (r.key.to_string(), r.value)));
    Ok(Preview::Image { handle: Handle::from_rgba(width, height, rgba.into_raw()), width, height, info })
}

fn folder(path: &Path) -> Preview {
    const LIMIT: usize = 20_000;
    let (mut dirs, mut files, mut bytes, mut more) = (0, 0, 0, false);
    if let Ok(rd) = std::fs::read_dir(path) {
        for (i, e) in rd.flatten().enumerate() {
            if i >= LIMIT {
                more = true;
                break;
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => dirs += 1,
                Ok(m) => {
                    files += 1;
                    bytes += m.len();
                }
                Err(_) => {}
            }
        }
    }
    Preview::Folder { dirs, files, bytes, more }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_de_arquivo_dentro_de_zip() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("notas");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("a.rs"), "fn main() {}\n").unwrap();
        let zip = d.path().join("pacote.zip");
        arbor_core::archive::compress_zip(&[src], &zip, |_, _| true).unwrap();
        let inside = zip.join("notas/a.rs");
        assert!(matches!(load_preview(&inside), Preview::Code { .. }), "lê a cópia extraída, não o caminho virtual");
        assert!(matches!(load_raw(&inside), Preview::Text { content, .. } if content == "fn main() {}\n"));
        assert!(matches!(load_preview(&zip.join("notas/sumiu.rs")), Preview::Error(_)));
    }

    #[test]
    fn preview_de_texto_e_pasta() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("a.rs");
        std::fs::write(&t, "fn main() {}\n").unwrap();
        assert!(matches!(load_preview(&t), Preview::Code { .. }), "código vem realçado");
        assert!(matches!(load_raw(&t), Preview::Text { content, .. } if content == "fn main() {}\n"), "bruto é o arquivo");
        let b = d.path().join("b.bin");
        std::fs::write(&b, [0u8, 1, 2, 3]).unwrap();
        assert!(matches!(load_preview(&b), Preview::Text { content, .. } if content.contains("00 01 02 03")), "binário vira hexadecimal");
        let vazio = d.path().join("vazio.bin");
        std::fs::write(&vazio, []).unwrap();
        assert!(matches!(load_preview(&vazio), Preview::Other { .. }), "vazio só tem as informações");
        assert!(matches!(load_preview(d.path()), Preview::Folder { files: 3, .. }));
    }

    #[test]
    fn miniatura_de_quem_saiu_da_tela_nao_e_gerada() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 255, 0, 255])).save(&p).unwrap();
        let tab = 9_001;
        want(tab, std::slice::from_ref(&p));
        assert!(matches!(pollster_block(thumbnail(p.clone())), Thumb::Ready(_)), "na janela: gera");
        want(tab, &[]);
        assert!(matches!(pollster_block(thumbnail(p)), Thumb::Skipped), "fora da janela: desiste sem gerar");
    }

    fn pollster_block<T>(f: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    #[test]
    fn audio_aparece_sem_esperar_a_forma_de_onda() {
        if std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("ffmpeg ausente: teste da forma de onda não roda nesta máquina");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let song = d.path().join("faixa.mp3");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "sine=f=440:d=20", "-c:a", "libmp3lame"])
            .arg(&song)
            .status()
            .unwrap();
        assert!(ok.success());
        assert!(load_preview(&song).needs_wave(), "decodificar o áudio inteiro não pode segurar a prévia");

        focus(Spot::Details, &d.path().join("outro.mp3"));
        focus(Spot::Preview, &d.path().join("outro.mp3"));
        assert!(pollster_block(wave(song.clone())).is_none(), "o cursor já passou: desiste sem rodar o ffmpeg");

        focus(Spot::Preview, &song);
        assert!(pollster_block(wave(song.clone())).is_some(), "em foco: gera a onda");
        assert!(!load_preview(&song).needs_wave(), "da segunda vez a onda vem do cache, junto com a prévia");
    }

    #[test]
    fn preview_de_imagem() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.png");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255])).save(&p).unwrap();
        match load_preview(&p) {
            Preview::Image { width, height, .. } => assert_eq!((width, height), (40, 20)),
            other => panic!("esperava imagem, veio {other:?}"),
        }
    }
}
