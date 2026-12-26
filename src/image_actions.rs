//! Ações de imagem do Explorer: girar 90° (PNG/JPEG, em Rust puro, com escrita atômica) e definir como papel de parede.

use std::path::Path;

pub fn is_image(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "bmp" | "webp" | "gif"))
}

pub fn is_rotatable(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg"))
}

/// Gira uma imagem PNG ou JPEG 90° no sentido horário (`clockwise = true`) ou anti-horário, gravando em arquivo
/// temporário antes de renomear.
pub fn rotate(path: &Path, clockwise: bool) -> Result<(), String> {
    if !is_rotatable(path) {
        return Err("Só PNG e JPEG podem ser girados".into());
    }
    let img = image::open(path).map_err(|e| format!("Não abriu a imagem: {e}"))?;
    let rotated = if clockwise { img.rotate90() } else { img.rotate270() };
    let format = image::ImageFormat::from_path(path).map_err(|e| e.to_string())?;
    let name = path.file_name().ok_or("caminho sem nome")?.to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.arbor-rot"));
    if let Err(e) = rotated.save_with_format(&tmp, format) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Não salvou a imagem girada: {e}"));
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Não substituiu a imagem: {e}")
    })
}

/// Define a imagem como papel de parede usando o mecanismo nativo de cada sistema.
pub fn set_wallpaper(path: &Path) -> Result<(), String> {
    if !is_image(path) {
        return Err("Só imagens podem virar papel de parede".into());
    }
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    set_wallpaper_platform(&abs)
}

#[cfg(target_os = "linux")]
fn set_wallpaper_platform(path: &Path) -> Result<(), String> {
    let uri = format!("file://{}", path.display());
    if std::process::Command::new("gsettings")
        .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
        .status()
        .is_ok_and(|s| s.success())
    {
        let _ = std::process::Command::new("gsettings").args(["set", "org.gnome.desktop.background", "picture-uri-dark", &uri]).status();
        return Ok(());
    }
    if std::process::Command::new("plasma-apply-wallpaperimage").arg(path).status().is_ok_and(|s| s.success()) {
        return Ok(());
    }
    if std::process::Command::new("feh").args(["--bg-fill"]).arg(path).status().is_ok_and(|s| s.success()) {
        return Ok(());
    }
    Err("Nenhum comando de papel de parede encontrado (gsettings, plasma-apply-wallpaperimage ou feh)".into())
}

#[cfg(target_os = "macos")]
fn set_wallpaper_platform(path: &Path) -> Result<(), String> {
    let script = format!("tell application \"Finder\" to set desktop picture to POSIX file \"{}\"", path.display());
    let ok = std::process::Command::new("osascript").args(["-e", &script]).status().map_err(|e| e.to_string())?.success();
    if ok {
        Ok(())
    } else {
        Err("osascript não conseguiu trocar o papel de parede".into())
    }
}

#[cfg(windows)]
fn set_wallpaper_platform(path: &Path) -> Result<(), String> {
    let script = "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class W { [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int u, int p, string s, int f); }'; [W]::SystemParametersInfo(20, 0, $env:ARBOR_WALLPAPER, 3) | Out-Null";
    let ok = crate::proc::background("powershell")
        .env("ARBOR_WALLPAPER", path)
        .args(["-NoProfile", "-Command", script])
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if ok {
        Ok(())
    } else {
        Err("Não conseguiu trocar o papel de parede".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotate_swaps_png_dimensions_clockwise_and_counterclockwise() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rect.png");
        let img = image::RgbaImage::from_fn(4, 2, |x, y| image::Rgba([x as u8 * 40, y as u8 * 80, 0, 255]));
        img.save(&file).unwrap();

        rotate(&file, true).unwrap();
        let r1 = image::open(&file).unwrap();
        assert_eq!((r1.width(), r1.height()), (2, 4));

        rotate(&file, false).unwrap();
        let r2 = image::open(&file).unwrap();
        assert_eq!((r2.width(), r2.height()), (4, 2));
    }

    #[test]
    fn rejects_non_rotatable_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("doc.txt");
        std::fs::write(&f, "hi").unwrap();
        assert!(rotate(&f, true).is_err());
        assert!(!is_image(&f));
        assert!(is_image(Path::new("foto.JPG")));
        assert!(is_rotatable(Path::new("foto.jpeg")));
        assert!(!is_rotatable(Path::new("anim.gif")));
    }
}
