//! Aparência da prévia (Espaço): palco escuro, cartão de detalhes, seletor segmentado e barra de controles.

use crate::theme::{self, alpha};
use iced::widget::{button, container};
use iced::{Background, Border, Color, Theme};

/// Raio dos blocos internos: um degrau abaixo do cartão (20) para os cantos ficarem concêntricos.
pub const R_BLOCK: f32 = 14.0;

/// Palco onde a imagem, o vídeo e o texto ficam: mais fundo que o cartão, como uma mesa de luz.
pub fn stage(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    let dark = t.extended_palette().is_dark;
    container::Style {
        background: Some(alpha(k.void, if dark { 0.55 } else { 0.06 }).into()),
        border: Border { color: alpha(k.stroke, k.stroke.a * 0.8), width: 1.0, radius: R_BLOCK.into() },
        ..Default::default()
    }
}

/// Cartão lateral com os dados do arquivo.
pub fn info_card(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    container::Style {
        background: Some(Background::Color(alpha(k.glass_hi, k.glass_hi.a.max(0.05)))),
        border: Border { color: alpha(k.stroke, k.stroke.a * 0.8), width: 1.0, radius: R_BLOCK.into() },
        ..Default::default()
    }
}

/// Filete entre as linhas do cartão de detalhes.
pub fn rule(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    container::Style { background: Some(alpha(k.stroke, k.stroke.a * 0.6).into()), ..Default::default() }
}

/// Trilho do seletor Formatado/Bruto.
pub fn segments(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    container::Style {
        background: Some(alpha(k.ink, 0.06).into()),
        border: Border { color: k.stroke, width: 1.0, radius: theme::R_PILL.into() },
        ..Default::default()
    }
}

/// Um segmento do seletor; o ativo vira a pílula de destaque com o aro do acento.
pub fn segment(t: &Theme, status: button::Status, active: bool) -> button::Style {
    let k = theme::tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = if active {
        Some(alpha(k.accent, 0.22).into())
    } else if hot {
        Some(alpha(k.ink, 0.07).into())
    } else {
        None
    };
    button::Style {
        background,
        text_color: if active || hot { k.ink } else { k.ink2 },
        border: Border { color: if active { alpha(k.accent, 0.5) } else { Color::TRANSPARENT }, width: 1.0, radius: 8.0.into() },
        ..Default::default()
    }
}

/// Barra dos controles de mídia e a bandeja da tira de miniaturas.
pub fn tray(t: &Theme) -> container::Style {
    let k = theme::tokens(t);
    container::Style {
        background: Some(alpha(k.ink, 0.04).into()),
        border: Border { color: alpha(k.stroke, k.stroke.a * 0.8), width: 1.0, radius: R_BLOCK.into() },
        ..Default::default()
    }
}

/// Botão redondo de tocar/pausar, cheio no acento.
pub fn play(t: &Theme, status: button::Status) -> button::Style {
    let k = theme::tokens(t);
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(alpha(k.accent, if hot { 0.42 } else { 0.3 }).into()),
        text_color: k.ink,
        border: Border { color: alpha(k.accent, 0.7), width: 1.0, radius: 999.0.into() },
        ..Default::default()
    }
}
