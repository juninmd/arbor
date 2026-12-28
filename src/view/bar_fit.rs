//! O que cabe na linha do endereço de um painel. Num painel apertado (painel duplo em tela pequena) o caminho sumia e o
//! seletor de modo saía pela borda; agora saem primeiro as peças que também estão em outro lugar.

const PAD: f32 = 20.0;
const GAP: f32 = 8.0;
const NAV_BUTTON: f32 = 30.0;
const NAV_PAD: f32 = 6.0;
const SWITCH: f32 = 70.0;
/// Painel mais estreito que isto: filtro menor.
const NARROW: f32 = 640.0;
/// Lugar que o caminho tenta manter: o nome da pasta atual e o "«".
pub const CRUMBS_MIN: f32 = 150.0;
/// Só a lupa: volta a crescer quando se digita (Ctrl+F continua valendo).
const FILTER_ICON: f32 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarFit {
    pub terminal: bool,
    pub forward: bool,
    pub up: bool,
    /// Seletor lista/grade; sem ele, o menu Visualizar troca o modo.
    pub switch: bool,
    pub filter: f32,
    pub hint: bool,
}

impl BarFit {
    pub fn new(width: f32, filtering: bool) -> BarFit {
        let narrow = width < NARROW;
        let filter = match (narrow, filtering) {
            (true, true) => 165.0,
            (true, false) => 126.0,
            (false, true) => 240.0,
            (false, false) => 196.0,
        };
        let mut fit = BarFit { terminal: true, forward: true, up: true, switch: true, filter, hint: !narrow };
        // da peça que menos faz falta para a que mais faz
        let steps: [fn(&mut BarFit, bool); 5] = [
            |f, _| f.terminal = false,
            |f, _| f.switch = false,
            |f, _| f.forward = false,
            |f, filtering| f.filter = if filtering { 110.0 } else { FILTER_ICON },
            |f, _| f.up = false,
        ];
        for step in steps {
            if fit.crumbs(width) >= CRUMBS_MIN {
                break;
            }
            step(&mut fit, filtering);
        }
        fit
    }

    /// Só a lupa está à mostra: não há lugar para a palavra "Filtrar".
    pub fn icon_only(&self) -> bool {
        self.filter <= FILTER_ICON
    }

    /// Largura que sobra para o caminho.
    pub fn crumbs(&self, width: f32) -> f32 {
        let buttons = 1 + self.forward as u8 + self.up as u8 + self.terminal as u8;
        let nav = NAV_PAD + NAV_BUTTON * buttons as f32;
        let switch = if self.switch { SWITCH + GAP } else { 0.0 };
        width - PAD - nav - GAP - self.filter - GAP - switch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painel_largo_mostra_tudo() {
        let f = BarFit::new(1320.0, false);
        assert!(f.terminal && f.forward && f.up && f.switch && f.hint && !f.icon_only());
        // painel duplo na janela padrão também não perde nada
        let f = BarFit::new(538.0, false);
        assert!(f.terminal && f.switch && !f.icon_only());
    }

    #[test]
    fn o_caminho_nunca_some_num_painel_apertado() {
        // painel duplo em 1024, 800 e 640 px
        for (w, min) in [(391.0, CRUMBS_MIN), (307.0, CRUMBS_MIN), (229.0, 110.0)] {
            assert!(BarFit::new(w, false).crumbs(w) >= min, "{w}: {}", BarFit::new(w, false).crumbs(w));
            assert!(BarFit::new(w, true).crumbs(w) > 0.0, "com filtro digitado nada sai pela borda ({w})");
        }
    }

    #[test]
    fn a_primeira_peca_a_sair_e_o_terminal() {
        let f = BarFit::new(490.0, false);
        assert!(!f.terminal && f.switch, "{f:?}");
    }
}
