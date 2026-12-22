//! Ícones de traço do protótipo (24×24), desenhados como SVG e tingidos pelo iced.

use iced::widget::svg;
use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Image,
    Code,
    Doc,
    Audio,
    Video,
    Archive,
    File,
    Home,
    Search,
    Bolt,
    Left,
    Right,
    Up,
    Down,
    Plus,
    Play,
    Pause,
    List,
    Grid,
    Drive,
    DriveSystem,
    Usb,
    Disc,
    Network,
    Download,
    Cut,
    Copy,
    Paste,
    Rename,
    Trash,
    Sort,
    Eye,
    More,
    Pin,
    Sidebar,
    Lock,
    FolderGit,
    Branch,
    Terminal,
    Link,
    WinMin,
    WinMax,
    WinRestore,
    WinClose,
    Gear,
    Palette,
    Keyboard,
    Grip,
    Logo,
    Computer,
    Desktop,
    Refresh,
    Undo,
    Redo,
    Shield,
    Info,
    PanelRight,
    Pie,
    Layers,
    ExternalLink,
    Apps,
    Extract,
    Basket,
    FolderOpen,
    MoveTo,
    Eject,
    SelectAll,
    Invert,
    Asterisk,
    ZoomIn,
    ZoomOut,
    /// Mini player no rodapé.
    Dock,
    Rewind,
    FastForward,
    /// Faixa anterior e próxima da playlist.
    Previous,
    Next,
    Check,
    Columns,
    Split,
    /// Mais e menos, como nas linhas de um diff.
    Diff,
    Swap,
}

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Icon::Folder => {
                r#"<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z" fill="currentColor" fill-opacity=".2"/>"#
            }
            Icon::Image => r#"<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="2"/><path d="m21 16-5-5-9 9"/>"#,
            Icon::Code => r#"<path d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5.5l-3 13"/>"#,
            Icon::Doc => r#"<path d="M6 3h8l4 4v13a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/><path d="M14 3v4h4M9 12h6M9 16h4"/>"#,
            Icon::Audio => r#"<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>"#,
            Icon::Video => r#"<rect x="3" y="5" width="13" height="14" rx="3"/><path d="m16 10 5-3v10l-5-3"/>"#,
            Icon::Archive => {
                r#"<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M10 13h4"/>"#
            }
            Icon::File => r#"<path d="M6 3h8l4 4v13a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/><path d="M14 3v4h4"/>"#,
            Icon::Home => r#"<path d="m3 11 9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>"#,
            Icon::Search => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#,
            Icon::Bolt => r#"<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>"#,
            Icon::Diff => r#"<path d="M12 4v9M7.5 8.5h9M7.5 19h9"/>"#,
            Icon::Swap => r#"<path d="M7 4 3 8l4 4M3 8h14M17 12l4 4-4 4M21 16H7"/>"#,
            Icon::Left => r#"<path d="m15 6-6 6 6 6"/>"#,
            Icon::Right => r#"<path d="m9 6 6 6-6 6"/>"#,
            Icon::Up => r#"<path d="m6 15 6-6 6 6"/>"#,
            Icon::Down => r#"<path d="m6 9 6 6 6-6"/>"#,
            Icon::Play => r#"<path d="M7 5v14l11-7z"/>"#,
            Icon::Pause => r#"<path d="M8 5v14M16 5v14"/>"#,
            Icon::Plus => r#"<path d="M12 5v14M5 12h14"/>"#,
            Icon::List => r#"<path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01"/>"#,
            Icon::Grid => {
                r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#
            }
            Icon::Drive => r#"<rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5 13 7.5 5h9L19 13M17 16.5h.01"/>"#,
            Icon::DriveSystem => {
                r#"<rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5 13 7.5 5h9L19 13M17 16.5h.01"/><path d="M10 7h1.6v1.6H10zM12.4 7H14v1.6h-1.6zM10 9.4h1.6V11H10zM12.4 9.4H14V11h-1.6z" fill="currentColor" stroke="none"/>"#
            }
            Icon::Usb => r#"<rect x="7" y="10" width="10" height="12" rx="2"/><path d="M9 10V3h6v7M10.5 5.5V7M13.5 5.5V7"/>"#,
            Icon::Disc => r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.5"/><path d="M12 5.5a6.5 6.5 0 0 1 6.5 6.5"/>"#,
            Icon::Network => {
                r#"<rect x="9" y="2.5" width="6" height="5" rx="1.2"/><rect x="2.5" y="16.5" width="6" height="5" rx="1.2"/><rect x="15.5" y="16.5" width="6" height="5" rx="1.2"/><path d="M12 7.5V12M5.5 16.5V14a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v2.5"/>"#
            }
            Icon::Download => r#"<path d="M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 20h14"/>"#,
            Icon::Cut => {
                r#"<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M20 4 8.1 15.9M14.5 14.5 20 20M8.1 8.1 12 12"/>"#
            }
            Icon::Copy => {
                r#"<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1"/>"#
            }
            Icon::Paste => {
                r#"<rect x="8" y="2" width="8" height="4" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>"#
            }
            Icon::Rename => r#"<path d="M4 20h4L18.5 9.5a2.1 2.1 0 0 0-3-3L5 17v3zM13.5 7.5l3 3"/>"#,
            Icon::Trash => r#"<path d="M4 7h16M10 11v6M14 11v6M5 7l1 12a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2l1-12M9 7V4h6v3"/>"#,
            Icon::Sort => r#"<path d="M7 4v16m0 0-3-3m3 3 3-3M17 20V4m0 0-3 3m3-3 3 3"/>"#,
            Icon::Eye => r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>"#,
            Icon::More => r#"<path d="M5 12h.01M12 12h.01M19 12h.01" stroke-width="3"/>"#,
            Icon::Pin => r#"<path d="M12 17v5M9 3h6l-1 6 4 4H6l4-4z"/>"#,
            Icon::Sidebar => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/>"#,
            Icon::Lock => r#"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#,
            Icon::FolderGit => {
                r#"<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z" fill="currentColor" fill-opacity=".2"/><path d="m14.5 10 3.5 3.5-3.5 3.5-3.5-3.5z" fill="currentColor" stroke="none"/>"#
            }
            Icon::Branch => {
                r#"<circle cx="6" cy="5.5" r="2.3"/><circle cx="6" cy="18.5" r="2.3"/><circle cx="18" cy="8" r="2.3"/><path d="M6 7.8v8.4M18 10.3c0 4.2-6.5 3.2-11 6.4"/>"#
            }
            Icon::Terminal => r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="m7 10 3 2.5L7 15M12.5 15H17"/>"#,
            Icon::Link => {
                r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#
            }
            Icon::WinMin => r#"<path d="M5 12h14"/>"#,
            Icon::WinMax => r#"<rect x="4.5" y="4.5" width="15" height="15" rx="2"/>"#,
            Icon::WinRestore => {
                r#"<rect x="4" y="8" width="12" height="12" rx="1.8"/><path d="M8.5 8V5.8A1.8 1.8 0 0 1 10.3 4h7.9A1.8 1.8 0 0 1 20 5.8v7.9a1.8 1.8 0 0 1-1.8 1.8H16"/>"#
            }
            Icon::WinClose => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
            Icon::Gear => {
                r#"<path d="M10.3 3.3a1.7 1.7 0 0 1 3.4 0l.2 1.3a7.5 7.5 0 0 1 1.9 1.1l1.2-.5a1.7 1.7 0 0 1 2.1.7l.4.7a1.7 1.7 0 0 1-.4 2.2l-1 .8a7.5 7.5 0 0 1 0 2.2l1 .8a1.7 1.7 0 0 1 .4 2.2l-.4.7a1.7 1.7 0 0 1-2.1.7l-1.2-.5a7.5 7.5 0 0 1-1.9 1.1l-.2 1.3a1.7 1.7 0 0 1-3.4 0l-.2-1.3a7.5 7.5 0 0 1-1.9-1.1l-1.2.5a1.7 1.7 0 0 1-2.1-.7l-.4-.7a1.7 1.7 0 0 1 .4-2.2l1-.8a7.5 7.5 0 0 1 0-2.2l-1-.8a1.7 1.7 0 0 1-.4-2.2l.4-.7a1.7 1.7 0 0 1 2.1-.7l1.2.5a7.5 7.5 0 0 1 1.9-1.1z"/><circle cx="12" cy="12" r="3"/>"#
            }
            Icon::Palette => {
                r#"<path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-.9 2-1.8 0-1.3-1-1.5-1-2.6 0-.9.7-1.6 1.7-1.6H17a4 4 0 0 0 4-4c0-4.4-4-8-9-8z"/><path d="M7.5 12h.01M9.5 8h.01M14 7.5h.01" stroke-width="2.6"/>"#
            }
            Icon::Keyboard => {
                r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M8 14h8"/>"#
            }
            Icon::Grip => r#"<path d="M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01" stroke-width="3"/>"#,
            Icon::Logo => {
                r#"<circle cx="12" cy="7.5" r="5" fill="currentColor" stroke="none"/><circle cx="7.2" cy="11.2" r="3.4" fill="currentColor" fill-opacity=".82" stroke="none"/><circle cx="16.8" cy="11.2" r="3.4" fill="currentColor" fill-opacity=".82" stroke="none"/><path d="M12 12v9.5M12 16l-2.6-1.8M12 17.5l2.6-2" stroke="currentColor" stroke-width="1.9"/>"#
            }
            Icon::Computer => r#"<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>"#,
            Icon::Desktop => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 16h18M7 8h.01M7 11.5h.01M10.5 18h3" stroke-width="2.2"/>"#
            }
            Icon::Refresh => r#"<path d="M20 12a8 8 0 0 1-14.2 5M4 12a8 8 0 0 1 14.2-5"/><path d="M19 3v4.5h-4.5M5 21v-4.5h4.5"/>"#,
            Icon::Undo => r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>"#,
            Icon::Redo => r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>"#,
            Icon::Shield => r#"<path d="M12 3 4.5 6v5.5c0 4.6 3.2 8.3 7.5 9.5 4.3-1.2 7.5-4.9 7.5-9.5V6z"/><path d="m9 12 2 2 4-4"/>"#,
            Icon::Info => r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.5h.01"/>"#,
            Icon::PanelRight => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M15 4v16"/>"#,
            Icon::Pie => r#"<path d="M12 3a9 9 0 1 0 9 9h-9z"/><path d="M15 2.6A9 9 0 0 1 21.4 9H15z"/>"#,
            Icon::Layers => r#"<path d="m12 3 9 4.5-9 4.5-9-4.5z"/><path d="m3 12 9 4.5 9-4.5M3 16.5 12 21l9-4.5"/>"#,
            Icon::ExternalLink => r#"<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>"#,
            Icon::Apps => {
                r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><path d="M17.5 14v7M14 17.5h7"/>"#
            }
            Icon::Extract => {
                r#"<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M12 17.5V12m0 0-2.5 2.5M12 12l2.5 2.5"/>"#
            }
            Icon::Basket => {
                r#"<path d="m5 10 3.5-6M19 10l-3.5-6M3 10h18l-1.6 8.4a2 2 0 0 1-2 1.6H6.6a2 2 0 0 1-2-1.6zM9.5 14v2.5M14.5 14v2.5"/>"#
            }
            Icon::FolderOpen => {
                r#"<path d="M4 19.5 6.3 11a1.5 1.5 0 0 1 1.5-1H21l-2.4 8.5a1.5 1.5 0 0 1-1.4 1zM4 19.5A1.5 1.5 0 0 1 2.5 18V6A1.5 1.5 0 0 1 4 4.5h4l2 2h6.5A1.5 1.5 0 0 1 18 8v2"/>"#
            }
            Icon::MoveTo => {
                r#"<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"/><path d="M8.5 13.5h7m0 0-2.5-2.5m2.5 2.5L13 16"/>"#
            }
            Icon::Eject => r#"<path d="M12 5 4.5 14h15z"/><path d="M5 19h14"/>"#,
            Icon::SelectAll => {
                r#"<rect x="3.5" y="3.5" width="17" height="17" rx="2.5" stroke-dasharray="3 2.6"/><path d="m8 12 3 3 5-6"/>"#
            }
            Icon::Invert => {
                r#"<rect x="3.5" y="3.5" width="17" height="17" rx="2.5"/><path d="M12 3.5v17M12 3.5h6a2.5 2.5 0 0 1 2.5 2.5v12a2.5 2.5 0 0 1-2.5 2.5h-6z" fill="currentColor" fill-opacity=".45"/>"#
            }
            Icon::Asterisk => r#"<path d="M12 4v16M5.1 8l13.8 8M18.9 8 5.1 16"/>"#,
            Icon::ZoomIn => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5M8 11h6M11 8v6"/>"#,
            Icon::ZoomOut => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5M8 11h6"/>"#,
            Icon::Dock => {
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><rect x="7" y="13.5" width="10" height="3.5" rx="1" fill="currentColor" fill-opacity=".45"/>"#
            }
            Icon::Rewind => r#"<path d="M11 6.5 4.5 12l6.5 5.5zM19.5 6.5 13 12l6.5 5.5z"/>"#,
            Icon::FastForward => r#"<path d="M13 6.5l6.5 5.5-6.5 5.5zM4.5 6.5 11 12l-6.5 5.5z"/>"#,
            Icon::Previous => r#"<path d="M6 5.5v13M18.5 6.5 10 12l8.5 5.5z"/>"#,
            Icon::Next => r#"<path d="M18 5.5v13M5.5 6.5 14 12l-8.5 5.5z"/>"#,
            Icon::Check => r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#,
            Icon::Columns => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16M15 4v16"/>"#,
            Icon::Split => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/>"#,
        }
    }

    pub fn handle(self) -> svg::Handle {
        use std::sync::OnceLock;
        static CACHE: OnceLock<std::sync::Mutex<Vec<(Icon, svg::Handle)>>> = OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        let mut cache = cache.lock().expect("cache de ícones");
        if let Some((_, h)) = cache.iter().find(|(i, _)| *i == self) {
            return h.clone();
        }
        let source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.path().replace("currentColor", "black")
        );
        let h = svg::Handle::from_memory(source.into_bytes());
        cache.push((self, h.clone()));
        h
    }
}

/// Ícone tingido com `color` (o SVG é desenhado em preto e recolorido pelo iced).
pub fn icon<'a, M: 'a>(i: Icon, size: f32, color: Color) -> iced::Element<'a, M> {
    svg(i.handle()).width(size).height(size).style(move |_, _| svg::Style { color: Some(color) }).into()
}
