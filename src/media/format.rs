//! Visão formatada de arquivos de texto, escolhida pela extensão: Markdown renderizado, tabela para CSV/TSV,
//! JSON e XML indentados e código com realce de sintaxe. Tudo é montado aqui, fora da thread da interface;
//! o conteúdo como está no disco continua disponível no modo bruto.

use super::Preview;
use iced::highlighter::{Settings, Stream, Theme as Syntax};
use iced::widget::markdown;
use iced::Color;
use std::path::Path;

/// Acima disto a prévia mostra texto simples: realçar e desenhar milhares de trechos pesaria na interface.
const RICH_MAX: usize = 128 * 1024;
/// Linha maior que isto (arquivo minificado) não passa pelo realce, que é quadrático em alguns casos.
const LINE_MAX: usize = 2000;
const ROWS_MAX: usize = 300;
const COLS_MAX: usize = 24;
const CELL_MAX: usize = 120;
const NEST_MAX: usize = 32;

const MARKDOWN: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn", "mdwn", "mdx", "rmd", "qmd"];
const TABLES: &[&str] = &["csv", "tsv", "tab", "psv"];
/// Texto corrido: realce não acrescenta nada.
const PLAIN: &[&str] = &["txt", "text", "log", "nfo", "diz", "readme", "license"];

fn lower_ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

/// Nome da linguagem para o realce: a extensão (ou o nome do arquivo), com os apelidos que o conjunto não conhece.
fn token(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_ascii_lowercase();
    match name.as_str() {
        "dockerfile" => return "Dockerfile".into(),
        "makefile" => return "Makefile".into(),
        "cmakelists.txt" => return "cmake".into(),
        "gemfile" | "rakefile" | "vagrantfile" | "brewfile" => return "rb".into(),
        "jenkinsfile" => return "groovy".into(),
        "justfile" | "procfile" | ".bashrc" | ".zshrc" | ".profile" | ".env" => return "sh".into(),
        ".gitconfig" | ".npmrc" | ".editorconfig" => return "ini".into(),
        _ => {}
    }
    let ext = lower_ext(path);
    match ext.as_str() {
        "jsonc" | "json5" | "jsonl" | "ndjson" | "geojson" | "map" | "webmanifest" | "har" | "avsc" | "gltf" => "json",
        "mjs" | "cjs" => "js",
        "mts" | "cts" => "ts",
        "bash" | "zsh" | "ksh" | "env" => "sh",
        "psm1" | "psd1" => "ps1",
        "tfvars" | "hcl" => "tf",
        "cfg" | "conf" | "properties" | "desktop" | "service" | "socket" | "timer" | "mount" | "inf" | "reg" => "ini",
        "csproj" | "vbproj" | "fsproj" | "vcxproj" | "props" | "targets" | "pom" | "xaml" | "axaml" | "fxml" | "plist" | "svg" | "xsd"
        | "xsl" | "xslt" | "wsdl" | "rss" | "atom" | "kml" | "gpx" | "tcx" | "gml" | "resx" | "storyboard" | "xib" | "ui" | "manifest"
        | "config" | "nuspec" | "dae" | "fb2" | "opml" => "xml",
        "htm" | "xhtml" | "vue" | "svelte" | "astro" => "html",
        "pyw" | "pyi" => "py",
        "h" => "cpp",
        "ino" => "cpp",
        _ => return ext,
    }
    .into()
}

/// Cores do realce que combinam com o tema ativo.
fn syntax_theme() -> Syntax {
    let c = crate::theme::now().void;
    if c.r + c.g + c.b < 1.5 {
        Syntax::Base16Eighties
    } else {
        Syntax::InspiredGitHub
    }
}

/// Trechos `(texto, cor)`; `None` quando a linguagem não é reconhecida (tudo sairia de uma cor só).
pub fn highlight(source: &str, token: &str) -> Option<Vec<(String, Color)>> {
    if source.len() > RICH_MAX || source.lines().any(|l| l.len() > LINE_MAX) {
        return None;
    }
    let mut stream = Stream::new(&Settings { theme: syntax_theme(), token: token.to_string() });
    let fallback = crate::theme::now().ink;
    let mut spans: Vec<(String, Color)> = Vec::new();
    let mut colors = 0;
    let mut push = |text: &str, color: Color, spans: &mut Vec<(String, Color)>| match spans.last_mut() {
        // espaços não mostram cor: juntar poupa trechos
        Some((last, c)) if *c == color || text.trim().is_empty() => last.push_str(text),
        _ => {
            colors += usize::from(!spans.iter().take(64).any(|(_, c)| *c == color));
            spans.push((text.to_string(), color));
        }
    };
    for line in source.lines() {
        for (range, h) in stream.highlight_line(line) {
            if let Some(part) = line.get(range) {
                push(part, h.color().unwrap_or(fallback), &mut spans);
            }
        }
        stream.commit();
        match spans.last_mut() {
            Some((last, _)) => last.push('\n'),
            None => spans.push(("\n".into(), fallback)),
        }
    }
    (colors > 1).then_some(spans)
}

fn pretty_value(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// JSON inteiro ou uma linha por documento (JSON Lines), indentado.
fn pretty_json(ext: &str, text: &str, truncated: bool) -> Option<String> {
    match ext {
        "jsonl" | "ndjson" => {
            let mut lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            if truncated {
                lines.pop();
            }
            let all: Option<Vec<String>> = lines.into_iter().map(pretty_value).collect();
            all.map(|v| v.join("\n"))
        }
        "json" | "geojson" | "webmanifest" | "har" | "map" | "avsc" | "gltf" if !truncated => pretty_value(text),
        _ => None,
    }
}

/// Indenta XML minificado (linhas enormes); o que já vem formatado fica como está.
fn pretty_xml(text: &str) -> Option<String> {
    if !text.lines().any(|l| l.len() > 400) {
        return None;
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    for (i, part) in text.split('<').enumerate() {
        if i == 0 {
            out.push_str(part.trim());
            continue;
        }
        let closing = part.starts_with('/');
        let (tag, tail) = part.split_once('>').unwrap_or((part, ""));
        if closing {
            depth = depth.saturating_sub(1);
        }
        // `<a>texto</a>` numa linha só: o fechamento acompanha o texto que veio antes
        let inline = closing && !out.ends_with('>');
        if !inline {
            if !out.is_empty() {
                out.push('\n');
            }
            out.extend(std::iter::repeat_n("  ", depth.min(40)));
        }
        out.push('<');
        out.push_str(tag);
        out.push('>');
        out.push_str(tail.trim());
        if !closing && !tag.ends_with('/') && !tag.starts_with(['?', '!']) {
            depth += 1;
        }
    }
    Some(out)
}

/// CSV com aspas (RFC 4180). Devolve no máximo `max` linhas e diz quantas ficaram de fora.
fn parse_csv(text: &str, sep: char, max: usize) -> (Vec<Vec<String>>, usize) {
    let (mut rows, mut row, mut cell, mut quoted, mut skipped) = (Vec::new(), Vec::new(), String::new(), false, 0);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                let done = std::mem::take(&mut row);
                if rows.len() < max {
                    rows.push(done);
                } else {
                    skipped += 1;
                }
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        if rows.len() < max {
            rows.push(row);
        } else {
            skipped += 1;
        }
    }
    (rows, skipped)
}

fn separator(ext: &str, text: &str) -> char {
    match ext {
        "tsv" | "tab" => '\t',
        "psv" => '|',
        // planilhas em português exportam com ponto e vírgula
        _ => {
            let first = text.lines().next().unwrap_or_default();
            [';', '\t'].into_iter().find(|&s| first.matches(s).count() > first.matches(',').count()).unwrap_or(',')
        }
    }
}

/// Primeira linha é o cabeçalho; linhas curtas são completadas e células longas, cortadas.
pub fn table(mut rows: Vec<Vec<String>>, skipped: usize, truncated: bool) -> Option<Preview> {
    let cols = rows.iter().map(Vec::len).max()?.min(COLS_MAX);
    if cols == 0 {
        return None;
    }
    let more = skipped + rows.len().saturating_sub(ROWS_MAX + 1);
    rows.truncate(ROWS_MAX + 1);
    for row in &mut rows {
        row.resize(cols, String::new());
        for cell in row.iter_mut() {
            let flat = cell.replace(['\n', '\r', '\t'], " ");
            *cell = match flat.char_indices().nth(CELL_MAX) {
                Some((i, _)) => format!("{}…", &flat[..i]),
                None => flat,
            };
        }
    }
    let header = rows.remove(0);
    Some(Preview::Table { header, rows, more, truncated })
}

/// Linha de separação ("-----", "* * *"): um só caractere repetido, não é aninhamento.
fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    marks.next().is_some_and(|first| "-*".contains(first) && marks.all(|c| c == first))
}

/// Citações e listas aninhadas viram widgets aninhados: milhares num arquivo forjado estourariam a pilha.
fn nests_too_deep(source: &str) -> bool {
    source.lines().any(|l| l.chars().take_while(|c| " >-*+.0123456789".contains(*c)).filter(|c| ">-*+.".contains(*c)).count() > NEST_MAX)
}

pub fn markdown_preview(source: String, truncated: bool) -> Preview {
    // linhas de separação ("-----") são longas e legítimas
    let deep = nests_too_deep(&source.lines().filter(|l| !is_rule(l)).collect::<Vec<_>>().join("\n"));
    if deep {
        return Preview::Text { content: source, truncated };
    }
    let items = markdown::parse(&source).collect();
    Preview::Markdown { items, source, truncated }
}

/// Visão formatada de um texto já decodificado; `None` quando o texto simples é o melhor que há.
pub fn render(path: &Path, text: &str, truncated: bool) -> Option<Preview> {
    let ext = lower_ext(path);
    if TABLES.contains(&ext.as_str()) {
        let (rows, skipped) = parse_csv(text, separator(&ext, text), ROWS_MAX + 1);
        return table(rows, skipped, truncated);
    }
    let clean = text.replace('\t', "    ").replace('\r', "");
    if MARKDOWN.contains(&ext.as_str()) {
        return (clean.len() <= RICH_MAX).then(|| markdown_preview(clean, truncated));
    }
    if PLAIN.contains(&ext.as_str()) {
        return None;
    }
    if let Some(p) = super::document::text(&ext, text, truncated) {
        return Some(p);
    }
    let token = token(path);
    let pretty = pretty_json(&ext, text, truncated).or_else(|| if token == "xml" { pretty_xml(&clean) } else { None });
    let reformatted = pretty.is_some();
    let source = pretty.unwrap_or(clean);
    match highlight(&source, &token) {
        Some(spans) => Some(Preview::Code { spans, source, truncated }),
        // indentado, mas grande demais ou sem realce: ainda vale mais que o original
        None => reformatted.then_some(Preview::Text { content: source, truncated }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(name: &str, text: &str) -> Option<Preview> {
        render(Path::new(name), text, false)
    }

    #[test]
    fn markdown_vira_itens() {
        for name in ["README.md", "a.MDX", "b.markdown"] {
            let Some(Preview::Markdown { items, .. }) = run(name, "# Título\n\n- um\n- dois\n") else { panic!("{name}") };
            assert_eq!(items.len(), 2, "{name}");
        }
    }

    #[test]
    fn aninhamento_forjado_vira_texto_simples() {
        let quotes = format!("{} x", ">".repeat(5000));
        assert!(matches!(run("a.md", &quotes), Some(Preview::Text { .. })));
        assert!(matches!(run("a.md", &"* - ".repeat(40)), Some(Preview::Text { .. })));
        assert!(matches!(run("a.md", &format!("a\n\n{}\n", "-".repeat(80))), Some(Preview::Markdown { .. })));
    }

    #[test]
    fn codigo_e_realcado_pela_extensao() {
        for (name, text) in [
            ("a.rs", "fn main() { let x = 1; }"),
            ("a.py", "def f(x):\n    return 'y'"),
            ("a.tsx", "const a: number = 1; // c"),
            ("a.yaml", "chave: 1\n# c\n"),
            ("a.toml", "[a]\nb = \"c\"\n"),
            ("Dockerfile", "FROM rust:1\nRUN echo \"x\"\n"),
            ("a.csproj", "<Project Sdk=\"x\"></Project>"),
            ("a.diff", "--- a\n+++ b\n-x\n+y\n"),
            ("a.go", "package main // c"),
            ("a.sql", "SELECT * FROM t WHERE a = 'b';"),
        ] {
            assert!(matches!(run(name, text), Some(Preview::Code { .. })), "{name}");
        }
        assert!(run("a.txt", "fn main() {}").is_none());
        assert!(run("a.desconhecida", "qualquer coisa").is_none());
        assert!(run("a.rs", &"x".repeat(LINE_MAX + 1)).is_none(), "minificado fica simples");
    }

    #[test]
    fn json_indenta_sem_reordenar_as_chaves() {
        let Some(Preview::Code { source, .. }) = run("a.json", r#"{"z":1,"a":[1,2]}"#) else { panic!("código") };
        assert!(source.find("\"z\"").unwrap() < source.find("\"a\"").unwrap(), "{source}");
        assert!(source.contains("\n  \"z\": 1"), "{source}");
        let Some(Preview::Code { source, .. }) = run("a.jsonl", "{\"a\":1}\n{\"a\":2}\n") else { panic!("código") };
        assert_eq!(source.matches('{').count(), 2);
        assert!(source.contains("\n  \"a\": 2"), "{source}");
    }

    #[test]
    fn xml_minificado_ganha_linhas() {
        let xml = format!("<?xml version=\"1.0\"?><a>{}</a>", "<b c=\"1\">t</b><d/>".repeat(40));
        let pretty = pretty_xml(&xml).unwrap();
        assert!(pretty.contains("<a>\n  <b c=\"1\">t</b>\n  <d/>"), "{pretty}");
        assert!(pretty.ends_with("\n</a>"), "{pretty}");
        assert!(pretty_xml("<a>\n  <b/>\n</a>").is_none(), "já formatado");
    }

    #[test]
    fn csv_vira_tabela() {
        let Some(Preview::Table { header, rows, more, .. }) = run("a.csv", "nome,nota\r\n\"Silva, Ana\",\"diz \"\"oi\"\"\"\r\nb\r\n")
        else {
            panic!("tabela")
        };
        assert_eq!(header, ["nome", "nota"]);
        assert_eq!(rows, [["Silva, Ana", "diz \"oi\""], ["b", ""]]);
        assert_eq!(more, 0);
        let Some(Preview::Table { header, .. }) = run("a.csv", "a;b;c\n1;2;3\n") else { panic!("tabela") };
        assert_eq!(header.len(), 3, "ponto e vírgula");
        let Some(Preview::Table { header, .. }) = run("a.tsv", "a\tb\n") else { panic!("tabela") };
        assert_eq!(header, ["a", "b"]);
        let big = "a,b\n".repeat(ROWS_MAX + 51);
        let Some(Preview::Table { rows, more, .. }) = run("b.csv", &big) else { panic!("tabela") };
        assert_eq!((rows.len(), more), (ROWS_MAX, 50));
    }
}
