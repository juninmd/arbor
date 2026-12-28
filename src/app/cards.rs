//! Cartões de operações concluídas: o resultado fica na tela com tempo, velocidade média e, na última
//! operação desfazível, o botão Desfazer. Erros ficam até serem dispensados. Modelo puro, sem janela.

use crate::i18n::trf;
use std::time::Duration;

pub const MAX: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: u64,
    pub text: String,
    pub detail: String,
    pub error: bool,
    /// Só o cartão da operação mais recente pode desfazer: o Desfazer age sobre o topo da pilha.
    pub undo: bool,
}

#[derive(Debug, Default)]
pub struct Cards {
    pub items: Vec<Card>,
    next: u64,
}

impl Cards {
    pub fn push(&mut self, text: String, detail: String, error: bool, undo: bool) -> u64 {
        if undo {
            self.forget_undo();
        }
        // O mesmo erro de novo (tentou de novo, ou várias operações iguais): um cartão só, que sobe para o topo.
        if error {
            self.items.retain(|c| !(c.error && c.text == text));
        }
        self.next += 1;
        let id = self.next;
        self.items.push(Card { id, text, detail, error, undo });
        while self.items.len() > MAX {
            // Sai o mais antigo que não seja erro; erro só sai por dispensa ou se só há erros.
            let i = self.items.iter().position(|c| !c.error).unwrap_or(0);
            self.items.remove(i);
        }
        id
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|c| c.id != id);
    }

    /// Chamado quando algo desfaz ou outra operação entra na pilha: nenhum cartão antigo pode mais desfazer.
    pub fn forget_undo(&mut self) {
        self.items.iter_mut().for_each(|c| c.undo = false);
    }
}

/// "1,2 GB em 8 s · 150 MB/s": vazio quando foi tão rápido que a velocidade não diz nada.
pub fn detail(bytes: u64, took: Duration) -> String {
    let secs = took.as_secs_f64();
    if bytes < 1000 || secs < 1.0 {
        return String::new();
    }
    let speed = arbor_core::human_size((bytes as f64 / secs) as u64);
    trf("{} em {} · {}/s", &[&arbor_core::human_size(bytes), &took_text(took), &speed])
}

fn took_text(d: Duration) -> String {
    let s = d.as_secs();
    match (s / 60, s % 60) {
        (0, s) => format!("{s} s"),
        (m, s) => format!("{m} min {s} s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_cartao_mais_recente_desfaz() {
        let mut c = Cards::default();
        c.push("copiou a".into(), String::new(), false, true);
        c.push("copiou b".into(), String::new(), false, true);
        assert_eq!(c.items.iter().map(|x| x.undo).collect::<Vec<_>>(), [false, true]);
        c.forget_undo();
        assert!(c.items.iter().all(|x| !x.undo), "depois de desfazer, nenhum cartão desfaz o item errado");
    }

    #[test]
    fn empilha_no_maximo_e_poupa_erro() {
        let mut c = Cards::default();
        let err = c.push("falhou".into(), String::new(), true, false);
        for i in 0..MAX + 2 {
            c.push(format!("ok {i}"), String::new(), false, false);
        }
        assert_eq!(c.items.len(), MAX);
        assert!(c.items.iter().any(|x| x.id == err), "o erro sobrevive enquanto há cartões comuns para descartar");
        c.dismiss(err);
        assert!(c.items.iter().all(|x| !x.error));
    }

    #[test]
    fn erro_repetido_vira_um_cartao_so() {
        let mut c = Cards::default();
        for _ in 0..3 {
            c.push("Erro: sem lixeira".into(), String::new(), true, false);
        }
        c.push("Erro: outro".into(), String::new(), true, false);
        let last = c.push("Erro: sem lixeira".into(), String::new(), true, false);
        assert_eq!(c.items.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["Erro: outro", "Erro: sem lixeira"]);
        assert_eq!(c.items.last().map(|x| x.id), Some(last), "o repetido sobe para o topo com id novo");
        c.push("ok".into(), String::new(), false, false);
        c.push("ok".into(), String::new(), false, false);
        assert_eq!(c.items.iter().filter(|x| x.text == "ok").count(), 2, "sucesso repetido continua aparecendo");
    }

    #[test]
    fn detalhe_so_aparece_quando_diz_alguma_coisa() {
        assert_eq!(detail(500, Duration::from_secs(9)), "");
        assert_eq!(detail(50_000_000, Duration::from_millis(300)), "");
        let d = detail(100 * 1024 * 1024, Duration::from_secs(65));
        assert!(d.contains("1 min 5 s") && d.ends_with("/s"), "{d}");
    }
}
