//! Tamanho da janela ao abrir. O padrão não cabe num monitor de notebook antigo (1366×768): sem ajuste os botões de
//! fechar e o fim da lista ficam fora da tela.

use iced::Size;

pub const DEFAULT: Size = Size::new(1320.0, 840.0);
/// Cabe num monitor de 640×480 com a barra de tarefas à mostra.
pub const MIN: Size = Size::new(640.0, 420.0);
/// Barra de tarefas ou dock: o sistema informa o monitor inteiro, não a área livre.
const TASKBAR: f32 = 48.0;

/// Tamanho que a janela assume (e ao qual volta ao ser restaurada) quando o padrão não cabe em `monitor`.
/// `None`: o padrão cabe, nada muda.
pub fn shrunk(monitor: Size) -> Option<Size> {
    let fits = DEFAULT.width <= monitor.width && DEFAULT.height + TASKBAR <= monitor.height;
    let side = |default: f32, screen: f32, min: f32| (screen * 0.9).min(default).max(min).round();
    (!fits && monitor.width > 0.0 && monitor.height > 0.0)
        .then(|| Size::new(side(DEFAULT.width, monitor.width, MIN.width), side(DEFAULT.height, monitor.height - TASKBAR, MIN.height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_janela_padrao_so_encolhe_onde_nao_cabe() {
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1080.0), (3440.0, 1440.0), (5120.0, 1440.0), (1600.0, 900.0)] {
            assert_eq!(shrunk(Size::new(w, h)), None, "{w}x{h} já comporta o padrão");
        }
        // o último é um 1366×768 com escala de 150 %
        for (w, h) in [(640.0, 480.0), (800.0, 600.0), (1024.0, 600.0), (1366.0, 768.0), (1280.0, 1024.0), (911.0, 512.0)] {
            let s = shrunk(Size::new(w, h)).expect("não cabe");
            assert!(s.width <= w && s.height <= h, "{s:?} passa de {w}x{h}");
            assert!(s.width >= MIN.width && s.height >= MIN.height);
        }
    }

    #[test]
    fn monitor_sem_tamanho_nao_encolhe_a_janela() {
        assert_eq!(shrunk(Size::ZERO), None);
    }
}
