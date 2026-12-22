//! Área de transferência do sistema para arquivos: o que se copia no arbor cola no Explorer, Finder ou
//! Nautilus, e vice-versa. O `Clipboard` fica vivo no app porque no X11 é ele quem serve o conteúdo.

use std::path::PathBuf;

#[derive(Default)]
pub struct SysClip(Option<arboard::Clipboard>);

impl SysClip {
    fn get(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }

    pub fn set_files(&mut self, files: &[PathBuf], cut: bool) -> Result<(), String> {
        let c = self.get().ok_or("área de transferência indisponível")?;
        c.set().file_list(files).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        drop_effect::set(cut)?;
        #[cfg(not(windows))]
        let _ = cut;
        Ok(())
    }

    /// Arquivos que outro app copiou e se foram recortados; vazio se a área tiver outra coisa ou falhar.
    pub fn files(&mut self) -> (bool, Vec<PathBuf>) {
        let files = self.get().and_then(|c| c.get().file_list().ok()).unwrap_or_default();
        #[cfg(windows)]
        let cut = !files.is_empty() && drop_effect::is_cut();
        #[cfg(not(windows))]
        let cut = false;
        (cut, files)
    }

    /// Depois de colar um recorte os arquivos não estão mais lá: colar de novo só daria erro.
    pub fn clear(&mut self) {
        if let Some(c) = self.get() {
            let _ = c.clear();
        }
    }
}

/// "Preferred DropEffect", o formato com que o Explorer marca copiar ou recortar.
#[cfg(windows)]
mod drop_effect {
    use clipboard_win::{raw, Clipboard};

    const COPY: u32 = 1;
    const MOVE: u32 = 2;
    /// Copiar também oferece criar link, como faz o Explorer.
    const LINK: u32 = 4;
    const ATTEMPTS: usize = 10;

    fn format() -> Option<u32> {
        raw::register_format("Preferred DropEffect").map(|f| f.get())
    }

    pub fn set(cut: bool) -> Result<(), String> {
        let format = format().ok_or("formato de recorte indisponível")?;
        let _open = Clipboard::new_attempts(ATTEMPTS).map_err(|e| e.to_string())?;
        let effect = if cut { MOVE } else { COPY | LINK };
        raw::set_without_clear(format, &effect.to_le_bytes()).map_err(|e| e.to_string())
    }

    pub fn is_cut() -> bool {
        let read = || {
            let format = format()?;
            let _open = Clipboard::new_attempts(ATTEMPTS).ok()?;
            let mut bytes = Vec::new();
            raw::get_vec(format, &mut bytes).ok()?;
            Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
        };
        read().is_some_and(|effect| effect & MOVE != 0 && effect & COPY == 0)
    }
}

/// O que colar: o recorte interno vale se o sistema ainda tem os mesmos arquivos (ou nada legível);
/// se outro app pôs arquivos depois, eles ganham, copiados ou recortados como aquele app marcou.
pub fn choose(internal: Option<&(bool, Vec<PathBuf>)>, (cut_outside, system): (bool, Vec<PathBuf>)) -> Option<(bool, Vec<PathBuf>)> {
    match internal {
        Some((cut, items)) if system.is_empty() || system == *items => Some((*cut, items.clone())),
        _ if !system.is_empty() => Some((cut_outside, system)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorte_interno_vale_ate_outro_app_copiar() {
        let a = vec![PathBuf::from("/a")];
        let b = vec![PathBuf::from("/b")];
        assert_eq!(choose(Some(&(true, a.clone())), (false, vec![])), Some((true, a.clone())));
        assert_eq!(choose(Some(&(true, a.clone())), (false, a.clone())), Some((true, a.clone())));
        assert_eq!(choose(Some(&(true, a.clone())), (false, b.clone())), Some((false, b.clone())), "outro app copiou");
        assert_eq!(choose(Some(&(false, a.clone())), (true, b.clone())), Some((true, b.clone())), "outro app recortou");
        assert_eq!(choose(None, (false, b.clone())), Some((false, b)));
        assert_eq!(choose(None, (false, vec![])), None);
    }

    #[cfg(windows)]
    #[test]
    fn cut_survives_the_system_clipboard() {
        let file = std::env::current_exe().unwrap();
        let mut c = SysClip::default();
        c.set_files(std::slice::from_ref(&file), true).unwrap();
        assert!(c.files().0, "recortar no arbor chega ao Explorer como recorte");
        c.set_files(std::slice::from_ref(&file), false).unwrap();
        assert!(!c.files().0);
        c.clear();
        assert!(c.files().1.is_empty());
    }
}
