//! Temas nativos de macOS (Finder / Aqua) e Linux (Adwaita / GNOME), calibrados para contraste WCAG AA.

use super::{rgb, rgba};
use crate::theme::{Hues, Tokens};

/// macOS Finder Claro: superfície neutra clara e azul do sistema.
pub(super) const FINDER_CLARO: Tokens = Tokens {
    void: rgb(0xf5f5f7),
    surface: rgba(0xffffff, 0.96),
    ink: rgb(0x1d1d1f),
    ink2: rgb(0x515154),
    ink3: rgb(0x636366),
    stroke: rgb(0xdcdcde),
    stroke_hi: rgb(0xc4c4c7),
    glass: rgba(0xffffff, 0.88),
    glass_hi: rgba(0x000000, 0.045),
    accent: rgb(0x005ec4),
    accent2: rgb(0x5856d6),
    danger: rgb(0xc92a2a),
    good: rgb(0x1b7a34),
    warn: rgb(0x9a5b00),
    hues: Hues {
        ice: rgb(0x005ec4),
        iris: rgb(0x5856d6),
        rose: rgb(0xc92a4c),
        amber: rgb(0x9a5b00),
        mint: rgb(0x1b7a34),
        coral: rgb(0xc44b19),
        steel: rgb(0x515154),
    },
};

/// macOS Finder Escuro: grafite profundo e azul vibrante do Aqua.
pub(super) const FINDER_ESCURO: Tokens = Tokens {
    void: rgb(0x1e1e1e),
    surface: rgba(0x28282a, 0.96),
    ink: rgb(0xf5f5f7),
    ink2: rgb(0xc7c7cc),
    ink3: rgb(0x98989d),
    stroke: rgb(0x3a3a3c),
    stroke_hi: rgb(0x5a5a5e),
    glass: rgba(0x2c2c2e, 0.90),
    glass_hi: rgba(0xffffff, 0.065),
    accent: rgb(0x47a3ff),
    accent2: rgb(0x8e8cff),
    danger: rgb(0xff7a70),
    good: rgb(0x5cd67d),
    warn: rgb(0xffcc4d),
    hues: Hues {
        ice: rgb(0x47a3ff),
        iris: rgb(0x8e8cff),
        rose: rgb(0xff7aa2),
        amber: rgb(0xffcc4d),
        mint: rgb(0x5cd67d),
        coral: rgb(0xff9666),
        steel: rgb(0xc7c7cc),
    },
};

/// Linux GNOME Adwaita Claro: fundo limpo e azul HIG.
pub(super) const ADWAITA_CLARO: Tokens = Tokens {
    void: rgb(0xfafafa),
    surface: rgba(0xffffff, 0.98),
    ink: rgb(0x241f31),
    ink2: rgb(0x504c5c),
    ink3: rgb(0x635f6e),
    stroke: rgb(0xdeddda),
    stroke_hi: rgb(0xc0bfbc),
    glass: rgba(0xffffff, 0.92),
    glass_hi: rgba(0x000000, 0.045),
    accent: rgb(0x1a5fb4),
    accent2: rgb(0x613583),
    danger: rgb(0xc01c28),
    good: rgb(0x26734d),
    warn: rgb(0x9c5700),
    hues: Hues {
        ice: rgb(0x1a5fb4),
        iris: rgb(0x613583),
        rose: rgb(0xc01c28),
        amber: rgb(0x9c5700),
        mint: rgb(0x26734d),
        coral: rgb(0xb84614),
        steel: rgb(0x504c5c),
    },
};

/// Linux GNOME Adwaita Escuro: carvão suave e azul Adwaita.
pub(super) const ADWAITA_ESCURO: Tokens = Tokens {
    void: rgb(0x1e1e1e),
    surface: rgba(0x2c2c2c, 0.97),
    ink: rgb(0xffffff),
    ink2: rgb(0xcacaca),
    ink3: rgb(0x9a9996),
    stroke: rgb(0x3d3d3d),
    stroke_hi: rgb(0x606060),
    glass: rgba(0x303030, 0.92),
    glass_hi: rgba(0xffffff, 0.06),
    accent: rgb(0x78aeed),
    accent2: rgb(0xc061cb),
    danger: rgb(0xff7b63),
    good: rgb(0x57e389),
    warn: rgb(0xf8e45c),
    hues: Hues {
        ice: rgb(0x78aeed),
        iris: rgb(0xc0a0ff),
        rose: rgb(0xff7b9c),
        amber: rgb(0xf8c45c),
        mint: rgb(0x57e389),
        coral: rgb(0xff9966),
        steel: rgb(0xcacaca),
    },
};
