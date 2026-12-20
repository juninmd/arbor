//! Duplo clique nos itens com o tempo e a tolerância do sistema, como no Explorer. O do iced é fixo em
//! 300 ms (o Windows usa 500 ms por padrão e deixa o usuário mudar) e mora no estado de cada linha.

use iced::Point;
use std::time::{Duration, Instant};

/// Último clique num item: aba, índice, onde e quando.
#[derive(Debug, Default)]
pub struct Clicks {
    last: Option<(u64, usize, Point, Instant)>,
}

impl Clicks {
    /// Registra um clique e diz se ele fecha um duplo clique no mesmo item. Depois de um duplo, o
    /// próximo clique começa do zero (o terceiro não abre de novo).
    pub fn press(&mut self, tab: u64, index: usize, at: Point, now: Instant) -> bool {
        let double = self.last.is_some_and(|(t, i, p, when)| {
            t == tab && i == index && within(p, at, slop()) && now.saturating_duration_since(when) <= interval()
        });
        self.last = if double { None } else { Some((tab, index, at, now)) };
        double
    }
}

/// Mesma regra do Windows: os dois cliques dentro de um retângulo centrado no primeiro.
fn within(a: Point, b: Point, (w, h): (f32, f32)) -> bool {
    (a.x - b.x).abs() <= w / 2.0 && (a.y - b.y).abs() <= h / 2.0
}

#[cfg(windows)]
fn interval() -> Duration {
    // SAFETY: só lê uma configuração do usuário.
    let ms = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    Duration::from_millis(u64::from(ms.clamp(200, 5000)))
}

#[cfg(windows)]
fn slop() -> (f32, f32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK};
    // SAFETY: só lê métricas do sistema.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK)) };
    (w.max(4) as f32, h.max(4) as f32)
}

#[cfg(not(windows))]
fn interval() -> Duration {
    Duration::from_millis(500)
}

#[cfg(not(windows))]
fn slop() -> (f32, f32) {
    (8.0, 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Point = Point::new(100.0, 50.0);

    #[test]
    fn slower_than_iced_still_counts() {
        // 450 ms: o iced perdia, o Explorer abre
        let (mut c, t0) = (Clicks::default(), Instant::now());
        assert!(!c.press(1, 3, AT, t0));
        assert!(c.press(1, 3, AT, t0 + Duration::from_millis(450)));
    }

    #[test]
    fn too_slow_is_two_single_clicks() {
        let (mut c, t0) = (Clicks::default(), Instant::now());
        c.press(1, 3, AT, t0);
        assert!(!c.press(1, 3, AT, t0 + interval() + Duration::from_millis(1)));
    }

    #[test]
    fn another_item_tab_or_far_away_is_not_double() {
        let (mut c, t0) = (Clicks::default(), Instant::now());
        let soon = t0 + Duration::from_millis(100);
        c.press(1, 3, AT, t0);
        assert!(!c.press(1, 4, AT, soon));
        c.press(1, 3, AT, t0);
        assert!(!c.press(2, 3, AT, soon));
        c.press(1, 3, AT, t0);
        assert!(!c.press(1, 3, Point::new(AT.x + 40.0, AT.y), soon));
    }

    #[test]
    fn third_click_starts_over() {
        let (mut c, t0) = (Clicks::default(), Instant::now());
        c.press(1, 3, AT, t0);
        assert!(c.press(1, 3, AT, t0 + Duration::from_millis(100)));
        assert!(!c.press(1, 3, AT, t0 + Duration::from_millis(200)));
    }
}
