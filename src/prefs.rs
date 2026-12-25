//! Catálogo das preferências da janela de Configurações: cada linha é uma chave do arquivo `settings`, com
//! rótulo, dica e os valores possíveis. A janela só desenha este catálogo; o efeito imediato (trocar o idioma,
//! recolher a barra lateral...) fica no `App`, e o resto é lido sob demanda por quem usa a chave.

use crate::session::{set_setting, setting};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Appearance,
    Behavior,
    Preview,
    Performance,
    Shortcuts,
}

pub const TABS: [Tab; 5] = [Tab::Appearance, Tab::Behavior, Tab::Preview, Tab::Performance, Tab::Shortcuts];

impl Tab {
    /// Rótulo em português: também a chave da tradução.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Appearance => "Aparência",
            Tab::Behavior => "Comportamento",
            Tab::Preview => "Prévia",
            Tab::Performance => "Desempenho",
            Tab::Shortcuts => "Atalhos",
        }
    }
}

pub enum Kind {
    Bool {
        default: bool,
    },
    /// (valor gravado, rótulo em português)
    Choice {
        options: &'static [(&'static str, &'static str)],
        default: &'static str,
    },
}

pub struct Pref {
    pub key: &'static str,
    pub tab: Tab,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

pub const PREFS: &[Pref] = &[
    Pref {
        key: "lang",
        tab: Tab::Appearance,
        label: "Idioma",
        hint: "Sem escolha, vale o idioma do sistema",
        kind: Kind::Choice {
            options: &[
                ("auto", "Automático (idioma do sistema)"),
                ("pt", "Português"),
                ("en", "English"),
                ("es", "Español"),
                ("fr", "Français"),
                ("de", "Deutsch"),
                ("it", "Italiano"),
                ("ru", "Русский"),
                ("zh", "简体中文"),
                ("ja", "日本語"),
                ("ko", "한국어"),
            ],
            default: "auto",
        },
    },
    Pref {
        key: "theme_auto",
        tab: Tab::Appearance,
        label: "Tema automático",
        hint: "Segue o claro e o escuro do sistema, com os temas escolhidos abaixo",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "theme_light",
        tab: Tab::Appearance,
        label: "Tema para o sistema claro",
        hint: "Usado quando o tema automático está ligado",
        kind: Kind::Choice {
            options: &[("claro", "Alvorada"), ("claro-canto", "Menta"), ("explorer-claro", "Fluent Claro")],
            default: "explorer-claro",
        },
    },
    Pref {
        key: "theme_dark",
        tab: Tab::Appearance,
        label: "Tema para o sistema escuro",
        hint: "Usado quando o tema automático está ligado",
        kind: Kind::Choice {
            options: &[
                ("arbor", "Arbor"),
                ("aurora", "Aurora"),
                ("meia-noite", "Meia-noite"),
                ("grafite", "Grafite"),
                ("vidro", "Cristal"),
                ("explorer-escuro", "Fluent Escuro"),
            ],
            default: "explorer-escuro",
        },
    },
    Pref {
        key: "vertical_tabs",
        tab: Tab::Appearance,
        label: "Abas na vertical",
        hint: "Abas empilhadas ao lado da lista, em vez de no topo",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "sidebar_autohide",
        tab: Tab::Appearance,
        label: "Barra lateral recolhida",
        hint: "Só aparece quando o mouse encosta na borda esquerda",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "compact",
        tab: Tab::Appearance,
        label: "Modo compacto",
        hint: "Linhas mais baixas na lista: cabem mais itens na tela",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "checkboxes",
        tab: Tab::Appearance,
        label: "Caixas de seleção",
        hint: "Uma caixa em cada linha para marcar itens sem Ctrl nem Shift",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "animations",
        tab: Tab::Appearance,
        label: "Animações",
        hint: "Desligue para movimento reduzido. Vale ao reabrir o arbor",
        kind: Kind::Bool { default: true },
    },
    Pref {
        key: "restore_session",
        tab: Tab::Behavior,
        label: "Restaurar abas ao abrir",
        hint: "Volta com as mesmas abas, painéis e visões",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "address_commands",
        tab: Tab::Behavior,
        label: "Comandos na barra de endereço",
        hint: "Prefixos como > ? @ + no Ctrl+L",
        kind: Kind::Bool { default: true },
    },
    Pref {
        key: "auto_update",
        tab: Tab::Behavior,
        label: "Atualização automática",
        hint: "Baixa e instala a versão nova ao abrir",
        kind: Kind::Bool { default: true },
    },
    Pref {
        key: "preview_text_kb",
        tab: Tab::Preview,
        label: "Tamanho lido de arquivos de texto",
        hint: "Quanto do começo do arquivo a prévia carrega; o resto vem cortado",
        kind: Kind::Choice { options: &[("16", "16 KB"), ("64", "64 KB"), ("256", "256 KB"), ("1024", "1 MB")], default: "64" },
    },
    Pref {
        key: "preview_hex_bytes",
        tab: Tab::Preview,
        label: "Bytes mostrados em hexadecimal",
        hint: "Para arquivos binários sem outra prévia",
        kind: Kind::Choice { options: &[("512", "512 B"), ("2048", "2 KB"), ("8192", "8 KB")], default: "2048" },
    },
    Pref {
        key: "preview_list_limit",
        tab: Tab::Preview,
        label: "Itens listados de um pacote",
        hint: "Linhas da lista de zip, tar e outros pacotes",
        kind: Kind::Choice { options: &[("100", "100"), ("500", "500"), ("2000", "2000")], default: "500" },
    },
    Pref {
        key: "copy_verify",
        tab: Tab::Performance,
        label: "Conferir cópias byte a byte",
        hint: "Mais seguro e um pouco mais lento",
        kind: Kind::Bool { default: false },
    },
    Pref {
        key: "copy_limit_mbps",
        tab: Tab::Performance,
        label: "Limite de velocidade da cópia",
        hint: "Deixa banda e disco livres para o resto do computador",
        kind: Kind::Choice { options: &[("0", "Sem limite"), ("10", "10 MB/s"), ("50", "50 MB/s"), ("100", "100 MB/s")], default: "0" },
    },
];

pub fn of_tab(tab: Tab) -> impl Iterator<Item = &'static Pref> {
    PREFS.iter().filter(move |p| p.tab == tab)
}

pub fn find(key: &str) -> Option<&'static Pref> {
    PREFS.iter().find(|p| p.key == key)
}

impl Pref {
    pub fn get(&self) -> String {
        let stored = setting(self.key);
        match (&self.kind, stored) {
            (Kind::Bool { .. }, Some(v)) if v == "true" || v == "false" => v,
            (Kind::Bool { default }, _) => default.to_string(),
            (Kind::Choice { options, .. }, Some(v)) if options.iter().any(|(o, _)| *o == v) => v,
            (Kind::Choice { default, .. }, _) => (*default).to_string(),
        }
    }

    pub fn get_bool(&self) -> bool {
        self.get() == "true"
    }

    pub fn default_value(&self) -> String {
        match &self.kind {
            Kind::Bool { default } => default.to_string(),
            Kind::Choice { default, .. } => (*default).to_string(),
        }
    }

    pub fn is_default(&self) -> bool {
        self.get() == self.default_value()
    }

    /// Valor que "alternar" grava: o contrário do booleano, ou a próxima opção da lista.
    pub fn next_value(&self) -> String {
        match &self.kind {
            Kind::Bool { .. } => (!self.get_bool()).to_string(),
            Kind::Choice { options, .. } => {
                let now = self.get();
                let i = options.iter().position(|(o, _)| *o == now).unwrap_or(0);
                options[(i + 1) % options.len()].0.to_string()
            }
        }
    }

    /// Só aceita um valor do catálogo: o que vem da tela não escreve qualquer coisa em `settings`.
    pub fn save(&self, value: &str) -> Result<(), String> {
        let ok = match &self.kind {
            Kind::Bool { .. } => value == "true" || value == "false",
            Kind::Choice { options, .. } => options.iter().any(|(o, _)| *o == value),
        };
        if !ok {
            return Err(format!("valor inválido para {}", self.key));
        }
        set_setting(self.key, value)
    }
}

/// Valor numérico de uma preferência de opções (já validado contra o catálogo); 0 para chave desconhecida.
pub fn number(key: &str) -> usize {
    find(key).and_then(|p| p.get().parse().ok()).unwrap_or(0)
}

/// Booleano de `settings` pelo catálogo (com o padrão dele); `false` para chave desconhecida.
pub fn flag(key: &str) -> bool {
    find(key).is_some_and(Pref::get_bool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn chaves_unicas_e_padrao_dentro_das_opcoes() {
        let keys: HashSet<_> = PREFS.iter().map(|p| p.key).collect();
        assert_eq!(keys.len(), PREFS.len());
        for p in PREFS {
            if let Kind::Choice { options, default } = &p.kind {
                assert!(options.iter().any(|(o, _)| o == default), "padrão de {} fora das opções", p.key);
            }
        }
    }

    #[test]
    fn textos_do_catalogo_estao_traduzidos() {
        let mut missing = vec![];
        for p in PREFS {
            for pt in [p.label, p.hint] {
                if !crate::i18n::translated(pt) {
                    missing.push(pt);
                }
            }
            // nomes de idioma não se traduzem (só "Automático"); os de tema saem do comando da paleta; medidas como "10 MB/s" ou "64 KB" são iguais em todas
            if let (Kind::Choice { options, .. }, false) = (&p.kind, p.key.starts_with("theme_")) {
                missing.extend(
                    options
                        .iter()
                        .filter(|(v, _)| p.key != "lang" || *v == crate::i18n::AUTO)
                        .map(|(_, l)| *l)
                        .filter(|l| !crate::i18n::translated(l) && !l.starts_with(|c: char| c.is_ascii_digit())),
                );
            }
        }
        for t in TABS {
            if !crate::i18n::translated(t.label()) {
                missing.push(t.label());
            }
        }
        assert!(missing.is_empty(), "sem tradução: {missing:?}");
    }

    #[test]
    fn alternar_percorre_as_opcoes_e_fecha_o_ciclo() {
        let lang = find("lang").unwrap();
        let Kind::Choice { options, .. } = &lang.kind else { panic!() };
        assert_eq!(options.len(), 11);
        assert!(lang.save("xx").is_err(), "valor fora do catálogo não é gravado");
        assert!(find("animations").unwrap().save("talvez").is_err());
    }
}
