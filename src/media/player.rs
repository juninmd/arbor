//! Tocar áudio, vídeo e GIF dentro da prévia, com o ffmpeg e o ffplay (opcionais).
//!
//! O ffmpeg decodifica e o arbor repassa: os quadros vão para a tela e o som para o ffplay. Como tudo passa
//! por canos do próprio arbor, se ele fechar os dois processos terminam sozinhos. Nada passa por shell.

use iced::futures::channel::mpsc;
use iced::widget::image::Handle;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Quadros por segundo e caixa máxima do vídeo na prévia. A caixa fica abaixo de 2 MiB em RGBA: acima disso o
/// iced envia cada imagem à placa em segundo plano, e um vídeo piscaria.
const FPS: f64 = 24.0;
pub const MAX_W: u32 = 960;
pub const MAX_H: u32 = 540;
/// PCM que vai para o ffplay: 48 kHz, estéreo, 16 bits.
const BYTES_PER_SEC: f64 = 192_000.0;
/// Quanto de som fica adiantado no ffplay, em segundos.
const LEAD: f64 = 0.5;

#[derive(Debug, Clone)]
pub enum Event {
    /// Um quadro do vídeo e o instante dele, em segundos.
    Frame(Handle, f64),
    /// Instante atual de um áudio.
    Position(f64),
    Ended,
    Failed(String),
}

/// O que tocar: `video` é o tamanho dos quadros; `from`, o instante inicial.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub video: Option<(u32, u32)>,
    pub sound: bool,
    pub from: f64,
    /// GIF animado: recomeça sozinho.
    pub looping: bool,
}

/// Processos em andamento; ao ser descartado, mata todos.
#[derive(Default)]
pub struct Player {
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<Child>>>,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut all) = self.children.lock() {
            for mut child in all.drain(..) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn input(path: &Path) -> OsString {
    // "file:" impede que um nome como "concat:x" seja lido como protocolo
    let mut input = OsString::from("file:");
    input.push(path);
    input
}

fn decoder(path: &Path, spec: &Spec) -> std::process::Command {
    let mut cmd = crate::proc::background("ffmpeg");
    cmd.args(["-nostdin", "-v", "error"]);
    if spec.looping {
        cmd.args(["-stream_loop", "-1"]);
    }
    if spec.from > 0.0 {
        cmd.arg("-ss").arg(format!("{:.3}", spec.from));
    }
    cmd.arg("-i").arg(input(path));
    cmd
}

impl Player {
    /// Guarda o processo para matá-lo junto; devolve a saída e a entrada dele.
    fn spawn(
        &self,
        mut cmd: std::process::Command,
        stdin: Stdio,
        stdout: Stdio,
    ) -> Result<(Option<std::process::ChildStdin>, Option<std::process::ChildStdout>), String> {
        let name = cmd.get_program().to_string_lossy().into_owned();
        let mut child = cmd.stdin(stdin).stdout(stdout).stderr(Stdio::null()).spawn().map_err(|e| format!("{name}: {e}"))?;
        let pipes = (child.stdin.take(), child.stdout.take());
        self.children.lock().map_err(|_| "estado inválido".to_string())?.push(child);
        Ok(pipes)
    }

    /// Começa a tocar. Os eventos chegam pelo receptor até `Ended` ou até o `Player` ser descartado.
    pub fn start(path: &Path, spec: Spec) -> (Player, mpsc::Receiver<Event>) {
        let player = Player::default();
        let (mut tx, rx) = mpsc::channel(2);
        if let Err(e) = player.run(path, spec, &tx) {
            let _ = tx.try_send(Event::Failed(e));
        }
        (player, rx)
    }

    fn run(&self, path: &Path, spec: Spec, tx: &mpsc::Sender<Event>) -> Result<(), String> {
        if spec.sound {
            // com vídeo, quem avisa o instante são os quadros
            self.sound(path, spec, spec.video.is_none().then(|| tx.clone()))?;
        }
        if let Some((w, h)) = spec.video {
            self.video(path, spec, (w, h), tx.clone())?;
        }
        Ok(())
    }

    fn sound(&self, path: &Path, spec: Spec, tx: Option<mpsc::Sender<Event>>) -> Result<(), String> {
        let mut dec = decoder(path, &spec);
        dec.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "wav", "-"]);
        let (_, pcm) = self.spawn(dec, Stdio::null(), Stdio::piped())?;
        let mut play = crate::proc::background("ffplay");
        play.args(["-v", "error", "-nodisp", "-autoexit", "-probesize", "32768", "-analyzeduration", "0", "-i", "pipe:0"]);
        let (speaker, _) = self.spawn(play, Stdio::piped(), Stdio::null())?;
        let (Some(mut pcm), Some(mut speaker)) = (pcm, speaker) else { return Err("sem canal de áudio".into()) };
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            let (mut total, mut start) = (0u64, None::<Instant>);
            let mut clock = Clock { tx, from: spec.from, told: Instant::now() };
            while !stop.load(Ordering::Relaxed) {
                let n = match pcm.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let begun = *start.get_or_insert_with(Instant::now);
                // o ffplay guarda minutos de som se deixarem: entregando no tempo real, pausar é imediato e,
                // se o arbor fechar, nada continua tocando
                while !stop.load(Ordering::Relaxed) && total as f64 / BYTES_PER_SEC > begun.elapsed().as_secs_f64() + LEAD {
                    std::thread::sleep(Duration::from_millis(20));
                    clock.tick(begun, total);
                }
                if speaker.write_all(&buf[..n]).is_err() {
                    break;
                }
                total += n as u64;
                clock.tick(begun, total);
            }
            // o fim do arquivo chega antes do fim do som
            while let Some(begun) =
                start.filter(|s| !stop.load(Ordering::Relaxed) && s.elapsed().as_secs_f64() < total as f64 / BYTES_PER_SEC)
            {
                std::thread::sleep(Duration::from_millis(20));
                clock.tick(begun, total);
            }
            drop(speaker);
            if let Some(tx) = clock.tx {
                finish(tx, &stop);
            }
        });
        Ok(())
    }

    fn video(&self, path: &Path, spec: Spec, (w, h): (u32, u32), mut tx: mpsc::Sender<Event>) -> Result<(), String> {
        let mut dec = decoder(path, &spec);
        let filter = format!("fps={FPS},scale={w}:{h}");
        dec.args(["-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        let (_, frames) = self.spawn(dec, Stdio::null(), Stdio::piped())?;
        let Some(mut frames) = frames else { return Err("sem canal de vídeo".into()) };
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let size = w as usize * h as usize * 4;
            let mut start = None;
            let mut n = 0u64;
            while !stop.load(Ordering::Relaxed) {
                let mut frame = vec![0; size];
                if frames.read_exact(&mut frame).is_err() {
                    break;
                }
                let due = Duration::from_secs_f64(n as f64 / FPS);
                let start = *start.get_or_insert_with(Instant::now);
                if let Some(wait) = due.checked_sub(start.elapsed()) {
                    std::thread::sleep(wait);
                }
                // interface ocupada: o quadro é descartado, o relógio não atrasa
                let _ = tx.try_send(Event::Frame(Handle::from_rgba(w, h, frame), spec.from + due.as_secs_f64()));
                n += 1;
            }
            if n == 0 && !stop.load(Ordering::Relaxed) {
                let _ = tx.try_send(Event::Failed("o ffmpeg não conseguiu ler o vídeo".into()));
            }
            finish(tx, &stop);
        });
        Ok(())
    }
}

/// Avisa o instante de um áudio algumas vezes por segundo.
struct Clock {
    tx: Option<mpsc::Sender<Event>>,
    from: f64,
    told: Instant,
}

impl Clock {
    fn tick(&mut self, begun: Instant, written: u64) {
        let Some(tx) = self.tx.as_mut().filter(|_| self.told.elapsed() >= Duration::from_millis(200)) else { return };
        self.told = Instant::now();
        let heard = begun.elapsed().as_secs_f64().min(written as f64 / BYTES_PER_SEC);
        let _ = tx.try_send(Event::Position(self.from + heard));
    }
}

/// `Ended` não pode se perder: insiste enquanto o canal estiver cheio e alguém o ouvir.
fn finish(mut tx: mpsc::Sender<Event>, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        match tx.try_send(Event::Ended) {
            Err(e) if e.is_full() => std::thread::sleep(Duration::from_millis(20)),
            _ => break,
        }
    }
}

/// Tamanho dos quadros: o do vídeo (com pixels quadrados) dentro da caixa, em números pares.
pub fn frame_size(width: u64, height: u64, aspect: f64, rotated: bool) -> (u32, u32) {
    let (mut w, mut h) = (width.max(1) as f64 * aspect, height.max(1) as f64);
    if rotated {
        std::mem::swap(&mut w, &mut h);
    }
    let scale = (f64::from(MAX_W) / w).min(f64::from(MAX_H) / h).min(1.0);
    let even = |v: f64| (((v * scale / 2.0).round() as u32) * 2).max(2);
    (even(w), even(h))
}

/// Forma de onda do áudio inteiro (PNG).
pub fn waveform(path: &Path) -> Option<Vec<u8>> {
    let mut cmd = crate::proc::background("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-i"]).arg(input(path));
    cmd.args(["-filter_complex", "aformat=channel_layouts=mono,showwavespic=s=960x180:scale=sqrt:colors=0x4cc2ff"]);
    cmd.args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"]);
    crate::thumbs::run(cmd).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadro_maximo_vai_a_placa_no_mesmo_desenho() {
        const LIMITE_DO_ICED: u32 = 2 * 1024 * 1024;
        const { assert!(MAX_W * MAX_H * 4 < LIMITE_DO_ICED) };
    }

    #[test]
    fn quadro_cabe_na_caixa_sem_distorcer() {
        assert_eq!(frame_size(1920, 1080, 1.0, false), (960, 540));
        assert_eq!(frame_size(1080, 1920, 1.0, false), (304, 540), "vídeo em pé");
        assert_eq!(frame_size(1920, 1080, 1.0, true), (304, 540), "gravado deitado, mostrado em pé");
        assert_eq!(frame_size(720, 576, 64.0 / 45.0, false), (960, 540), "pixels retangulares");
        assert_eq!(frame_size(100, 51, 1.0, false), (100, 52), "pequeno não amplia");
    }

    fn drain(rx: &mut mpsc::Receiver<Event>, limit: Duration) -> Vec<Event> {
        let (start, mut got) = (Instant::now(), Vec::new());
        while start.elapsed() < limit {
            match rx.try_recv() {
                Ok(e) => {
                    let end = matches!(e, Event::Ended);
                    got.push(e);
                    if end {
                        break;
                    }
                }
                Err(e) if e.is_closed() => break,
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        got
    }

    #[test]
    fn video_entrega_quadros_no_ritmo_e_termina() {
        if std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("ffmpeg ausente: teste de reprodução não roda nesta máquina");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("clip.mp4");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "color=red:s=64x48:d=0.5", "-pix_fmt", "yuv420p"])
            .arg(&p)
            .status()
            .unwrap();
        assert!(ok.success());
        let start = Instant::now();
        let (_player, mut rx) = Player::start(&p, Spec { video: Some((64, 48)), sound: false, from: 0.0, looping: false });
        let events = drain(&mut rx, Duration::from_secs(10));
        assert!(events.iter().filter(|e| matches!(e, Event::Frame(..))).count() >= 6, "{events:?}");
        assert!(matches!(events.last(), Some(Event::Ended)));
        assert!(start.elapsed() >= Duration::from_millis(400), "meio segundo de vídeo não passa num piscar");
    }

    #[test]
    fn descartar_o_player_para_um_video_em_loop() {
        if std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.gif");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=32x32:d=0.3"])
            .arg(&p)
            .status()
            .unwrap();
        assert!(ok.success());
        let (player, mut rx) = Player::start(&p, Spec { video: Some((32, 32)), sound: false, from: 0.0, looping: true });
        // o GIF tem 7 quadros a 24 fps: passar disso prova o loop. Espera os quadros, não um prazo curto
        let (start, mut frames) = (Instant::now(), 0);
        while frames <= 12 && start.elapsed() < Duration::from_secs(20) {
            frames += drain(&mut rx, Duration::from_millis(100)).len();
        }
        assert!(frames > 12, "o loop passa do fim: {frames}");
        drop(player);
        let after = drain(&mut rx, Duration::from_secs(2));
        assert!(after.len() <= 3, "parou: {}", after.len());
    }
}
