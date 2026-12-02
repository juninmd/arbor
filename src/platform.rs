//! Convenções de cada sistema na interface: no macOS atalhos viram símbolos (⇧⌘T), a janela usa os botões
//! à esquerda e alguns comandos mudam de nome. `ARBOR_FAKE_MAC=1` liga isso em qualquer sistema, para conferir o visual.

pub fn mac() -> bool {
    cfg!(target_os = "macos") || std::env::var_os("ARBOR_FAKE_MAC").is_some()
}

/// "Ctrl+Shift+T" ou "⌘+Shift+T" → "⇧⌘T". Textos com espaço ("Num +", "Espaço") ficam como estão.
pub fn glyphs(shortcut: &str) -> String {
    shortcut.split(" / ").map(glyph_chord).collect::<Vec<_>>().join(" / ")
}

fn glyph_chord(chord: &str) -> String {
    if chord.contains(' ') {
        return chord.to_string();
    }
    let (mut ctrl, mut alt, mut shift, mut cmd) = (false, false, false, false);
    let mut rest = chord;
    // "⌘+=" tem o "+" como separador; só tira prefixos que são modificadores
    while let Some((head, tail)) = rest.split_once('+') {
        match head {
            "Ctrl" => ctrl = true,
            "Alt" => alt = true,
            "Shift" => shift = true,
            "⌘" => cmd = true,
            _ => break,
        }
        rest = tail;
    }
    let key = match rest {
        "Backspace" => "⌫",
        "Delete" => "⌦",
        "Enter" => "↩",
        "Tab" => "⇥",
        "Escape" => "⎋",
        k => k,
    };
    let mut out = String::new();
    for (on, g) in [(ctrl, "⌃"), (alt, "⌥"), (shift, "⇧"), (cmd, "⌘")] {
        if on {
            out.push_str(g);
        }
    }
    out.push_str(key);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modificadores_seguem_a_ordem_do_macos() {
        assert_eq!(glyphs("⌘+Shift+T"), "⇧⌘T");
        assert_eq!(glyphs("⌘+Alt+F"), "⌥⌘F");
        assert_eq!(glyphs("Ctrl+Shift+Tab"), "⌃⇧⇥");
        assert_eq!(glyphs("Alt+←"), "⌥←");
    }

    #[test]
    fn teclas_nomeadas_viram_simbolos() {
        assert_eq!(glyphs("⌘+Backspace"), "⌘⌫");
        assert_eq!(glyphs("Shift+Delete"), "⇧⌦");
        assert_eq!(glyphs("Alt+Enter"), "⌥↩");
    }

    #[test]
    fn mais_e_menos_como_tecla_e_textos_livres_passam_inteiros() {
        assert_eq!(glyphs("⌘+= / ⌘+roda"), "⌘= / ⌘roda");
        assert_eq!(glyphs("⌘+-"), "⌘-");
        assert_eq!(glyphs("Num +"), "Num +");
        assert_eq!(glyphs("Espaço"), "Espaço");
        assert_eq!(glyphs(""), "");
    }
}
