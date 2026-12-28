//! Arrastar abas: reordenar dentro da barra e soltar fora dela para abrir a aba em outra janela.
//! O gesto nasce no aperto da aba (`TabPress`) e usa o mesmo mouse armado dos outros arrastos (`pointer`).

use super::drag::Gesture;
use super::{App, Message};
use crate::i18n::trf;
use crate::{computer, launch, pointer};
use iced::{Point, Task};
use std::time::{Duration, Instant};

/// Distância (px) que separa um clique de um arrasto de aba.
const START: f32 = 6.0;
/// Quanto abaixo da barra de título o mouse precisa estar para soltar virar "nova janela".
const DETACH_BELOW: f32 = 36.0;

/// Posição que a aba `from` ocupa depois de arrastar `dx` px, com `step` px por aba.
pub fn target(from: usize, dx: f32, step: f32, count: usize) -> usize {
    if count == 0 || step <= 0.0 {
        return from;
    }
    (from as isize + (dx / step).round() as isize).clamp(0, count as isize - 1) as usize
}

/// O mouse saiu da barra para baixo: soltar agora abre a aba em outra janela.
pub fn detaches(y: f32, title_h: f32) -> bool {
    y > title_h + DETACH_BELOW
}

/// Onde fica a aba ativa depois de mover a aba `from` para `to`.
pub fn active_after(active: usize, from: usize, to: usize) -> usize {
    if active == from {
        to
    } else if from < active && active <= to {
        active - 1
    } else if to <= active && active < from {
        active + 1
    } else {
        active
    }
}

impl App {
    /// O `mouse_area` do arrasto captura o aperto, então o botão da aba nunca dispara: a aba é ativada aqui, como nos navegadores.
    pub(super) fn tab_press(&mut self, pane: usize, index: usize) {
        self.active = pane;
        self.panes[pane].active = index.min(self.panes[pane].tabs.len() - 1);
        let at = pointer::get();
        self.gesture = Gesture::Tab { pane, index, from_x: at.x, moved: false };
        pointer::arm(true);
    }

    pub(super) fn tab_dragging(&mut self, at: Point) -> Task<Message> {
        let Gesture::Tab { pane, index, from_x, moved } = &mut self.gesture else { return Task::none() };
        let title_h = crate::view::TITLE_H;
        let out = detaches(at.y, title_h);
        if !*moved && (at.x - *from_x).abs() <= START && !out {
            return Task::none();
        }
        *moved = true;
        let (pane, from, fx) = (*pane, *index, *from_x);
        if out {
            return Task::none();
        }
        let count = self.panes[pane].tabs.len();
        let step = crate::view::tab_step(self, count);
        let to = target(from, at.x - fx, step, count);
        if to != from {
            self.move_tab(pane, from, to);
            if let Gesture::Tab { index, from_x, .. } = &mut self.gesture {
                *index = to;
                *from_x = fx + (to as f32 - from as f32) * step;
            }
        }
        Task::none()
    }

    /// Soltou o botão no fim de um arrasto de aba.
    pub(super) fn tab_drop(&mut self, pane: usize, index: usize, moved: bool) -> Task<Message> {
        if !moved {
            return Task::none();
        }
        self.tab_dropped = Some(Instant::now());
        if detaches(pointer::get().y, crate::view::TITLE_H) {
            return self.detach_tab(pane, index);
        }
        self.panes[pane].active = index.min(self.panes[pane].tabs.len() - 1);
        Task::none()
    }

    /// O botão da aba também dispara ao soltar depois de um arrasto, com o índice de antes: ignora esse clique.
    pub(super) fn tab_just_dropped(&mut self) -> bool {
        self.tab_dropped.take().is_some_and(|t| t.elapsed() < Duration::from_millis(250))
    }

    pub(super) fn move_tab(&mut self, pane: usize, from: usize, to: usize) {
        let p = &mut self.panes[pane];
        if from >= p.tabs.len() || to >= p.tabs.len() || from == to {
            return;
        }
        let tab = p.tabs.remove(from);
        p.tabs.insert(to, tab);
        p.active = active_after(p.active, from, to);
    }

    /// Alt+Shift+←/→: leva a aba ativa uma posição para o lado.
    pub(super) fn move_active_tab(&mut self, delta: isize) -> Task<Message> {
        let pane = self.active;
        let p = &self.panes[pane];
        let to = p.active as isize + delta;
        if to >= 0 && (to as usize) < p.tabs.len() {
            let from = p.active;
            self.move_tab(pane, from, to as usize);
        }
        Task::none()
    }

    /// Abre a pasta da aba numa janela nova e fecha a aba daqui. Não faz nada se a aba é a única ou está travada.
    pub(super) fn detach_tab(&mut self, pane: usize, index: usize) -> Task<Message> {
        let p = &self.panes[pane];
        let Some(tab) = p.tabs.get(index) else { return Task::none() };
        if p.tabs.len() < 2 {
            return self.notify("É a única aba: não há de onde tirá-la", false);
        }
        if tab.locked {
            return self.notify("Aba travada: destrave antes de abrir em outra janela", false);
        }
        let dir = (!computer::is_virtual(&tab.path)).then(|| tab.path.clone());
        match launch::new_window(dir.as_deref()) {
            Ok(()) => self.close_tab(pane, index),
            Err(e) => self.notify(trf("Não abri a janela: {}", &[&e]), true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrastar_uma_largura_de_aba_troca_com_a_vizinha() {
        assert_eq!(target(1, 0.0, 100.0, 4), 1);
        assert_eq!(target(1, 40.0, 100.0, 4), 1, "menos de meia aba não troca");
        assert_eq!(target(1, 60.0, 100.0, 4), 2);
        assert_eq!(target(2, -160.0, 100.0, 4), 0);
    }

    #[test]
    fn nunca_sai_da_lista_e_aguenta_largura_zero() {
        assert_eq!(target(1, 10_000.0, 100.0, 4), 3);
        assert_eq!(target(1, -10_000.0, 100.0, 4), 0);
        assert_eq!(target(2, 50.0, 0.0, 4), 2);
        assert_eq!(target(0, 50.0, 100.0, 0), 0);
    }

    #[test]
    fn soltar_perto_da_barra_nao_destaca() {
        assert!(!detaches(40.0, 40.0));
        assert!(!detaches(75.0, 40.0));
        assert!(detaches(80.0, 40.0));
    }

    #[test]
    fn a_aba_ativa_acompanha_o_movimento() {
        assert_eq!(active_after(1, 1, 3), 3, "a arrastada continua ativa");
        assert_eq!(active_after(2, 1, 3), 1, "quem estava no caminho recua");
        assert_eq!(active_after(2, 3, 1), 3, "e avança quando a outra vem de trás");
        assert_eq!(active_after(0, 1, 3), 0);
        assert_eq!(active_after(4, 1, 3), 4);
    }
}
