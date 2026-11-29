//! `ARBOR_TRACE_STALL=1` (ou um número de ms): registra cada vez que a thread da interface ficou presa por mais
//! que o limite (padrão 50 ms), e o pior bloqueio até agora.
//!
//! Como: um relógio de 10 ms entrega uma mensagem à thread da interface. Ela só chega quando a thread fica livre,
//! então o atraso da chegada é o tempo que ela ficou presa. Nada é lido da janela nem do disco.

use std::time::{Duration, Instant};

pub const PERIOD: Duration = Duration::from_millis(10);
const DEFAULT_MS: u64 = 50;

/// Limite pedido pelo ambiente; `None` desliga o detector (o padrão).
pub fn threshold_from_env() -> Option<Duration> {
    parse(std::env::var("ARBOR_TRACE_STALL").ok().as_deref())
}

fn parse(value: Option<&str>) -> Option<Duration> {
    match value?.trim() {
        "" | "0" | "false" => None,
        v => Some(Duration::from_millis(v.parse().unwrap_or(DEFAULT_MS))),
    }
}

#[derive(Debug)]
pub struct Stall {
    threshold: Duration,
    last: Instant,
    pub worst: Duration,
}

impl Stall {
    pub fn new(threshold: Duration, now: Instant) -> Self {
        Stall { threshold, last: now, worst: Duration::ZERO }
    }

    /// O relógio chegou em `now`. Devolve quanto a thread ficou presa, se passou do limite.
    pub fn tick(&mut self, now: Instant) -> Option<Duration> {
        let blocked = now.duration_since(self.last).saturating_sub(PERIOD);
        self.last = now;
        self.worst = self.worst.max(blocked);
        (blocked >= self.threshold).then_some(blocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_acusa_o_que_passa_do_limite() {
        let t0 = Instant::now();
        let mut s = Stall::new(Duration::from_millis(50), t0);
        assert_eq!(s.tick(t0 + PERIOD), None);
        let late = t0 + PERIOD + Duration::from_millis(130);
        assert_eq!(s.tick(late), Some(Duration::from_millis(120)));
        assert_eq!(s.worst, Duration::from_millis(120));
        assert_eq!(s.tick(late + PERIOD), None);
        assert_eq!(s.worst, Duration::from_millis(120), "o pior não diminui");
    }

    #[test]
    fn ambiente() {
        assert_eq!(parse(None), None);
        assert_eq!(parse(Some("0")), None);
        assert_eq!(parse(Some("1")), Some(Duration::from_millis(1)));
        assert_eq!(parse(Some("80")), Some(Duration::from_millis(80)));
        assert_eq!(parse(Some("sim")), Some(Duration::from_millis(DEFAULT_MS)));
    }
}
