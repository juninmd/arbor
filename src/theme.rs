//! Tokens visuais do protótipo "arbor Glass": cores, fontes, raios e os estilos de vidro.
//!
//! O protótipo HTML é a especificação; aqui ficam os mesmos valores para o iced. A aurora vem de
//! `aurora.rs` e o vidro nativo do sistema (quando há) de `glass.rs`.

use iced::widget::{button, container, text};
use iced::{border, Background, Border, Color, Font, Shadow, Theme, Vector};

mod icons;
pub use icons::{icon, Icon};

// ---------- fontes (OFL, embutidas em assets/fonts) ----------

pub const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/Manrope-Medium.ttf"),
    include_bytes!("../assets/fonts/Manrope-Bold.ttf"),
    include_bytes!("../assets/fonts/Sora-SemiBold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    // reserva para chinês, japonês e coreano: só os glifos da interface; nomes de arquivo caem nas fontes do sistema
    include_bytes!("../assets/fonts/NotoSansSC-Medium-subset.otf"),
    include_bytes!("../assets/fonts/NotoSansKR-Medium-subset.otf"),
];

pub const UI: Font = Font { weight: iced::font::Weight::Medium, ..Font::with_name("Manrope") };
pub const UI_BOLD: Font = Font { weight: iced::font::Weight::Bold, ..Font::with_name("Manrope") };
pub const DISPLAY: Font = Font { weight: iced::font::Weight::Semibold, ..Font::with_name("Sora") };
pub const MONO: Font = Font::with_name("JetBrains Mono");

// Escala tipográfica: quatro passos de corpo (denso, como um explorador pede) e um de destaque.
pub const TEXT_XS: f32 = 11.0;
pub const TEXT_SM: f32 = 12.0;
pub const TEXT_BODY: f32 = 13.0;
pub const TEXT_TITLE: f32 = 15.0;
pub const TEXT_HEAD: f32 = 17.0;

// ---------- cores ----------

pub const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn rgba(hex: u32, a: f32) -> Color {
    let c = rgb(hex);
    Color { a, ..c }
}

pub const ICE: Color = rgb(0x8fe6ff);
pub const IRIS: Color = rgb(0xb9a2ff);
pub const ROSE: Color = rgb(0xff94c9);
pub const AMBER: Color = rgb(0xffd08a);
pub const MINT: Color = rgb(0x8ff0c0);
pub const CORAL: Color = rgb(0xffa184);
pub const STEEL: Color = rgb(0xc8d0e6);

/// Cores dos chips de ícone (pastas, tipos de arquivo, unidades). Os temas do canto-widget trocam por as suas.
#[derive(Debug, Clone, Copy)]
pub struct Hues {
    pub ice: Color,
    pub iris: Color,
    pub rose: Color,
    pub amber: Color,
    pub mint: Color,
    pub coral: Color,
    pub steel: Color,
}

pub const HUES: Hues = Hues { ice: ICE, iris: IRIS, rose: ROSE, amber: AMBER, mint: MINT, coral: CORAL, steel: STEEL };

/// Paleta de um tema (escuro é o padrão; o claro usa os mesmos papéis).
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub void: Color,
    /// Faixa das abas, do endereço e dos comandos: a aba ativa tem esta cor e "se funde" com ela.
    pub surface: Color,
    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,
    pub stroke: Color,
    pub stroke_hi: Color,
    pub glass: Color,
    pub glass_hi: Color,
    pub accent: Color,
    pub accent2: Color,
    pub danger: Color,
    pub good: Color,
    pub warn: Color,
    pub hues: Hues,
}

pub const DARK: Tokens = Tokens {
    void: rgb(0x060914),
    surface: rgba(0x222848, 0.86),
    ink: rgb(0xeef1ff),
    ink2: rgba(0xdee4ff, 0.82),
    ink3: rgba(0xdee4ff, 0.64),
    stroke: rgba(0xffffff, 0.12),
    stroke_hi: rgba(0xffffff, 0.26),
    glass: rgba(0xffffff, 0.10),
    glass_hi: rgba(0xffffff, 0.07),
    accent: ICE,
    accent2: IRIS,
    danger: rgb(0xff8a8a),
    good: MINT,
    warn: AMBER,
    hues: HUES,
};

pub const LIGHT: Tokens = Tokens {
    void: rgb(0xf3f5fc),
    surface: rgba(0xffffff, 0.86),
    ink: rgb(0x111528),
    ink2: rgb(0x4a4770),
    ink3: rgb(0x5c5980),
    stroke: rgba(0x1d2340, 0.12),
    stroke_hi: rgba(0x1d2340, 0.24),
    glass: rgba(0xffffff, 0.58),
    glass_hi: rgba(0x1d2340, 0.05),
    accent: rgb(0x0b6f99),
    accent2: rgb(0x5b3fd9),
    danger: rgb(0xb91c1c),
    good: rgb(0x166534),
    warn: rgb(0x9a4508),
    hues: LIGHT_HUES,
};

/// Tons de ícone para fundo claro, com contraste AA; valores do tema `light` do Sonido (juninmd/sonido, `tokens.css`).
const LIGHT_HUES: Hues = Hues {
    ice: rgb(0x0b6f99),
    iris: rgb(0x5b3fd9),
    rose: rgb(0xc81e45),
    amber: rgb(0x8f5c12),
    mint: rgb(0x0b766c),
    coral: rgb(0x9a4508),
    steel: rgb(0x4a4770),
};

/// Tokens do tema ativo (`palettes::current`); o `Theme` do iced só carrega a paleta básica.
pub fn tokens(_: &Theme) -> Tokens {
    now()
}

/// Os mesmos tokens fora de um estilo, para a cor dos ícones (que antes vinha fixa do tema escuro).
pub fn now() -> Tokens {
    crate::palettes::current().tokens()
}

pub fn theme(p: crate::palettes::Palette) -> Theme {
    let k = p.tokens();
    Theme::custom(
        format!("arbor {}", p.name()),
        iced::theme::Palette { background: k.void, text: k.ink, primary: k.accent, success: k.good, warning: k.warn, danger: k.danger },
    )
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

// ---------- raios ----------

pub const R_ROW: f32 = 10.0;
pub const R_CHIP: f32 = 8.0;
pub const R_BAR: f32 = 12.0;
pub const R_PILL: f32 = 10.0;

// ---------- estilos ----------

/// Painel de fundo sólido, sem gradiente. Encosta nas bordas da janela, então não tem canto arredondado nem sombra; só o filete.
pub fn glass(t: &Theme, active: bool) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(Background::Color(k.glass)),
        text_color: Some(k.ink),
        border: Border {
            color: if active { alpha(k.accent, 0.36) } else { alpha(k.stroke, 0.6) },
            width: if active { 1.0 } else { 0.0 },
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Filete da alça que redimensiona os painéis: mais fraco que um separador comum.
pub fn split_line(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style { background: Some(alpha(k.stroke, k.stroke.a * 0.6).into()), ..Default::default() }
}

/// Faixa de cima (endereço e comandos) na cor da aba ativa.
pub fn surface(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style { background: Some(k.surface.into()), text_color: Some(k.ink), ..Default::default() }
}

/// Barra de título própria (janela sem moldura do sistema): mais escura que a faixa das abas.
pub fn titlebar(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(alpha(k.void, 0.62).into()),
        text_color: Some(k.ink),
        border: Border { color: alpha(k.stroke, k.stroke.a * 0.6), width: 0.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// Cápsula arredondada para agrupar botões da barra (navegação, ações rápidas, alternador de modo).
pub fn bar_group(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(alpha(k.ink, 0.045).into()),
        border: Border { color: alpha(k.stroke, k.stroke.a * 0.9), width: 1.0, radius: R_BAR.into() },
        ..Default::default()
    }
}

/// Pílula da barra de endereço que envolve os degraus do caminho.
pub fn address_bar(t: &Theme, pulse: f32) -> container::Style {
    let k = tokens(t);
    let glow = (1.0 - pulse).clamp(0.0, 1.0);
    container::Style {
        background: Some(alpha(k.ink, 0.04 + 0.03 * glow).into()),
        border: Border {
            color: if glow > 0.01 { alpha(k.accent, 0.22 + 0.35 * glow) } else { k.stroke },
            width: 1.0,
            radius: R_BAR.into(),
        },
        ..Default::default()
    }
}

/// Selo arredondado do logo do arbor na barra de título, tingido pela cor de acento do tema.
pub fn logo_badge(t: &Theme, status: button::Status, open: bool) -> button::Style {
    let k = tokens(t);
    let hot = open || matches!(status, button::Status::Hovered | button::Status::Pressed);
    let bg_a = if open {
        0.22
    } else if status == button::Status::Pressed {
        0.20
    } else if status == button::Status::Hovered {
        0.15
    } else {
        0.10
    };
    let border_a = if open {
        0.55
    } else if hot {
        0.38
    } else {
        0.22
    };
    button::Style {
        background: Some(alpha(k.accent, bg_a).into()),
        text_color: if hot { k.ink } else { k.ink2 },
        border: Border { color: alpha(k.accent, border_a), width: 1.0, radius: 11.0.into() },
        ..Default::default()
    }
}

/// Aba flutuante arredondada da barra de título (e das abas de Configurações).
pub fn win_tab(t: &Theme, status: button::Status, selected: bool) -> button::Style {
    let k = tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if selected {
        Some(k.surface.into())
    } else if hot {
        Some(alpha(k.ink, 0.07).into())
    } else {
        Some(alpha(k.ink, 0.025).into())
    };
    let edge = if selected {
        k.stroke_hi
    } else if hot {
        k.stroke
    } else {
        Color::TRANSPARENT
    };
    button::Style {
        background,
        text_color: if selected || hot { k.ink } else { k.ink2 },
        border: Border { color: edge, width: 1.0, radius: R_BAR.into() },
        ..Default::default()
    }
}

/// Aba vertical: a pílula da barra lateral, com a cor de destaque na ativa.
pub fn side_tab(t: &Theme, status: button::Status, selected: bool) -> button::Style {
    place(t, status, selected)
}

/// Minimizar, maximizar/restaurar e fechar com hover em pílula arredondada; fechar fica vermelho.
pub fn window_button(t: &Theme, status: button::Status, close: bool) -> button::Style {
    let k = tokens(t);
    let hovered = status == button::Status::Hovered;
    let pressed = status == button::Status::Pressed;
    let hot = hovered || pressed;
    let background = match (hovered, pressed, close) {
        (true, _, true) => Some(rgb(0xe81123).into()),
        (_, true, true) => Some(rgb(0xc42b1c).into()),
        (true, _, false) => Some(alpha(k.ink, 0.10).into()),
        (_, true, false) => Some(alpha(k.ink, 0.16).into()),
        _ => None,
    };
    let text_color = if hot && close {
        Color::WHITE
    } else if hot {
        k.ink
    } else {
        k.ink2
    };
    button::Style { background, text_color, border: border::rounded(9), ..Default::default() }
}

/// Contorno da janela sem moldura: mais claro no escuro, mais escuro no claro, como no Windows 11.
pub fn window_border(t: &Theme) -> Border {
    let k = tokens(t);
    let color = if t.extended_palette().is_dark { alpha(k.ink, 0.16) } else { Color::from_rgba(0.0, 0.0, 0.0, 0.22) };
    Border { color, width: 1.0, radius: 0.0.into() }
}

/// `top` por cima de `base` já opaca: o resultado não deixa nada aparecer por trás.
pub fn over(top: Color, base: Color) -> Color {
    let mix = |t: f32, b: f32| t * top.a + b * (1.0 - top.a);
    Color::from_rgb(mix(top.r, base.r), mix(top.g, base.g), mix(top.b, base.b))
}

/// Sobreposição (paleta, preview, diálogo): cartão opaco nas cores do tema.
pub fn sheet(t: &Theme) -> container::Style {
    let k = tokens(t);
    // sem desfoque, qualquer transparência deixa a lista de trás misturada com o texto do cartão
    let base = over(k.surface, k.void);
    container::Style {
        background: Some(Background::Color(base)),
        text_color: Some(k.ink),
        border: Border { color: k.stroke_hi, width: 1.0, radius: 20.0.into() },
        // sem sombra: em alguns renderizadores ela é pintada por cima do cartão e o escurece por inteiro; o véu já separa o cartão do fundo
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Véu atrás dos diálogos; `t` (0 → 1) é a entrada animada.
pub fn scrim(_: &Theme, t: f32) -> container::Style {
    container::Style { background: Some(Color::from_rgba(0.02, 0.03, 0.07, 0.5 * t).into()), ..Default::default() }
}

/// Linha da lista: pílula de seleção sólida e contorno para o cursor.
pub fn row(t: &Theme, selected: bool, cursor: bool, pane_active: bool) -> container::Style {
    let k = tokens(t);
    let strength = if pane_active { 1.0 } else { 0.45 };
    let background = if selected {
        Some(Background::Color(alpha(k.accent, 0.18 * strength)))
    } else if cursor {
        Some(k.glass_hi.into())
    } else {
        None
    };
    let edge = if cursor && pane_active {
        alpha(k.accent, 0.5)
    } else if selected {
        alpha(k.accent, 0.25 * strength)
    } else {
        Color::TRANSPARENT
    };
    container::Style {
        background,
        border: Border { color: edge, width: 1.0, radius: R_ROW.into() },
        shadow: if selected && pane_active {
            Shadow { color: alpha(k.accent, 0.22), offset: Vector::ZERO, blur_radius: 18.0 }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

/// Item sob o mouse: o estilo de repouso um pouco mais aceso, sem competir com a seleção.
pub fn hovered(t: &Theme, mut s: container::Style) -> container::Style {
    let k = tokens(t);
    s.background = Some(alpha(k.glass_hi, (k.glass_hi.a * 1.6).min(1.0)).into());
    s.border.color = alpha(k.stroke_hi, k.stroke_hi.a * 0.7);
    s.border.width = 1.0;
    s
}

/// Cartão da grade em repouso: superfície sólida, filete e sombra curta.
pub fn card_rest(t: &Theme) -> container::Style {
    let k = tokens(t);
    // No claro o véu é escuro: mais alfa escureceria o cartão, então só a sombra dá o relevo.
    let dark = t.extended_palette().is_dark;
    let (fill, shade, edge) = if dark { (1.2, 0.16, 1.0) } else { (0.9, 0.06, 0.4) };
    container::Style {
        background: Some(Background::Color(alpha(k.glass_hi, (k.glass_hi.a * fill).min(1.0)))),
        border: Border { color: alpha(k.stroke, k.stroke.a * edge), width: 1.0, radius: R_ROW.into() },
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, shade), offset: Vector::new(0.0, 3.0), blur_radius: 10.0 },
        ..Default::default()
    }
}

/// Item da barra lateral e da paleta.
pub fn place(t: &Theme, status: button::Status, active: bool) -> button::Style {
    let k = tokens(t);
    let background = if active {
        Some(Background::Color(alpha(k.accent, 0.16)))
    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        Some(k.glass_hi.into())
    } else {
        None
    };
    button::Style {
        background,
        text_color: if active || status == button::Status::Hovered { k.ink } else { k.ink2 },
        border: Border { color: if active { alpha(k.accent, 0.25) } else { Color::TRANSPARENT }, width: 1.0, radius: R_ROW.into() },
        ..Default::default()
    }
}

pub fn tab(t: &Theme, status: button::Status, selected: bool, pane_active: bool) -> button::Style {
    let k = tokens(t);
    let background = if selected {
        Some(alpha(k.ink, 0.10).into())
    } else if status == button::Status::Hovered {
        Some(k.glass_hi.into())
    } else {
        None
    };
    let underline = if selected { alpha(k.accent, if pane_active { 0.72 } else { 0.28 }) } else { Color::TRANSPARENT };
    button::Style {
        background,
        text_color: if selected { k.ink } else { k.ink3 },
        border: Border { color: underline, width: if selected { 1.0 } else { 0.0 }, radius: R_BAR.into() },
        ..Default::default()
    }
}

pub fn ghost(t: &Theme, status: button::Status) -> button::Style {
    let k = tokens(t);
    let background = matches!(status, button::Status::Hovered | button::Status::Pressed).then_some(Background::from(k.glass_hi));
    button::Style {
        background,
        text_color: if status == button::Status::Hovered { k.ink } else { k.ink2 },
        border: border::rounded(R_PILL),
        ..Default::default()
    }
}

/// Botão de destaque (atualizar agora).
pub fn primary(t: &Theme, status: button::Status) -> button::Style {
    let k = tokens(t);
    let lift = if status == button::Status::Hovered { 0.1 } else { 0.0 };
    button::Style {
        background: Some(Background::Color(alpha(k.accent, (0.85_f32 + lift).min(1.0)))),
        text_color: rgb(0x060914),
        border: border::rounded(9),
        shadow: Shadow { color: alpha(k.accent, 0.35), offset: Vector::ZERO, blur_radius: 16.0 },
        ..Default::default()
    }
}

/// Botão de ação que não tem volta (excluir, esvaziar): na cor de perigo.
pub fn destructive(t: &Theme, status: button::Status) -> button::Style {
    let k = tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(alpha(k.danger, if hot { 0.3 } else { 0.18 }).into()),
        text_color: k.danger,
        border: Border { color: alpha(k.danger, 0.7), width: 1.0, radius: 9.0.into() },
        ..Default::default()
    }
}

/// Liga/desliga das configurações: tem contorno nos dois estados, para parecer clicável.
pub fn toggle(t: &Theme, status: button::Status, on: bool) -> button::Style {
    let k = tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let tint = if on { k.accent } else { k.ink };
    button::Style {
        background: Some(alpha(tint, if on { 0.16 } else { 0.04 } + if hot { 0.08 } else { 0.0 }).into()),
        text_color: if on { k.accent } else { k.ink2 },
        border: Border { color: alpha(tint, if on { 0.6 } else { 0.3 }), width: 1.0, radius: 11.0.into() },
        ..Default::default()
    }
}

pub fn input(t: &Theme, status: iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    use iced::widget::text_input::Status;
    let k = tokens(t);
    let focused = matches!(status, Status::Focused { .. });
    iced::widget::text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border { color: if focused { alpha(k.accent, 0.5) } else { k.stroke }, width: 1.0, radius: R_PILL.into() },
        icon: k.ink3,
        placeholder: k.ink3,
        value: k.ink,
        selection: alpha(k.accent, 0.35),
    }
}

/// Campo de busca/filtro na barra: pílula arredondada com fundo discreto e anel de foco no acento.
pub fn search_input(t: &Theme, status: iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    use iced::widget::text_input::Status;
    let k = tokens(t);
    let focused = matches!(status, Status::Focused { .. });
    let hovered = matches!(status, Status::Hovered);
    let bg = if focused {
        alpha(k.accent, 0.08)
    } else if hovered {
        alpha(k.ink, 0.065)
    } else {
        alpha(k.ink, 0.045)
    };
    let edge = if focused {
        alpha(k.accent, 0.65)
    } else if hovered {
        k.stroke_hi
    } else {
        k.stroke
    };
    iced::widget::text_input::Style {
        background: bg.into(),
        border: Border { color: edge, width: 1.0, radius: R_BAR.into() },
        icon: if focused { k.accent } else { k.ink3 },
        placeholder: k.ink3,
        value: k.ink,
        selection: alpha(k.accent, 0.35),
    }
}

/// Tecla desenhada (`kbd`), usada na doca de atalhos e nas dicas.
pub fn kbd(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(alpha(k.ink, 0.07).into()),
        text_color: Some(k.ink2),
        border: Border { color: k.stroke, width: 1.0, radius: 6.0.into() },
        ..Default::default()
    }
}

/// Selo "N itens em X ms": verde quando rápido, âmbar quando passou de 150 ms.
pub fn latency(t: &Theme, slow: bool) -> container::Style {
    let k = tokens(t);
    let c = if slow { k.warn } else { k.good };
    container::Style {
        background: Some(alpha(c, 0.10).into()),
        text_color: Some(c),
        border: Border { color: alpha(c, 0.30), width: 1.0, radius: R_PILL.into() },
        ..Default::default()
    }
}

/// Ficha de ícone colorida pelo tipo de arquivo.
/// Ficha com a cor atenuada por `strength` (item oculto fica mais apagado).
pub fn chip_soft(color: Color, strength: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(alpha(color, 0.15 * strength).into()),
        border: Border { color: alpha(color, 0.24 * strength), width: 1.0, radius: R_CHIP.into() },
        ..Default::default()
    }
}

/// Pílula de informação na barra de comandos (git, ocultos): vidro discreto tingido com `color`.
pub fn pill(color: Color, strong: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |t, status| {
        let k = tokens(t);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let a = if strong { 0.16 } else { 0.08 } + if hot { 0.07 } else { 0.0 };
        button::Style {
            background: Some(alpha(color, a).into()),
            text_color: k.ink2,
            border: Border { color: alpha(color, if strong { 0.44 } else { 0.26 }), width: 1.0, radius: R_PILL.into() },
            ..Default::default()
        }
    }
}

/// Opacidade de itens ocultos: ainda legíveis, mas recuados em relação aos demais.
pub const HIDDEN_ALPHA: f32 = 0.5;

pub fn tooltip(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(over(k.surface, k.void).into()),
        text_color: Some(k.ink),
        border: Border { color: k.stroke_hi, width: 1.0, radius: 8.0.into() },
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.3), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
        ..Default::default()
    }
}

pub fn progress(t: &Theme) -> iced::widget::progress_bar::Style {
    let k = tokens(t);
    iced::widget::progress_bar::Style {
        background: alpha(k.ink, 0.08).into(),
        bar: Background::Color(k.accent),
        border: border::rounded(4),
    }
}

/// Retângulo de seleção: preenchimento leve e borda na cor de destaque.
pub fn band(t: &Theme) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(alpha(k.accent, 0.12).into()),
        border: Border { color: alpha(k.accent, 0.6), width: 1.0, radius: 3.0.into() },
        ..Default::default()
    }
}

/// Área de soltar (fixar na barra lateral): acende quando o arrasto passa por cima.
pub fn drop_zone(t: &Theme, hot: bool) -> container::Style {
    let k = tokens(t);
    container::Style {
        background: Some(alpha(k.accent, if hot { 0.2 } else { 0.05 }).into()),
        border: Border { color: alpha(k.accent, if hot { 0.7 } else { 0.3 }), width: 1.0, radius: R_ROW.into() },
        text_color: Some(if hot { k.ink } else { k.ink2 }),
        ..Default::default()
    }
}

/// Disco quase cheio: mesma barra, em vermelho.
pub fn progress_full(t: &Theme) -> iced::widget::progress_bar::Style {
    iced::widget::progress_bar::Style { bar: Background::Color(tokens(t).danger), ..progress(t) }
}

pub fn scrollbar(t: &Theme, status: iced::widget::scrollable::Status) -> iced::widget::scrollable::Style {
    use iced::widget::scrollable::{Rail, Scroller, Status};
    let k = tokens(t);
    let hot = matches!(status, Status::Hovered { .. } | Status::Dragged { .. });
    let rail = Rail {
        background: None,
        border: border::rounded(4),
        scroller: Scroller { background: alpha(k.ink, if hot { 0.32 } else { 0.16 }).into(), border: border::rounded(4) },
    };
    let mut s = iced::widget::scrollable::default(t, status);
    s.container = container::Style::default();
    s.vertical_rail = rail;
    s.horizontal_rail = rail;
    s
}

/// Rolagem das laterais: quase some em repouso, volta ao normal com o mouse na lateral e acende sobre a barra.
pub fn side_scrollbar_style(t: &Theme, status: iced::widget::scrollable::Status) -> iced::widget::scrollable::Style {
    use iced::widget::scrollable::Status;
    let a = match status {
        Status::Active { .. } => 0.07,
        Status::Hovered { is_vertical_scrollbar_hovered: false, .. } => 0.16,
        Status::Hovered { .. } | Status::Dragged { .. } => 0.32,
    };
    let mut s = scrollbar(t, status);
    s.vertical_rail.scroller.background = alpha(tokens(t).ink, a).into();
    s
}

/// Barra vertical fina embutida ao lado do conteúdo, para não cobrir as linhas das laterais.
pub fn side_scrollbar() -> iced::widget::scrollable::Direction {
    use iced::widget::scrollable::{Direction, Scrollbar};
    Direction::Vertical(Scrollbar::new().width(4).scroller_width(4).spacing(2))
}

// ---------- texto ----------

pub fn ink2(t: &Theme) -> text::Style {
    text::Style { color: Some(tokens(t).ink2) }
}

pub fn ink3(t: &Theme) -> text::Style {
    text::Style { color: Some(tokens(t).ink3) }
}

pub fn danger(t: &Theme) -> text::Style {
    text::Style { color: Some(tokens(t).danger) }
}

pub fn accent(t: &Theme) -> text::Style {
    text::Style { color: Some(tokens(t).accent) }
}

#[cfg(test)]
mod tests {
    use super::FONTS;

    /// Leitura mínima da tabela `cmap` (formato 4) de uma fonte: o código `cp` tem glifo?
    fn covers(font: &[u8], cp: u16) -> bool {
        let u16_at = |o: usize| u16::from_be_bytes([font[o], font[o + 1]]);
        let u32_at = |o: usize| u32::from_be_bytes([font[o], font[o + 1], font[o + 2], font[o + 3]]) as usize;
        let cmap =
            (0..u16_at(4) as usize).map(|i| 12 + i * 16).find(|&o| &font[o..o + 4] == b"cmap").map(|o| u32_at(o + 8)).expect("tabela cmap");
        (0..u16_at(cmap + 2) as usize).map(|i| cmap + u32_at(cmap + 8 + i * 8)).filter(|&t| u16_at(t) == 4).any(|t| {
            let doubled = u16_at(t + 6) as usize;
            (0..doubled).step_by(2).any(|k| (u16_at(t + 16 + doubled + k)..=u16_at(t + 14 + k)).contains(&cp))
        })
    }

    #[test]
    fn interface_fonts_have_the_russian_alphabet() {
        // as duas primeiras são o Manrope (médio e negrito), a fonte de toda a interface
        for font in &FONTS[..2] {
            for c in ('А'..='я').chain(['Ё', 'ё', '№']) {
                assert!(covers(font, c as u16), "falta {c}");
            }
        }
    }
}
