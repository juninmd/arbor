//! Assinatura do `SHA256SUMS.txt`: o SHA-256 sozinho só pega corrupção, porque quem altera uma release troca o
//! binário e a soma juntos. A chave pública fica fixada aqui (`update-pubkey.hex`) e a privada só na CI.
//! Enquanto o arquivo da chave estiver vazio a assinatura não é exigida (implantação em duas etapas).

use ed25519_dalek::{Signature, VerifyingKey};

/// Chave pública (64 dígitos hex) fixada no binário; vazia = assinatura ainda não implantada.
const PINNED: &str = include_str!("update-pubkey.hex");

/// Chave fixada, ou `None` se ainda não foi configurada. Chave malformada é erro, nunca "sem chave".
pub fn pinned() -> Result<Option<VerifyingKey>, String> {
    parse_key(PINNED)
}

fn parse_key(text: &str) -> Result<Option<VerifyingKey>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bytes: [u8; 32] = unhex(text).ok_or("a chave de atualização embutida é inválida")?;
    VerifyingKey::from_bytes(&bytes).map(Some).map_err(|_| "a chave de atualização embutida é inválida".to_string())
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

/// Confere que `sig_hex` é a assinatura de `sums` pela chave `key`. Verificação estrita: recusa assinaturas maleáveis.
pub fn verify(key: &VerifyingKey, sums: &str, sig_hex: &str) -> Result<(), String> {
    let bad = || "a assinatura do SHA256SUMS não confere com a chave do arbor; a atualização foi recusada".to_string();
    let bytes: [u8; 64] = unhex(sig_hex).ok_or_else(bad)?;
    key.verify_strict(sums.as_bytes(), &Signature::from_bytes(&bytes)).map_err(|_| bad())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn pair() -> (SigningKey, VerifyingKey) {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let vk = sk.verifying_key();
        (sk, vk)
    }

    #[test]
    fn aceita_a_assinatura_legitima() {
        let (sk, vk) = pair();
        let sums = format!("{}  arbor-1.0.0-linux-x86_64\n", "a".repeat(64));
        assert!(verify(&vk, &sums, &hex(&sk.sign(sums.as_bytes()).to_bytes())).is_ok());
    }

    #[test]
    fn soma_adulterada_com_hash_coerente_falha() {
        // O ataque da issue 120: o binário foi trocado e o SHA256SUMS regerado para bater com ele.
        let (sk, vk) = pair();
        let original = format!("{}  arbor-1.0.0-linux-x86_64\n", "a".repeat(64));
        let sig = hex(&sk.sign(original.as_bytes()).to_bytes());
        let trocada = format!("{}  arbor-1.0.0-linux-x86_64\n", "b".repeat(64));
        assert!(verify(&vk, &trocada, &sig).is_err());
    }

    #[test]
    fn assinatura_de_outra_chave_ou_malformada_falha() {
        let (_, vk) = pair();
        let outro = SigningKey::from_bytes(&[9u8; 32]);
        let sums = "x\n";
        assert!(verify(&vk, sums, &hex(&outro.sign(sums.as_bytes()).to_bytes())).is_err());
        assert!(verify(&vk, sums, "").is_err());
        assert!(verify(&vk, sums, "zz").is_err());
        assert!(verify(&vk, sums, &"0".repeat(128)).is_err());
    }

    #[test]
    fn chave_fixada_vazia_ou_invalida() {
        assert!(parse_key("  \n").unwrap().is_none());
        assert!(parse_key("não é hex").is_err());
        assert!(parse_key(&"0".repeat(63)).is_err());
        let (_, vk) = pair();
        assert_eq!(parse_key(&format!("{}\n", hex(vk.as_bytes()))).unwrap().unwrap(), vk);
    }
}
