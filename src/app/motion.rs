//! Animações curtas: diálogos que entram, painel de detalhes que desliza e o cartão de avisos.
//! Cada uma é um `Animation<bool>` do iced; enquanto alguma corre, a assinatura de quadros redesenha
//! a janela, e parada não custa nada. `ARBOR_NO_ANIM=1` desliga (movimento reduzido).

use super::{App, Overlay, UpdateState};
use iced::animation::Easing;
use iced::Animation;
use std::collections::{HashMap, HashSet};
use std::mem::Discriminant;
use std::time::{Duration, Instant};

/// Entrada de diálogo e menu: rápida, para não atrasar quem usa o teclado.
const OVERLAY_MS: u64 = 160;
const PANEL_MS: u64 = 220;
const NOTICE_MS: u64 = 240;
const TAB_MS: u64 = 200;
const SIDEBAR_MS: u64 = 180;
/// Aba que fecha encolhe; o conteúdo da aba que ficou ativa surge do fundo.
const CLOSE_MS: u64 = 160;
const SWITCH_MS: u64 = 140;
/// Pulso sutil na barra de endereço ao mudar de pasta, no indicador da aba ativa e no modo de visualização.
const NAV_MS: u64 = 220;
const TAB_SWITCH_MS: u64 = 180;
const VIEW_MS: u64 = 180;
/// ~60 quadros por segundo enquanto alguma animação corre.
pub const FRAME: Duration = Duration::from_millis(16);

pub struct Motion {
    overlay: Animation<bool>,
    details: Animation<bool>,
    notices: Animation<bool>,
    sidebar: Animation<bool>,
    /// Abas que acabaram de abrir e quando; o resto já está inteiro.
    tab_born: HashMap<u64, Instant>,
    tab_seen: Option<HashSet<u64>>,
    /// Abas que acabaram de fechar: (painel, posição que ocupavam, título, quando).
    tab_closing: Vec<(usize, usize, String, Instant)>,
    /// Aba ativa de cada painel e o instante da última troca.
    active_seen: Vec<u64>,
    switched: Option<Instant>,
    /// Último caminho da aba ativa e quando navegou (pulsa a pílula do endereço).
    path_seen: Option<std::path::PathBuf>,
    nav_at: Option<Instant>,
    /// Último modo (grade ou lista) da aba ativa e quando trocou.
    grid_seen: Option<bool>,
    view_at: Option<Instant>,
}

impl Default for Motion {
    fn default() -> Self {
        Motion {
            overlay: anim(OVERLAY_MS),
            details: anim(PANEL_MS),
            notices: anim(NOTICE_MS),
            sidebar: anim(SIDEBAR_MS),
            tab_born: HashMap::new(),
            tab_seen: None,
            tab_closing: Vec::new(),
            active_seen: Vec::new(),
            switched: None,
            path_seen: None,
            nav_at: None,
            grid_seen: None,
            view_at: None,
        }
    }
}

fn reduced() -> bool {
    std::env::var_os("ARBOR_NO_ANIM").is_some() || !crate::prefs::flag("animations")
}

fn within(since: Instant, at: Instant, ms: u64) -> bool {
    at.saturating_duration_since(since) < Duration::from_millis(ms)
}

fn ease_out(since: Instant, at: Instant, ms: u64) -> f32 {
    let t = (at.saturating_duration_since(since).as_secs_f32() / (ms as f32 / 1000.0)).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn anim(ms: u64) -> Animation<bool> {
    let ms = if reduced() { 0 } else { ms };
    Animation::new(false).duration(Duration::from_millis(ms)).easing(Easing::EaseOutCubic)
}

impl Motion {
    pub fn animating(&self, at: Instant) -> bool {
        self.overlay.is_animating(at)
            || self.details.is_animating(at)
            || self.notices.is_animating(at)
            || self.sidebar.is_animating(at)
            || self.tab_born.values().any(|b| at.saturating_duration_since(*b) < Duration::from_millis(TAB_MS))
            || self.tab_closing.iter().any(|c| within(c.3, at, CLOSE_MS))
            || self.switched.is_some_and(|b| within(b, at, SWITCH_MS.max(TAB_SWITCH_MS)))
            || self.nav_at.is_some_and(|b| within(b, at, NAV_MS))
            || self.view_at.is_some_and(|b| within(b, at, VIEW_MS))
    }

    pub fn set_sidebar(&mut self, open: bool, at: Instant) {
        if self.sidebar.value() != open {
            self.sidebar.go_mut(open, at);
        }
    }

    /// Fração aberta da barra lateral flutuante; > 0 enquanto ainda fecha.
    pub fn sidebar(&self, at: Instant) -> f32 {
        self.sidebar.interpolate(0.0, 1.0, at)
    }

    /// Registra as abas existentes; as que não estavam antes entram animadas (a primeira leitura não anima).
    pub fn observe_tabs(&mut self, ids: &[u64], at: Instant) {
        let now_ids: HashSet<u64> = ids.iter().copied().collect();
        if let Some(seen) = &self.tab_seen {
            if !reduced() {
                for id in now_ids.difference(seen) {
                    self.tab_born.insert(*id, at);
                }
            }
        }
        self.tab_born.retain(|id, b| now_ids.contains(id) && at.saturating_duration_since(*b) < Duration::from_millis(TAB_MS));
        self.tab_seen = Some(now_ids);
    }

    /// 0 → 1 enquanto a aba abre; 1 para as demais.
    pub fn tab_open(&self, id: u64, at: Instant) -> f32 {
        let Some(born) = self.tab_born.get(&id) else { return 1.0 };
        let t = (at.saturating_duration_since(*born).as_secs_f32() / (TAB_MS as f32 / 1000.0)).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }

    /// A aba `index` do painel acabou de sair: fica um fantasma que encolhe no lugar dela.
    pub fn tab_closed(&mut self, pane: usize, index: usize, title: String, at: Instant) {
        if !reduced() {
            self.tab_closing.push((pane, index, title, at));
        }
    }

    /// Fantasmas de abas fechadas na posição `index` do painel: (título, fração restante 1 → 0).
    pub fn closing_at(&self, pane: usize, index: usize, at: Instant) -> Vec<(&str, f32)> {
        self.tab_closing
            .iter()
            .filter(|c| c.0 == pane && c.1 == index && within(c.3, at, CLOSE_MS))
            .map(|c| (c.2.as_str(), 1.0 - ease_out(c.3, at, CLOSE_MS)))
            .collect()
    }

    /// Guarda a aba ativa de cada painel; trocar de aba ou de painel recomeça o surgir do conteúdo.
    pub fn observe_active(&mut self, ids: Vec<u64>, at: Instant) {
        if !self.active_seen.is_empty() && self.active_seen != ids && !reduced() {
            self.switched = Some(at);
        }
        self.active_seen = ids;
        self.tab_closing.retain(|c| within(c.3, at, CLOSE_MS));
    }

    /// 0 → 1 enquanto o conteúdo da aba nova surge; 1 em repouso.
    pub fn content(&self, at: Instant) -> f32 {
        self.switched.map_or(1.0, |b| ease_out(b, at, SWITCH_MS))
    }

    /// 0 → 1 enquanto o indicador de acento da aba ativa se expande ao trocar de aba.
    pub fn tab_indicator(&self, at: Instant) -> f32 {
        self.switched.map_or(1.0, |b| ease_out(b, at, TAB_SWITCH_MS))
    }

    /// Registra o caminho da aba ativa; mudar de pasta dispara um pulso sutil na pílula do endereço.
    pub fn observe_path(&mut self, path: &std::path::Path, at: Instant) {
        if let Some(prev) = &self.path_seen {
            if prev.as_path() != path && !reduced() {
                self.nav_at = Some(at);
            }
        }
        if self.path_seen.as_deref() != Some(path) {
            self.path_seen = Some(path.to_path_buf());
        }
    }

    /// 0 → 1 enquanto a pílula da barra de endereço assenta após navegar; 1 em repouso.
    pub fn nav_pulse(&self, at: Instant) -> f32 {
        self.nav_at.map_or(1.0, |b| ease_out(b, at, NAV_MS))
    }

    /// Registra o modo lista/grade da aba ativa; alternar dispara um pulso suave no seletor.
    pub fn observe_view(&mut self, grid: bool, at: Instant) {
        if let Some(prev) = self.grid_seen {
            if prev != grid && !reduced() {
                self.view_at = Some(at);
            }
        }
        self.grid_seen = Some(grid);
    }

    /// 0 → 1 enquanto o seletor lista/grade assenta após alternar; 1 em repouso.
    pub fn view_pulse(&self, at: Instant) -> f32 {
        self.view_at.map_or(1.0, |b| ease_out(b, at, VIEW_MS))
    }

    /// Um diálogo novo (ou de outro tipo) abriu: recomeça a entrada do zero.
    pub fn overlay_opened(&mut self, at: Instant) {
        self.overlay = anim(OVERLAY_MS).go(true, at);
    }

    pub fn overlay_closed(&mut self) {
        self.overlay = anim(OVERLAY_MS);
    }

    pub fn set_details(&mut self, on: bool, at: Instant) {
        if self.details.value() != on {
            self.details.go_mut(on, at);
        }
    }

    pub fn set_notices(&mut self, on: bool, at: Instant) {
        if self.notices.value() != on {
            // Sumir é instantâneo (o conteúdo já saiu); só a entrada anima.
            self.notices = if on { anim(NOTICE_MS).go(true, at) } else { anim(NOTICE_MS) };
        }
    }

    /// 0 → 1 enquanto o diálogo entra.
    pub fn overlay(&self, at: Instant) -> f32 {
        self.overlay.interpolate(0.0, 1.0, at)
    }

    /// Fração aberta do painel de detalhes; > 0 enquanto ainda fecha.
    pub fn details(&self, at: Instant) -> f32 {
        self.details.interpolate(0.0, 1.0, at)
    }

    pub fn notices(&self, at: Instant) -> f32 {
        self.notices.interpolate(0.0, 1.0, at)
    }
}

impl App {
    /// Depois de cada mensagem: dispara as animações do que acabou de aparecer ou sumir.
    pub(super) fn observe_motion(&mut self, before: Discriminant<Overlay>) {
        let now = Instant::now();
        if std::mem::discriminant(&self.overlay) != before {
            match self.overlay {
                Overlay::None => self.motion.overlay_closed(),
                _ => self.motion.overlay_opened(now),
            }
        }
        self.motion.set_details(self.details_on, now);
        self.motion.set_sidebar(self.sidebar_hide && self.sidebar_hover, now);
        let ids: Vec<u64> = self.panes.iter().flat_map(|p| p.tabs.iter().map(|t| t.id)).collect();
        self.motion.observe_tabs(&ids, now);
        self.motion.observe_active(self.panes.iter().map(|p| p.tab().id).collect(), now);
        let (active_path, active_grid) = {
            let active_tab = self.tab();
            (active_tab.path.clone(), active_tab.grid)
        };
        self.motion.observe_path(&active_path, now);
        self.motion.observe_view(active_grid, now);
        let notices =
            !self.jobs.is_empty() || !self.cards.items.is_empty() || self.toast.is_some() || !matches!(self.update, UpdateState::Idle);
        self.motion.set_notices(notices, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_reaches_its_end_and_stops_asking_for_frames() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        assert!(!m.animating(t0), "parado não pede quadros");
        m.set_details(true, t0);
        let mid = m.details(t0 + Duration::from_millis(PANEL_MS / 2));
        assert!(reduced() || (mid > 0.0 && mid < 1.0), "no meio está entre fechado e aberto: {mid}");
        let end = t0 + Duration::from_millis(PANEL_MS + 50);
        assert_eq!(m.details(end), 1.0);
        assert!(!m.animating(end), "terminou: a assinatura de quadros some");
    }

    #[test]
    fn new_tab_grows_in_and_old_ones_stay_whole() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        m.observe_tabs(&[1], t0);
        assert_eq!(m.tab_open(1, t0), 1.0, "a primeira leitura não anima");
        m.observe_tabs(&[1, 2], t0);
        assert_eq!(m.tab_open(1, t0), 1.0);
        let mid = m.tab_open(2, t0 + Duration::from_millis(TAB_MS / 2));
        assert!(reduced() || (mid > 0.0 && mid < 1.0), "no meio da entrada: {mid}");
        assert_eq!(m.tab_open(2, t0 + Duration::from_millis(TAB_MS + 5)), 1.0);
        assert!(!m.animating(t0 + Duration::from_millis(TAB_MS + 5)));
    }

    #[test]
    fn closed_tab_leaves_a_ghost_that_shrinks_away() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        m.tab_closed(0, 1, "a".into(), t0);
        if reduced() {
            assert!(m.closing_at(0, 1, t0).is_empty());
            return;
        }
        assert_eq!(m.closing_at(0, 1, t0)[0].1, 1.0);
        assert!(m.closing_at(0, 2, t0).is_empty(), "só na posição que ocupava");
        let end = t0 + Duration::from_millis(CLOSE_MS + 5);
        assert!(m.closing_at(0, 1, end).is_empty() && !m.animating(end));
    }

    #[test]
    fn switching_tabs_fades_content_in_but_first_read_does_not() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        m.observe_active(vec![1], t0);
        assert_eq!(m.content(t0), 1.0);
        assert_eq!(m.tab_indicator(t0), 1.0);
        m.observe_active(vec![2], t0);
        assert!(reduced() || m.content(t0) < 0.01);
        assert!(reduced() || m.tab_indicator(t0) < 0.01);
        let end = t0 + Duration::from_millis(SWITCH_MS.max(TAB_SWITCH_MS) + 5);
        assert_eq!(m.content(end), 1.0);
        assert_eq!(m.tab_indicator(end), 1.0);
        assert!(!m.animating(end));
    }

    #[test]
    fn navigating_and_toggling_view_pulse_briefly() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        m.observe_path(std::path::Path::new("/a"), t0);
        m.observe_view(false, t0);
        assert_eq!(m.nav_pulse(t0), 1.0, "primeira leitura não anima");
        assert_eq!(m.view_pulse(t0), 1.0, "primeira leitura não anima");
        m.observe_path(std::path::Path::new("/b"), t0);
        m.observe_view(true, t0);
        assert!(reduced() || m.nav_pulse(t0) < 0.01);
        assert!(reduced() || m.view_pulse(t0) < 0.01);
        let end = t0 + Duration::from_millis(NAV_MS.max(VIEW_MS) + 5);
        assert_eq!(m.nav_pulse(end), 1.0);
        assert_eq!(m.view_pulse(end), 1.0);
        assert!(!m.animating(end));
    }

    #[test]
    fn reopening_a_dialog_restarts_its_entrance() {
        let t0 = Instant::now();
        let mut m = Motion::default();
        m.overlay_opened(t0);
        let later = t0 + Duration::from_millis(OVERLAY_MS + 50);
        assert_eq!(m.overlay(later), 1.0);
        m.overlay_opened(later);
        assert!(reduced() || m.overlay(later) < 0.01, "outro diálogo entra de novo do começo");
    }
}
