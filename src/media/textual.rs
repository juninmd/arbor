//! Preview de texto: qualquer arquivo legível, com codificação detectada (BOM UTF-8/16, UTF-8 ou, para extensões
//! conhecidas de texto, Windows-1252) e JSON indentado.

use super::Preview;
use std::io::Read;
use std::path::Path;

/// Quanto do começo do arquivo a prévia lê (Configurações > Prévia).
pub fn limit() -> usize {
    crate::prefs::number("preview_text_kb") * 1024
}

/// Extensões que são texto mesmo quando a codificação não é UTF-8 (código, configuração, marcação, dados).
const KNOWN: &[&str] = &[
    // texto e marcação
    "txt",
    "text",
    "md",
    "markdown",
    "mdx",
    "mdown",
    "mkd",
    "mkdn",
    "mdwn",
    "rmd",
    "qmd",
    "psv",
    "opml",
    "wsdl",
    "xsd",
    "webmanifest",
    "har",
    "avsc",
    "gltf",
    "manifest",
    "nuspec",
    "cts",
    "fb2",
    "ino",
    "rst",
    "adoc",
    "asciidoc",
    "org",
    "tex",
    "bib",
    "log",
    "nfo",
    "diz",
    "readme",
    "rtf",
    "srt",
    "vtt",
    "ass",
    "ssa",
    "sub",
    "lrc",
    "csv",
    "tsv",
    "tab",
    "ics",
    "vcf",
    "ldif",
    "eml",
    "mbox",
    // web
    "html",
    "htm",
    "xhtml",
    "css",
    "scss",
    "sass",
    "less",
    "svg",
    "xml",
    "xsl",
    "xslt",
    "rss",
    "atom",
    "js",
    "mjs",
    "cjs",
    "jsx",
    "ts",
    "tsx",
    "vue",
    "svelte",
    "astro",
    "json",
    "jsonc",
    "json5",
    "jsonl",
    "ndjson",
    "map",
    "php",
    "phtml",
    "asp",
    "aspx",
    "jsp",
    "ejs",
    "hbs",
    "pug",
    // configuração
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "config",
    "properties",
    "env",
    "editorconfig",
    "gitignore",
    "gitattributes",
    "gitmodules",
    "dockerignore",
    "npmrc",
    "lock",
    "plist",
    "reg",
    "desktop",
    "service",
    "socket",
    "timer",
    "mount",
    "rules",
    "inf",
    "sln",
    "csproj",
    "vbproj",
    "fsproj",
    "vcxproj",
    "props",
    "targets",
    "gradle",
    "pom",
    "cmake",
    "mk",
    "make",
    "bazel",
    "bzl",
    "tf",
    "tfvars",
    "hcl",
    "nix",
    "pro",
    "pri",
    // código
    "rs",
    "go",
    "c",
    "h",
    "cc",
    "cpp",
    "cxx",
    "hpp",
    "hxx",
    "hh",
    "inl",
    "m",
    "mm",
    "cs",
    "fs",
    "fsx",
    "vb",
    "java",
    "kt",
    "kts",
    "scala",
    "sc",
    "groovy",
    "swift",
    "dart",
    "py",
    "pyi",
    "pyw",
    "ipynb",
    "rb",
    "erb",
    "rake",
    "gemspec",
    "pl",
    "pm",
    "t",
    "lua",
    "r",
    "jl",
    "ex",
    "exs",
    "erl",
    "hrl",
    "hs",
    "lhs",
    "ml",
    "mli",
    "clj",
    "cljs",
    "edn",
    "lisp",
    "el",
    "scm",
    "rkt",
    "zig",
    "nim",
    "cr",
    "d",
    "v",
    "sv",
    "svh",
    "vhd",
    "vhdl",
    "asm",
    "s",
    "nasm",
    "wat",
    "sol",
    "proto",
    "thrift",
    "graphql",
    "gql",
    "prisma",
    "sql",
    "psql",
    "plsql",
    "tcl",
    "awk",
    "sed",
    "vim",
    "vimrc",
    "ahk",
    "au3",
    "gd",
    "glsl",
    "vert",
    "frag",
    "hlsl",
    "wgsl",
    "shader",
    "cu",
    "cuh",
    "cl",
    "f",
    "f90",
    "f95",
    "for",
    "pas",
    "pp",
    "dpr",
    "cob",
    "cbl",
    "ada",
    "adb",
    "ads",
    "tla",
    "p4",
    "bas",
    "vbs",
    "vba",
    "bsh",
    // shell e automação
    "sh",
    "bash",
    "zsh",
    "fish",
    "ksh",
    "csh",
    "ps1",
    "psm1",
    "psd1",
    "bat",
    "cmd",
    "nu",
    "just",
    "mak",
    "dockerfile",
    "makefile",
    "ninja",
    "patch",
    "diff",
    "po",
    "pot",
    "strings",
    "resx",
    "xaml",
    "axaml",
    "qml",
    "ui",
    "kv",
    "fxml",
    "storyboard",
    "xib",
    "gpx",
    "kml",
    "tcx",
    "geojson",
    "gml",
    "dot",
    "gv",
    "puml",
    "mmd",
    "sty",
    "cls",
    "pem",
    "crt",
    "csr",
    "pub",
    "asc",
];

/// Arquivos sem extensão que são texto pelo nome.
const KNOWN_NAMES: &[&str] = &[
    "makefile",
    "dockerfile",
    "readme",
    "license",
    "licence",
    "copying",
    "authors",
    "changelog",
    "changes",
    "contributing",
    "notice",
    "todo",
    "codeowners",
    "procfile",
    "gemfile",
    "rakefile",
    "vagrantfile",
    "jenkinsfile",
    "brewfile",
    "justfile",
    "cmakelists.txt",
    ".bashrc",
    ".zshrc",
    ".profile",
    ".gitconfig",
    ".env",
    ".vimrc",
    ".npmrc",
];

pub fn is_known(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    KNOWN.contains(&ext.as_str()) || KNOWN_NAMES.contains(&name.as_str()) || (ext.is_empty() && name.starts_with('.') && name.len() > 1)
}

enum Decoded {
    Text(String),
    Binary,
}

fn utf16(bytes: &[u8], le: bool) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|c| if le { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) });
    char::decode_utf16(units).map(|r| r.unwrap_or('\u{fffd}')).collect()
}

/// Windows-1252 (superconjunto prático de Latin-1): os 0x80..0x9F de Latin-1 são controles, aqui viram pontuação.
fn cp1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•',
        '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }).collect()
}

/// `cut` diz que `bytes` foi cortado no limite: uma sequência UTF-8 incompleta na ponta é perda aceita.
fn decode(bytes: &[u8], cut: bool, known: bool) -> Decoded {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return decode(rest, cut, known);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Decoded::Text(utf16(rest, true));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Decoded::Text(utf16(rest, false));
    }
    if bytes.iter().take(8192).any(|&b| b == 0) {
        return Decoded::Binary;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Decoded::Text(s.to_string()),
        Err(e) if cut && e.error_len().is_none() => Decoded::Text(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned()),
        Err(_) if known => Decoded::Text(cp1252(bytes)),
        Err(_) => Decoded::Binary,
    }
}

/// Começo do arquivo decodificado e se ficou de fora um resto; `None` para vazio ou binário.
fn read(path: &Path) -> Option<(String, bool)> {
    let limit = limit();
    let mut buf = Vec::with_capacity(limit + 1);
    std::fs::File::open(path).ok()?.take(limit as u64 + 1).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    let truncated = buf.len() > limit;
    buf.truncate(limit);
    let Decoded::Text(text) = decode(&buf, truncated, is_known(path)) else { return None };
    Some((text, truncated))
}

fn plain(text: &str, truncated: bool) -> Preview {
    Preview::Text { content: text.replace('\t', "    ").replace('\r', ""), truncated }
}

/// Os bytes de um arquivo inteiro como texto; `None` se for binário.
pub fn decode_text(path: &Path, bytes: &[u8]) -> Option<String> {
    match decode(bytes, false, is_known(path)) {
        Decoded::Text(text) => Some(text),
        Decoded::Binary => None,
    }
}

/// O texto como está no disco, sem formatação.
pub fn raw(path: &Path) -> Option<Preview> {
    read(path).map(|(text, truncated)| plain(&text, truncated))
}

/// A visão formatada da extensão, ou o texto simples.
pub fn load(path: &Path) -> Option<Preview> {
    let (text, truncated) = read(path)?;
    Some(super::format::render(path, &text, truncated).unwrap_or_else(|| plain(&text, truncated)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8], cut: bool, known: bool) -> Option<String> {
        match decode(bytes, cut, known) {
            Decoded::Text(t) => Some(t),
            Decoded::Binary => None,
        }
    }

    #[test]
    fn detecta_a_codificacao() {
        assert_eq!(text("ação".as_bytes(), false, false).unwrap(), "ação");
        assert_eq!(text(b"\xEF\xBB\xBFola", false, false).unwrap(), "ola", "BOM UTF-8 sai");
        assert_eq!(text(&[0xFF, 0xFE, b'o', 0, b'i', 0], false, false).unwrap(), "oi", "UTF-16 LE");
        assert_eq!(text(&[0xFE, 0xFF, 0, b'o', 0, b'i'], false, false).unwrap(), "oi", "UTF-16 BE");
        assert_eq!(text(b"a\xe7\xe3o \x93x\x94", false, true).unwrap(), "ação “x”", "Windows-1252 só com extensão de texto");
        assert_eq!(text(b"a\xe7\xe3o", false, false), None, "sem extensão conhecida, não chuta codificação");
        assert_eq!(text(&[b'a', 0, 1, 2], false, true), None, "NUL é binário");
        assert_eq!(text(&"ação".as_bytes()[..2], true, false).unwrap(), "a", "corte no meio de um caractere");
        assert_eq!(text(&"ação".as_bytes()[..2], false, false), None, "sem corte, UTF-8 inválido é inválido");
    }

    #[test]
    fn extensoes_e_nomes_de_texto() {
        for p in ["a.rs", "A.PY", "x.tsx", "Makefile", "Dockerfile", ".env", ".gitignore", "d.yaml", "q.sql", "x.srt", "l.log"] {
            assert!(is_known(Path::new(p)), "{p}");
        }
        for p in ["a.png", "a.zip", "semextensao", "a.exe", "a.mp3"] {
            assert!(!is_known(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn json_quebrado_fica_como_esta_e_o_bruto_nao_indenta() {
        let d = tempfile::tempdir().unwrap();
        let ok = d.path().join("a.json");
        std::fs::write(&ok, r#"{"a":1,"b":[1,2]}"#).unwrap();
        let Some(Preview::Text { content, .. }) = raw(&ok) else { panic!("texto") };
        assert_eq!(content, r#"{"a":1,"b":[1,2]}"#);
        let bad = d.path().join("b.json");
        std::fs::write(&bad, "{nao").unwrap();
        assert_eq!(load(&bad).and_then(|p| p.head(1)).as_deref(), Some("{nao"));
    }

    #[test]
    fn arquivo_grande_vem_cortado_e_marcado() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("big.log");
        std::fs::write(&p, "linha\r\n".repeat(20_000)).unwrap();
        let Some(Preview::Text { content, truncated }) = load(&p) else { panic!("texto") };
        assert!(truncated);
        assert!(content.len() <= limit() && !content.contains('\r'));
    }
}
