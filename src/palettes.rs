//! Temas: cada um é uma paleta de tokens (`theme::Tokens`) mais as manchas da aurora atrás do vidro.
//!
//! O tema escolhido fica em `settings` (`theme=<id>`) e vale para a janela toda. `current()` é lido pelos
//! estilos a cada quadro, por isso é um atômico e não um campo que precisaria descer por todas as funções.

use crate::commands::Cmd;
use crate::theme::{Tokens, DARK, LIGHT};
use canto::{AURORA_CANTO, CANTO, CLARO_CANTO, DRACULA, HUECO_MUNDO, NO_BLOBS, VIDRO};
use iced::Color;
use os::{ADWAITA_CLARO, ADWAITA_ESCURO, FINDER_CLARO, FINDER_ESCURO};
use std::sync::atomic::{AtomicU8, Ordering};
use windows::{EXPLORER_CLARO, EXPLORER_ESCURO};

mod canto;
mod os;
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Palette {
    Arbor,
    Aurora,
    Light,
    Midnight,
    Graphite,
    Ocean,
    Sunset,
    Canto,
    HuecoMundo,
    Dracula,
    Vidro,
    AuroraCanto,
    ClaroCanto,
    ExplorerClaro,
    #[default]
    ExplorerEscuro,
    FinderClaro,
    FinderEscuro,
    AdwaitaClaro,
    AdwaitaEscuro,
}

/// Na ordem do menu e do "Próximo tema": primeiro os de vidro (com a aurora atrás), depois os sólidos escuros e os claros.
pub const ALL: [Palette; 19] = [
    Palette::Arbor,
    Palette::Aurora,
    Palette::Midnight,
    Palette::Graphite,
    Palette::Ocean,
    Palette::Sunset,
    Palette::Vidro,
    Palette::AuroraCanto,
    Palette::Canto,
    Palette::HuecoMundo,
    Palette::Dracula,
    Palette::ExplorerEscuro,
    Palette::FinderEscuro,
    Palette::AdwaitaEscuro,
    Palette::Light,
    Palette::ClaroCanto,
    Palette::ExplorerClaro,
    Palette::FinderClaro,
    Palette::AdwaitaClaro,
];

/// Grupo do menu de temas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Escuros translúcidos, com a aurora atrás do vidro.
    Glass,
    /// Escuros de cor chapada, sem aurora.
    Solid,
    Light,
}

/// Mancha da aurora: (cor, centro x, centro y, raio, opacidade), em frações da janela.
pub type Blob = (u32, f32, f32, f32, f32);

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn rgba(hex: u32, a: f32) -> Color {
    let c = rgb(hex);
    Color { a, ..c }
}

/// Tema escuro sobre outro fundo e outras cores de destaque, com o mesmo texto e vidro do Aurora.
const fn dark_with(void: u32, surface: u32, accent: u32, accent2: u32) -> Tokens {
    Tokens { void: rgb(void), surface: rgba(surface, 0.88), accent: rgb(accent), accent2: rgb(accent2), ..DARK }
}

const MIDNIGHT: Tokens =
    Tokens { glass: rgba(0xffffff, 0.06), glass_hi: rgba(0xffffff, 0.05), ..dark_with(0x000000, 0x111318, 0x8fe6ff, 0xb9a2ff) };
/// Grafite-azulado de vidro, destaque azul-céu e índigo.
const ARBOR: Tokens = dark_with(0x0b0e16, 0x161b2a, 0x7cc4ff, 0x9d8cff);
const GRAPHITE: Tokens = dark_with(0x15171c, 0x262a33, 0x9ad1ff, 0xc9b8ff);
const OCEAN: Tokens = dark_with(0x021318, 0x0f2e38, 0x6ff0e0, 0x7fb2ff);
const SUNSET: Tokens = dark_with(0x140a10, 0x34202c, 0xffb38a, 0xff8fc8);

const AURORA_BLOBS: [Blob; 4] = [
    (0x1fc8ff, 0.17, 0.41, 0.30, 0.6),
    (0x7b54ff, 0.92, 0.19, 0.28, 0.55),
    (0xff3f9e, 0.52, 0.93, 0.26, 0.55),
    (0x13f0b2, -0.10, 0.89, 0.20, 0.50),
];

impl Palette {
    pub fn id(self) -> &'static str {
        match self {
            Palette::Arbor => "arbor",
            Palette::Aurora => "aurora",
            Palette::Light => "claro",
            Palette::Midnight => "meia-noite",
            Palette::Graphite => "grafite",
            Palette::Ocean => "oceano",
            Palette::Sunset => "por-do-sol",
            Palette::Canto => "canto",
            Palette::HuecoMundo => "hueco-mundo",
            Palette::Dracula => "dracula",
            Palette::Vidro => "vidro",
            Palette::AuroraCanto => "aurora-canto",
            Palette::ClaroCanto => "claro-canto",
            Palette::ExplorerClaro => "explorer-claro",
            Palette::ExplorerEscuro => "explorer-escuro",
            Palette::FinderClaro => "finder-claro",
            Palette::FinderEscuro => "finder-escuro",
            Palette::AdwaitaClaro => "adwaita-claro",
            Palette::AdwaitaEscuro => "adwaita-escuro",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Palette::Arbor => "Arbor",
            Palette::Aurora => "Aurora",
            Palette::Light => "Alvorada",
            Palette::Midnight => "Meia-noite",
            Palette::Graphite => "Grafite",
            Palette::Ocean => "Marinho",
            Palette::Sunset => "Crepúsculo",
            Palette::Canto => "Floresta",
            Palette::HuecoMundo => "Obsidiana",
            Palette::Dracula => "Drácula",
            Palette::Vidro => "Cristal",
            Palette::AuroraCanto => "Ametista",
            Palette::ClaroCanto => "Menta",
            Palette::ExplorerClaro => "Fluent Claro",
            Palette::ExplorerEscuro => "Fluent Escuro",
            Palette::FinderClaro => "Finder Claro",
            Palette::FinderEscuro => "Finder Escuro",
            Palette::AdwaitaClaro => "Adwaita Claro",
            Palette::AdwaitaEscuro => "Adwaita Escuro",
        }
    }

    /// Tema nativo do sistema operacional atual (macOS → Finder, Linux → Adwaita, Windows → Fluent).
    pub fn native(dark: bool) -> Palette {
        if cfg!(target_os = "macos") {
            if dark {
                Palette::FinderEscuro
            } else {
                Palette::FinderClaro
            }
        } else if cfg!(target_os = "linux") {
            if dark {
                Palette::AdwaitaEscuro
            } else {
                Palette::AdwaitaClaro
            }
        } else if dark {
            Palette::ExplorerEscuro
        } else {
            Palette::ExplorerClaro
        }
    }

    /// Tema escolhido para o claro ou o escuro do sistema (`theme_light` / `theme_dark`).
    pub fn for_system(dark: bool) -> Palette {
        let key = if dark { "theme_dark" } else { "theme_light" };
        let fallback = Palette::native(dark);
        crate::session::setting(key).and_then(|v| Palette::from_id(&v)).filter(|p| p.is_dark() == dark).unwrap_or(fallback)
    }

    pub fn from_id(id: &str) -> Option<Palette> {
        ALL.into_iter().find(|p| p.id() == id.trim())
    }

    pub fn family(self) -> Family {
        match self {
            Palette::Arbor
            | Palette::Aurora
            | Palette::Midnight
            | Palette::Graphite
            | Palette::Ocean
            | Palette::Sunset
            | Palette::Vidro
            | Palette::AuroraCanto => Family::Glass,
            Palette::Canto
            | Palette::HuecoMundo
            | Palette::Dracula
            | Palette::ExplorerEscuro
            | Palette::FinderEscuro
            | Palette::AdwaitaEscuro => Family::Solid,
            Palette::Light | Palette::ClaroCanto | Palette::ExplorerClaro | Palette::FinderClaro | Palette::AdwaitaClaro => Family::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, Palette::Light | Palette::ClaroCanto | Palette::ExplorerClaro | Palette::FinderClaro | Palette::AdwaitaClaro)
    }

    pub fn tokens(self) -> Tokens {
        match self {
            Palette::Arbor => ARBOR,
            Palette::Aurora => DARK,
            Palette::Light => LIGHT,
            Palette::Midnight => MIDNIGHT,
            Palette::Graphite => GRAPHITE,
            Palette::Ocean => OCEAN,
            Palette::Sunset => SUNSET,
            Palette::Canto => CANTO,
            Palette::HuecoMundo => HUECO_MUNDO,
            Palette::Dracula => DRACULA,
            Palette::Vidro => VIDRO,
            Palette::AuroraCanto => AURORA_CANTO,
            Palette::ClaroCanto => CLARO_CANTO,
            Palette::ExplorerClaro => EXPLORER_CLARO,
            Palette::ExplorerEscuro => EXPLORER_ESCURO,
            Palette::FinderClaro => FINDER_CLARO,
            Palette::FinderEscuro => FINDER_ESCURO,
            Palette::AdwaitaClaro => ADWAITA_CLARO,
            Palette::AdwaitaEscuro => ADWAITA_ESCURO,
        }
    }

    pub fn blobs(self) -> [Blob; 4] {
        match self {
            // Arbor: manchas contidas (índigo, azul e verde-água) para um fundo profissional, sem rosa berrante.
            Palette::Arbor => [
                (0x4f6bff, 0.15, 0.38, 0.32, 0.30),
                (0x2dd4bf, 0.94, 0.16, 0.26, 0.20),
                (0x7c5cff, 0.55, 0.96, 0.28, 0.22),
                (0x38bdf8, -0.08, 0.90, 0.20, 0.18),
            ],
            Palette::Aurora | Palette::Light => AURORA_BLOBS,
            // Meia-noite: a mesma aurora, bem mais fraca, para telas OLED e ambientes escuros.
            Palette::Midnight => AURORA_BLOBS.map(|(c, x, y, r, a)| (c, x, y, r, a * 0.35)),
            Palette::Graphite => [
                (0x5a6b8c, 0.17, 0.41, 0.30, 0.45),
                (0x6c6f7d, 0.92, 0.19, 0.28, 0.40),
                (0x3d4a5e, 0.52, 0.93, 0.26, 0.40),
                (0x4f5b66, -0.10, 0.89, 0.20, 0.35),
            ],
            Palette::Ocean => [
                (0x00b3c7, 0.17, 0.41, 0.30, 0.70),
                (0x2a5bd7, 0.92, 0.19, 0.28, 0.65),
                (0x00e0a4, 0.52, 0.93, 0.26, 0.45),
                (0x0a7ea8, -0.10, 0.89, 0.20, 0.50),
            ],
            Palette::Sunset => [
                (0xff7a45, 0.17, 0.41, 0.30, 0.42),
                (0xb03cff, 0.92, 0.19, 0.28, 0.50),
                (0xff3f7f, 0.52, 0.93, 0.26, 0.55),
                (0xffc145, -0.10, 0.89, 0.20, 0.30),
            ],
            Palette::Canto
            | Palette::HuecoMundo
            | Palette::Dracula
            | Palette::ClaroCanto
            | Palette::ExplorerClaro
            | Palette::ExplorerEscuro
            | Palette::FinderClaro
            | Palette::FinderEscuro
            | Palette::AdwaitaClaro
            | Palette::AdwaitaEscuro => NO_BLOBS,
            // Os três radial-gradient da skin aurora do canto, nas mesmas posições.
            Palette::AuroraCanto => [
                (0xff7ad9, 0.08, 0.0, 0.55, 0.30),
                (0x8b7bff, 1.0, 0.40, 0.50, 0.30),
                (0x5eead4, 0.30, 1.0, 0.50, 0.22),
                (0, 0.0, 0.0, 0.1, 0.0),
            ],
            Palette::Vidro => [
                (0x0a84ff, 0.17, 0.41, 0.30, 0.35),
                (0xbf5af2, 0.92, 0.19, 0.28, 0.22),
                (0x64d2ff, 0.52, 0.93, 0.26, 0.18),
                (0x0a84ff, -0.10, 0.89, 0.20, 0.15),
            ],
        }
    }

    /// Comando da paleta e do menu de temas que escolhe este tema.
    pub fn cmd(self) -> Cmd {
        match self {
            Palette::Arbor => Cmd::ThemeArbor,
            Palette::Aurora => Cmd::ThemeAurora,
            Palette::Light => Cmd::ThemeLight,
            Palette::Midnight => Cmd::ThemeMidnight,
            Palette::Graphite => Cmd::ThemeGraphite,
            Palette::Ocean => Cmd::ThemeOcean,
            Palette::Sunset => Cmd::ThemeSunset,
            Palette::Canto => Cmd::ThemeCanto,
            Palette::HuecoMundo => Cmd::ThemeHuecoMundo,
            Palette::Dracula => Cmd::ThemeDracula,
            Palette::Vidro => Cmd::ThemeVidro,
            Palette::AuroraCanto => Cmd::ThemeAuroraCanto,
            Palette::ClaroCanto => Cmd::ThemeClaroCanto,
            Palette::ExplorerClaro => Cmd::ThemeExplorerClaro,
            Palette::ExplorerEscuro => Cmd::ThemeExplorerEscuro,
            Palette::FinderClaro => Cmd::ThemeFinderClaro,
            Palette::FinderEscuro => Cmd::ThemeFinderEscuro,
            Palette::AdwaitaClaro => Cmd::ThemeAdwaitaClaro,
            Palette::AdwaitaEscuro => Cmd::ThemeAdwaitaEscuro,
        }
    }

    pub fn of_cmd(cmd: Cmd) -> Option<Palette> {
        ALL.into_iter().find(|p| p.cmd() == cmd)
    }

    /// O próximo da lista, para o atalho "Próximo tema".
    pub fn next(self) -> Palette {
        let i = ALL.iter().position(|p| *p == self).unwrap_or(0);
        ALL[(i + 1) % ALL.len()]
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(p: Palette) {
    let i = ALL.iter().position(|x| *x == p).unwrap_or(0);
    CURRENT.store(i as u8, Ordering::Relaxed);
}

pub fn current() -> Palette {
    ALL.get(CURRENT.load(Ordering::Relaxed) as usize).copied().unwrap_or_default()
}

pub fn load() -> Palette {
    crate::session::setting("theme").and_then(|v| Palette::from_id(&v)).unwrap_or_default()
}

pub fn save(p: Palette) -> Result<(), String> {
    crate::session::set_setting("theme", p.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_salvos_antes_da_renomeacao_continuam_validos() {
        for (id, p) in [
            ("claro", Palette::Light),
            ("canto", Palette::Canto),
            ("hueco-mundo", Palette::HuecoMundo),
            ("vidro", Palette::Vidro),
            ("aurora-canto", Palette::AuroraCanto),
            ("claro-canto", Palette::ClaroCanto),
        ] {
            assert_eq!(Palette::from_id(id), Some(p));
        }
    }

    #[test]
    fn padrao_e_o_fluent_do_windows_e_o_automatico_segue_o_sistema() {
        assert_eq!(Palette::default(), Palette::ExplorerEscuro);
        assert_eq!(Palette::for_system(false), Palette::native(false));
        assert_eq!(Palette::for_system(true), Palette::native(true));
        assert!(!Palette::native(false).is_dark());
        assert!(Palette::native(true).is_dark());
    }

    #[test]
    fn ids_sao_unicos_e_voltam() {
        for p in ALL {
            assert_eq!(Palette::from_id(p.id()), Some(p));
        }
        assert_eq!(Palette::from_id("inexistente"), None);
        for p in ALL {
            assert_eq!(Palette::of_cmd(p.cmd()), Some(p));
        }
        assert_eq!(Palette::of_cmd(Cmd::Copy), None);
        let mut seen: Vec<&str> = ALL.iter().map(|p| p.id()).collect();
        seen.dedup();
        assert_eq!(seen.len(), ALL.len());
    }

    #[test]
    fn grupos_do_menu_sao_contiguos_e_o_claro_so_esta_no_grupo_claro() {
        let mut changes = 0;
        for w in ALL.windows(2) {
            changes += usize::from(w[0].family() != w[1].family());
        }
        assert_eq!(changes, 2, "três grupos seguidos, cada um num bloco só");
        for p in ALL {
            assert_eq!(p.is_dark(), p.family() != Family::Light, "{}", p.name());
        }
    }

    #[test]
    fn nomes_sao_unicos_e_nao_vazios() {
        let mut names: Vec<&str> = ALL.iter().map(|p| p.name()).collect();
        assert!(names.iter().all(|n| !n.is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ALL.len());
        for p in ALL {
            assert_eq!(p.cmd().pt_label(), format!("Tema: {}", p.name()), "o comando da paleta usa o mesmo nome");
        }
    }

    #[test]
    fn proximo_percorre_todos_e_volta_ao_inicio() {
        let mut p = Palette::Aurora;
        for _ in 0..ALL.len() {
            p = p.next();
        }
        assert_eq!(p, Palette::Aurora);
    }

    #[test]
    fn so_o_claro_e_claro_e_o_texto_contrasta_com_o_fundo() {
        for p in ALL {
            let k = p.tokens();
            let lum = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
            assert_eq!(p.is_dark(), lum(k.void) < 0.5, "{}", p.name());
            assert!((lum(k.ink) - lum(k.void)).abs() > 0.6, "{} sem contraste", p.name());
        }
    }

    /// Contraste WCAG entre o texto (composto sobre o fundo) e o fundo do tema, sem contar a aurora.
    fn contrast(fg: Color, bg: Color) -> f32 {
        let over = |a: Color, b: Color| Color::from_rgb(b.r + (a.r - b.r) * a.a, b.g + (a.g - b.g) * a.a, b.b + (a.b - b.b) * a.a);
        let lin = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let lum = |c: Color| 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
        let (a, b) = (lum(over(fg, bg)), lum(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn texto_secundario_atinge_aa_em_todos_os_temas() {
        for p in ALL {
            let k = p.tokens();
            for (nome, cor) in [("ink", k.ink), ("ink2", k.ink2), ("ink3", k.ink3)] {
                let c = contrast(cor, k.void);
                assert!(c >= 4.5, "{}: {nome} com contraste {c:.2} sobre o fundo", p.name());
            }
        }
    }

    #[test]
    fn opcoes_do_tema_automatico_respeitam_claro_e_escuro() {
        for key in ["theme_light", "theme_dark"] {
            let dark = key == "theme_dark";
            let crate::prefs::Kind::Choice { options, default } = &crate::prefs::find(key).unwrap().kind else { panic!() };
            for (id, _) in options.iter().copied().chain([(*default, "")]) {
                let p = Palette::from_id(id).unwrap_or_else(|| panic!("{key}: id {id} inexistente"));
                assert_eq!(p.is_dark(), dark, "{key}: {id} no modo errado");
            }
        }
    }

    #[test]
    fn destaques_e_icones_atingem_o_minimo_em_todos_os_temas() {
        let mut falhas = Vec::new();
        for p in ALL {
            let k = p.tokens();
            let h = k.hues;
            let c = contrast(k.accent, k.void);
            if c < 4.5 {
                falhas.push(format!("{}: accent {c:.2}", p.name()));
            }
            for (nome, cor) in [
                ("ice", h.ice),
                ("iris", h.iris),
                ("rose", h.rose),
                ("amber", h.amber),
                ("mint", h.mint),
                ("coral", h.coral),
                ("steel", h.steel),
            ] {
                let c = contrast(cor, k.void);
                if c < 3.0 {
                    falhas.push(format!("{}: ícone {nome} {c:.2}", p.name()));
                }
            }
        }
        assert!(falhas.is_empty(), "{falhas:#?}");
    }
}
