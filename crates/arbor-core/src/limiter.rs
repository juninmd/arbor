//! Limite de velocidade de uma cópia: as threads reservam fatias de tempo numa fila única, então o limite vale
//! para o total e não por thread.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Limiter {
    bytes_per_sec: u64,
    next: Mutex<Instant>,
}

impl Limiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        Limiter { bytes_per_sec: bytes_per_sec.max(1), next: Mutex::new(Instant::now()) }
    }

    /// Reserva `bytes` e diz quanto esperar até a fatia deles terminar (já descontada a fila das outras threads).
    pub fn reserve(&self, now: Instant, bytes: u64) -> Duration {
        let mut next = self.next.lock().unwrap();
        let start = (*next).max(now);
        *next = start + Duration::from_secs_f64(bytes as f64 / self.bytes_per_sec as f64);
        (*next).saturating_duration_since(now)
    }

    pub fn throttle(&self, bytes: u64) {
        let wait = self.reserve(Instant::now(), bytes);
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espera_proporcional_ao_que_foi_reservado() {
        let l = Limiter::new(1000);
        let t0 = Instant::now();
        let w = l.reserve(t0, 500);
        assert!(w >= Duration::from_millis(490) && w <= Duration::from_millis(510), "{w:?}");
        let w = l.reserve(t0, 500);
        assert!(w >= Duration::from_millis(990), "as reservas se acumulam entre threads: {w:?}");
    }
}
