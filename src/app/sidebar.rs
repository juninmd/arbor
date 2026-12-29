//! Grupos recolhíveis e largura ajustável da barra lateral: qualquer seção (Abas, Acesso rápido,
//! Fixados, Buscas salvas, Este Computador, Sistema) pode ser recolhida com um clique e lembra o estado
//! entre sessões em `settings`.

use super::{App, Message, SIDEBAR_W};
use crate::i18n::trf;
use iced::Task;
use std::collections::HashSet;

pub const MIN_W: f32 = 180.0;
pub const MAX_W: f32 = 420.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SidebarGroup {
    Tabs,
    Places,
    Pins,
    Searches,
    Computer,
    System,
}

pub const ALL_GROUPS: [SidebarGroup; 6] =
    [SidebarGroup::Tabs, SidebarGroup::Places, SidebarGroup::Pins, SidebarGroup::Searches, SidebarGroup::Computer, SidebarGroup::System];

impl SidebarGroup {
    pub fn id(self) -> &'static str {
        match self {
            Self::Tabs => "tabs",
            Self::Places => "places",
            Self::Pins => "pins",
            Self::Searches => "searches",
            Self::Computer => "computer",
            Self::System => "system",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        ALL_GROUPS.into_iter().find(|g| g.id() == id.trim())
    }

    /// Rótulo em português (chave de tradução); adapta termos no macOS.
    pub fn label(self) -> &'static str {
        let mac = crate::platform::mac();
        match self {
            Self::Tabs => "Abas",
            Self::Places => {
                if mac {
                    "Favoritos"
                } else {
                    "Acesso rápido"
                }
            }
            Self::Pins => "Fixados",
            Self::Searches => "Buscas salvas",
            Self::Computer => {
                if mac {
                    "Locais"
                } else {
                    "Este Computador"
                }
            }
            Self::System => "Rede e sistema",
        }
    }
}

pub struct SidebarState {
    pub collapsed: HashSet<SidebarGroup>,
    pub width: f32,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self { collapsed: HashSet::new(), width: SIDEBAR_W }
    }
}

pub fn clamp_width(w: f32, window_w: f32) -> f32 {
    let max = (window_w * 0.42).clamp(MIN_W, MAX_W);
    w.clamp(MIN_W, max)
}

pub fn parse_collapsed(raw: &str) -> HashSet<SidebarGroup> {
    raw.split(',').filter_map(SidebarGroup::from_id).collect()
}

pub fn serialize_collapsed(set: &HashSet<SidebarGroup>) -> String {
    ALL_GROUPS.iter().filter(|g| set.contains(g)).map(|g| g.id()).collect::<Vec<_>>().join(",")
}

impl SidebarState {
    pub fn load() -> Self {
        let collapsed = crate::session::setting("sidebar_collapsed").map(|s| parse_collapsed(&s)).unwrap_or_default();
        let width = crate::session::setting("sidebar_width")
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|w| w.is_finite())
            .unwrap_or(SIDEBAR_W)
            .clamp(MIN_W, MAX_W);
        Self { collapsed, width }
    }

    pub fn is_collapsed(&self, group: SidebarGroup) -> bool {
        self.collapsed.contains(&group)
    }

    pub fn toggle(&mut self, group: SidebarGroup) -> bool {
        if !self.collapsed.remove(&group) {
            self.collapsed.insert(group);
            true
        } else {
            false
        }
    }
}

impl App {
    pub(super) fn toggle_sidebar_group(&mut self, group: SidebarGroup) -> Task<Message> {
        self.sidebar.toggle(group);
        let value = serialize_collapsed(&self.sidebar.collapsed);
        match crate::session::set_setting("sidebar_collapsed", &value) {
            Ok(()) => Task::none(),
            Err(e) => self.notify(trf("Não salvou o estado da barra lateral: {}", &[&e]), true),
        }
    }

    pub(super) fn sidebar_resize_start(&mut self) -> Task<Message> {
        self.gesture = super::Gesture::SidebarResize { from_x: crate::pointer::get().x, start_w: self.open_side_w() };
        crate::pointer::arm(true);
        Task::none()
    }

    pub(super) fn save_sidebar_width(&mut self) -> Task<Message> {
        match crate::session::set_setting("sidebar_width", &format!("{:.0}", self.sidebar.width)) {
            Ok(()) => Task::none(),
            Err(e) => self.notify(trf("Não salvou a largura da barra lateral: {}", &[&e]), true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grupos_recolhidos_ida_e_volta() {
        let mut s = SidebarState::default();
        assert!(!s.is_collapsed(SidebarGroup::Pins));
        assert!(s.toggle(SidebarGroup::Pins));
        assert!(s.toggle(SidebarGroup::Computer));
        let raw = serialize_collapsed(&s.collapsed);
        assert_eq!(raw, "pins,computer");
        let parsed = parse_collapsed(&raw);
        assert_eq!(parsed, s.collapsed);
        assert!(!s.toggle(SidebarGroup::Pins));
        assert!(!s.is_collapsed(SidebarGroup::Pins));
    }

    #[test]
    fn largura_da_barra_lateral_respeita_limites() {
        assert_eq!(clamp_width(80.0, 1280.0), MIN_W);
        assert_eq!(clamp_width(600.0, 1280.0), MAX_W);
        assert_eq!(clamp_width(300.0, 1280.0), 300.0);
        assert!((clamp_width(350.0, 600.0) - 252.0).abs() < 0.01);
    }

    #[test]
    fn todos_os_grupos_tem_ids_unicos() {
        let ids: HashSet<_> = ALL_GROUPS.iter().map(|g| g.id()).collect();
        assert_eq!(ids.len(), ALL_GROUPS.len());
        for g in ALL_GROUPS {
            assert_eq!(SidebarGroup::from_id(g.id()), Some(g));
        }
        assert_eq!(SidebarGroup::from_id("invalido"), None);
    }
}
