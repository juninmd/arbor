//! Assinatura do `SHA256SUMS.txt`: o SHA-256 sozinho só pega corrupção, porque quem altera uma release troca o
//! binário e a soma juntos. A chave pública fica fixada aqui (`update-pubkey.hex`) e a privada só na CI.
//! Enquanto o arquivo da chave estiver vazio a assinatura não é exigida (implantação em duas etapas).

use ed25519_compact::{PublicKey, Signature};

/// Chave pública (64 dígitos hex) fixada no binário; vazia = assinatura ainda não implantada.
const PINNED: &str = include_str!("update-pubkey.hex");

/// Chave fixada, ou `None` se ainda não foi configurada. Chave malformada é erro, nunca "sem chave".
pub fn pinned() -> Result<Option<PublicKey>, String> {
    parse_key(PINNED)
}

fn parse_key(text: &str) -> Result<Option<PublicKey>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bytes: [u8; 32] = unhex(text).ok_or("a chave de atualização embutida é inválida")?;
    PublicKey::from_slice(&bytes).map(Some).map_err(|_| "a chave de atualização embutida é inválida".to_string())
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Confere que `sig_hex` é a assinatura de `sums` pela chave `key`. O `verify` do ed25519-compact já recusa chaves fracas e `S` não canônico.
pub fn verify(key: &PublicKey, sums: &str, sig_hex: &str) -> Result<(), String> {
    let bad = || "a assinatura do SHA256SUMS não confere com a chave do arbor; a atualização foi recusada".to_string();
    let bytes: [u8; 64] = unhex(sig_hex).ok_or_else(bad)?;
    let sig = Signature::from_slice(&bytes).map_err(|_| bad())?;
    key.verify(sums.as_bytes(), &sig).map_err(|_| bad())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_compact::{KeyPair, Seed};

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn pair(seed: u8) -> KeyPair {
        KeyPair::from_seed(Seed::new([seed; 32]))
    }

    fn sign(kp: &KeyPair, msg: &str) -> String {
        hex(kp.sk.sign(msg.as_bytes(), None).as_ref())
    }

    #[test]
    fn aceita_a_assinatura_legitima() {
        let kp = pair(7);
        let sums = format!("{}  arbor-1.0.0-linux-x86_64\n", "a".repeat(64));
        assert!(verify(&kp.pk, &sums, &sign(&kp, &sums)).is_ok());
    }

    #[test]
    fn soma_adulterada_com_hash_coerente_falha() {
        // O ataque da issue 120: o binário foi trocado e o SHA256SUMS regerado para bater com ele.
        let kp = pair(7);
        let original = format!("{}  arbor-1.0.0-linux-x86_64\n", "a".repeat(64));
        let sig = sign(&kp, &original);
        let trocada = format!("{}  arbor-1.0.0-linux-x86_64\n", "b".repeat(64));
        assert!(verify(&kp.pk, &trocada, &sig).is_err());
    }

    #[test]
    fn assinatura_de_outra_chave_ou_malformada_falha() {
        let kp = pair(7);
        let sums = "x\n";
        assert!(verify(&kp.pk, sums, &sign(&pair(9), sums)).is_err());
        assert!(verify(&kp.pk, sums, "").is_err());
        assert!(verify(&kp.pk, sums, "zz").is_err());
        assert!(verify(&kp.pk, sums, &"0".repeat(128)).is_err());
    }

    #[test]
    fn confere_a_assinatura_feita_pelo_script_da_ci() {
        // Vetor gerado por `scripts/update-sign.mjs` (Node crypto), semente [5; 32].
        let key = parse_key("6e7a1cdd29b0b78fd13af4c5598feff4ef2a97166e3ca6f2e4fbfccd80505bf1").unwrap().unwrap();
        let sig = "1e683d6d474fc34adc9caf3ef199cac22197ad0bd98dd2658a5a090608c6ba28fae2b7aed19021f3a4095f28bfe332104b6bf94444a68a37874d725cd7ce6e04";
        assert!(verify(&key, "abc  arbor-1.0.0-linux-x86_64\n", sig).is_ok());
        assert!(verify(&key, "abd  arbor-1.0.0-linux-x86_64\n", sig).is_err());
    }

    #[test]
    fn chave_fixada_vazia_ou_invalida() {
        assert!(parse_key("  \n").unwrap().is_none());
        assert!(parse_key("não é hex").is_err());
        assert!(parse_key(&"0".repeat(63)).is_err());
        let kp = pair(7);
        let parsed = parse_key(&format!("{}\n", hex(&kp.pk[..]))).unwrap().unwrap();
        assert_eq!(&parsed[..], &kp.pk[..]);
    }
}
