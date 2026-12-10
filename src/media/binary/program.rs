//! Executáveis e bibliotecas: para que sistema e processador foram feitos, lido do cabeçalho.

use super::{head, picture, row, size_row};
use crate::media::Preview;
use std::path::Path;

fn le16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn le32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn pe_machine(m: u16) -> String {
    match m {
        0x14c => "x86 (32 bits)".into(),
        0x8664 => "x86-64".into(),
        0xaa64 => "ARM64".into(),
        0x1c4 => "ARM (32 bits)".into(),
        other => format!("0x{other:04x}"),
    }
}

fn elf_machine(m: u16) -> String {
    match m {
        3 => "x86 (32 bits)".into(),
        62 => "x86-64".into(),
        183 => "ARM64".into(),
        40 => "ARM (32 bits)".into(),
        243 => "RISC-V".into(),
        other => format!("0x{other:04x}"),
    }
}

/// Linhas (rótulo, valor); `None` se o cabeçalho não for de um programa.
fn describe(d: &[u8]) -> Option<Vec<(String, String)>> {
    if d.starts_with(b"MZ") {
        let pe = le32(d, 0x3c)? as usize;
        if d.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let dll = le16(d, pe + 22)? & 0x2000 != 0;
        let optional = pe + 24;
        let subsystem = match le16(d, optional + 68)? {
            2 => crate::i18n::tr("Interface gráfica"),
            3 => "Console",
            1 => "Driver",
            10 => "EFI",
            _ => "—",
        };
        // a entrada 14 do diretório de dados é o cabeçalho do .NET
        let directory = optional + if le16(d, optional)? == 0x20b { 112 } else { 96 };
        let dotnet = le32(d, directory + 14 * 8).is_some_and(|v| v != 0);
        let mut out = vec![
            row("Formato", if dll { "PE · DLL" } else { "PE · EXE" }),
            row("Arquitetura", pe_machine(le16(d, pe + 4)?)),
            row("Subsistema", subsystem),
        ];
        if dotnet {
            out.push(row("Plataforma", ".NET"));
        }
        return Some(out);
    }
    if d.starts_with(b"\x7fELF") {
        let big = *d.get(5)? == 2;
        let half = |at| le16(d, at).map(|v| if big { v.swap_bytes() } else { v });
        let kind = match half(16)? {
            1 => "REL",
            2 => "EXEC",
            3 => "DYN",
            4 => "CORE",
            _ => "?",
        };
        let bits = if *d.get(4)? == 2 { "64" } else { "32" };
        return Some(vec![row("Formato", format!("ELF{bits} · {kind}")), row("Arquitetura", elf_machine(half(18)?))]);
    }
    if d.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) || d.starts_with(&[0xce, 0xfa, 0xed, 0xfe]) {
        let arch = match le32(d, 4)? {
            7 => "x86 (32 bits)",
            0x0100_0007 => "x86-64",
            12 => "ARM (32 bits)",
            0x0100_000c => "ARM64",
            _ => "?",
        };
        return Some(vec![row("Formato", "Mach-O"), row("Arquitetura", arch)]);
    }
    if d.starts_with(&[0xca, 0xfe, 0xba, 0xbe]) {
        // o mesmo número abre classes Java e binários universais do macOS
        let n = u32::from_be_bytes(d.get(4..8)?.try_into().ok()?);
        return Some(if n < 40 {
            vec![row("Formato", "Mach-O universal")]
        } else {
            vec![row("Formato", "Java class"), row("Versão", format!("Java {}", (n & 0xffff).saturating_sub(44)))]
        });
    }
    if d.starts_with(b"\0asm") {
        return Some(vec![row("Formato", "WebAssembly"), row("Versão", le32(d, 4)?.to_string())]);
    }
    None
}

pub fn preview(path: &Path) -> Option<Preview> {
    let mut info = describe(&head(path, 64 * 1024)?)?;
    info.push(size_row(path));
    // no Windows, o ícone do próprio programa continua em destaque
    if crate::thumbs::program(path) {
        let icon = crate::thumbs::generate(&crate::thumbs::cache_dir(), path, 256).ok().and_then(|b| image::load_from_memory(&b).ok());
        if let Some(img) = icon {
            let rgba = img.to_rgba8();
            return Some(picture(rgba.width(), rgba.height(), rgba.into_raw(), info));
        }
    }
    Some(Preview::Other { info })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabecalhos_conhecidos() {
        let this = std::env::current_exe().unwrap();
        let info = describe(&head(&this, 64 * 1024).unwrap()).expect("o próprio teste é um programa");
        assert!(info.iter().any(|(k, v)| k == "Arquitetura" && !v.starts_with("0x")), "{info:?}");
        let mut elf = b"\x7fELF\x02\x01".to_vec();
        elf.resize(64, 0);
        elf[16] = 2;
        elf[18] = 62;
        assert_eq!(describe(&elf).unwrap()[1].1, "x86-64");
        assert_eq!(describe(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65]).unwrap()[1].1, "Java 21");
        assert!(describe(b"MZ").is_none(), "cortado");
        assert!(describe(b"texto").is_none());
    }
}
