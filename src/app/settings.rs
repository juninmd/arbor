//! Efeito das preferências da janela de Configurações: grava no `settings` e aplica na hora o que o `App` guarda
//! em memória. O resto (cópia, endereço, atualização) é lido de `settings` por quem usa, na próxima vez.

use super::{App, Message};
use crate::i18n::trf;
use crate::prefs::{self, Pref};
use iced::Task;

impl App {
    pub(super) fn set_pref(&mut self, key: &'static str, value: Option<String>) -> Task<Message> {
        let Some(pref) = prefs::find(key) else { return Task::none() };
        let value = value.unwrap_or_else(|| pref.next_value());
        self.store_pref(pref, &value)
    }

    pub(super) fn reset_pref(&mut self, key: &'static str) -> Task<Message> {
        let Some(pref) = prefs::find(key) else { return Task::none() };
        self.store_pref(pref, &pref.default_value())
    }

    fn store_pref(&mut self, pref: &'static Pref, value: &str) -> Task<Message> {
        if let Err(e) = pref.save(value) {
            return self.notify(trf("Não salvou a preferência: {}", &[&e]), true);
        }
        let on = value == "true";
        match pref.key {
            "vertical_tabs" => self.vertical_tabs = on,
            "checkboxes" => self.checkboxes = on,
            "compact" => self.compact = on,
            "sidebar_autohide" => {
                self.sidebar_hide = on;
                self.sidebar_hover = false;
            }
            "restore_session" => {
                self.restore = on;
                self.saved = None;
                self.persist();
            }
            "lang" => crate::i18n::apply(value),
            // ao ligar, já adota o tema do modo atual do sistema
            "theme_auto" if on => return iced::system::theme().map(Message::SystemTheme),
            "theme_light" | "theme_dark" if prefs::flag("theme_auto") => return iced::system::theme().map(Message::SystemTheme),
            _ => {}
        }
        Task::none()
    }
}
