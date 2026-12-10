//! Conteúdo de documentos: Office e OpenDocument, EPUB, notebooks, páginas, e-mails, legendas, calendários,
//! contatos e RTF viram Markdown ou tabela. Dos pacotes ZIP só os membros necessários são lidos, com teto.

use super::format::{markdown_preview, table};
use super::markup::{attr, escape, html_to_markdown, tokens, unescape, Token, Writer};
use super::Preview;
use arbor_core::zip_peek;
use std::io::Read;
use std::path::Path;

/// Um membro (ou notebook) maior que isto não é aberto: fica a prévia que já havia (capa, listagem).
const MEMBER_MAX: u64 = 8 * 1024 * 1024;
const ROWS: usize = 301;
const COLS: usize = 24;

fn lower_ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

/// Corta no limite de leitura da prévia, num fim de linha.
fn clip(mut source: String) -> (String, bool) {
    let limit = super::textual::limit().min(128 * 1024);
    if source.len() <= limit {
        return (source, false);
    }
    let mut end = limit;
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    end = source[..end].rfind('\n').unwrap_or(end);
    source.truncate(end);
    (source, true)
}

fn rendered(source: String) -> Option<Preview> {
    let (source, truncated) = clip(source);
    (!source.trim().is_empty()).then(|| markdown_preview(source, truncated))
}

fn member(path: &Path, name: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&zip_peek::read(path, name, MEMBER_MAX)?).into_owned())
}

/// Formatos que não são texto no disco (pacotes ZIP) ou que precisam do arquivo inteiro (notebook).
pub fn package(path: &Path) -> Option<Preview> {
    match lower_ext(path).as_str() {
        "docx" | "docm" | "dotx" => rendered(word(&member(path, "word/document.xml")?)),
        "odt" | "ott" | "odp" | "otp" => rendered(open_text(&member(path, "content.xml")?)),
        "ods" | "ots" => table(open_sheet(&member(path, "content.xml")?), 0, false),
        "xlsx" | "xlsm" | "xltx" => sheet(path),
        "pptx" | "pptm" | "ppsx" | "potx" => rendered(slides(path)?),
        "epub" => rendered(book(path)?),
        "ipynb" => {
            let mut json = String::new();
            std::fs::File::open(path).ok()?.take(MEMBER_MAX).read_to_string(&mut json).ok()?;
            rendered(notebook(&json)?)
        }
        _ => None,
    }
}

/// Formatos de texto com uma visão própria; `None` deixa o realce comum cuidar.
pub fn text(ext: &str, source: &str, truncated: bool) -> Option<Preview> {
    let source = source.replace('\r', "");
    let mark = |md: String| {
        let (md, cut) = clip(md);
        (!md.trim().is_empty()).then(|| markdown_preview(md, cut || truncated))
    };
    match ext {
        "html" | "htm" | "xhtml" => mark(html_to_markdown(&source)),
        "fb2" => mark(fiction_book(&source)),
        "eml" => mark(mail(&source)),
        "rtf" => mark(rtf(&source)),
        "srt" | "vtt" => table(subtitles(&source), 0, truncated),
        "ics" => table(
            records(&source, "VEVENT", &[("SUMMARY", "Título"), ("DTSTART", "Início"), ("DTEND", "Fim"), ("LOCATION", "Local")]),
            0,
            truncated,
        ),
        "vcf" => {
            table(records(&source, "VCARD", &[("FN", "Nome"), ("TEL", "Telefone"), ("EMAIL", "E-mail"), ("ORG", "Empresa")]), 0, truncated)
        }
        _ => None,
    }
}

// ---------- Office e OpenDocument ----------

/// `word/document.xml`: títulos, listas, tabelas e parágrafos.
fn word(xml: &str) -> String {
    let mut w = Writer::default();
    let (mut paragraph, mut prefix, mut in_text) = (String::new(), String::new(), false);
    let (mut row, mut table_rows): (Vec<String>, usize) = (Vec::new(), 0);
    let mut cell: Option<String> = None;
    for token in tokens(xml) {
        match token {
            Token::Open { name, attrs, empty } => match name.as_str() {
                "w:t" => in_text = !empty,
                "w:tab" | "w:br" => paragraph.push(' '),
                "w:pstyle" => {
                    let style = attr(attrs, "w:val").unwrap_or_default().to_ascii_lowercase();
                    let level = style.strip_prefix("heading").or_else(|| style.strip_prefix("ttulo")).and_then(|n| n.parse::<usize>().ok());
                    if let Some(level) = level.or((style == "title").then_some(1)) {
                        prefix = format!("{} ", "#".repeat(level.clamp(1, 6)));
                    }
                }
                "w:numpr" if prefix.is_empty() => prefix = "- ".into(),
                "w:tbl" => {
                    w.block();
                    table_rows = 0;
                }
                "w:tc" => cell = Some(String::new()),
                _ => {}
            },
            Token::Close(name) => match name.as_str() {
                "w:t" => in_text = false,
                "w:p" => {
                    let text = escape(paragraph.trim());
                    match cell.as_mut() {
                        Some(c) if !text.is_empty() => {
                            if !c.is_empty() {
                                c.push(' ');
                            }
                            c.push_str(&text);
                        }
                        Some(_) => {}
                        None if !text.is_empty() => {
                            if prefix == "- " && w.out.lines().last().is_some_and(|l| l.starts_with("- ")) {
                                w.line();
                            } else {
                                w.block();
                            }
                            w.out.push_str(&prefix);
                            w.out.push_str(&text);
                        }
                        None => {}
                    }
                    paragraph.clear();
                    prefix.clear();
                }
                "w:tc" => row.push(cell.take().unwrap_or_default()),
                "w:tr" => {
                    w.line();
                    w.out.push_str(&format!("| {} |", row.join(" | ")));
                    if table_rows == 0 {
                        w.line();
                        w.out.push_str(&format!("|{}", "---|".repeat(row.len())));
                    }
                    table_rows += 1;
                    row.clear();
                }
                "w:tbl" => w.block(),
                _ => {}
            },
            Token::Text(t) if in_text => paragraph.push_str(&unescape(t)),
            Token::Text(_) => {}
        }
    }
    w.out
}

/// `content.xml` de um texto ou apresentação OpenDocument.
fn open_text(xml: &str) -> String {
    let mut w = Writer::default();
    let (mut depth, mut lists) = (0usize, 0usize);
    for token in tokens(xml) {
        match token {
            Token::Open { name, attrs, empty } => match name.as_str() {
                "text:h" if !empty => {
                    let level = attr(attrs, "text:outline-level").and_then(|l| l.parse::<usize>().ok()).unwrap_or(1);
                    w.block();
                    w.out.push_str(&format!("{} ", "#".repeat(level.clamp(1, 6))));
                    depth += 1;
                }
                "text:p" if !empty => {
                    if lists > 0 {
                        w.line();
                        w.out.push_str("- ");
                    } else {
                        w.block();
                    }
                    depth += 1;
                }
                "text:list" if !empty => lists += 1,
                "text:s" | "text:tab" | "text:line-break" => w.out.push(' '),
                "draw:page" => {
                    w.block();
                    w.out.push_str(&format!("## {}", escape(&attr(attrs, "draw:name").unwrap_or_default())));
                }
                _ => {}
            },
            Token::Close(name) => match name.as_str() {
                "text:h" | "text:p" => depth = depth.saturating_sub(1),
                "text:list" => lists = lists.saturating_sub(1),
                _ => {}
            },
            Token::Text(t) if depth > 0 => w.text(&unescape(t)),
            Token::Text(_) => {}
        }
    }
    w.out
}

/// Primeira planilha de um ODS; células repetidas são expandidas até o teto.
fn open_sheet(xml: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut repeat, mut in_cell) = (Vec::new(), Vec::new(), String::new(), 1, false);
    for token in tokens(xml) {
        match token {
            Token::Open { name, attrs, empty } if name == "table:table-cell" || name == "table:covered-table-cell" => {
                repeat = attr(attrs, "table:number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1usize);
                in_cell = !empty;
                if empty {
                    row.extend(std::iter::repeat_n(String::new(), repeat.min(COLS)));
                }
            }
            Token::Close(name) => match name.as_str() {
                "table:table-cell" | "table:covered-table-cell" => {
                    row.extend(std::iter::repeat_n(std::mem::take(&mut cell), repeat.min(COLS)));
                    in_cell = false;
                }
                "table:table-row" => {
                    while row.last().is_some_and(String::is_empty) {
                        row.pop();
                    }
                    if !row.is_empty() && rows.len() < ROWS {
                        rows.push(std::mem::take(&mut row));
                    }
                    row.clear();
                }
                "table:table" => break,
                _ => {}
            },
            Token::Text(t) if in_cell => cell.push_str(&unescape(t)),
            _ => {}
        }
    }
    rows
}

/// "BC12" é a coluna 54 (a partir de zero).
fn column_of(reference: &str) -> Option<usize> {
    let n = reference
        .bytes()
        .take_while(u8::is_ascii_uppercase)
        .try_fold(0usize, |n, b| n.checked_mul(26)?.checked_add((b - b'A' + 1) as usize))?;
    n.checked_sub(1)
}

/// Texto de cada `<si>` do XLSX.
fn shared_strings(xml: &str) -> Vec<String> {
    let (mut out, mut item, mut in_text) = (Vec::new(), String::new(), false);
    for token in tokens(xml) {
        match token {
            Token::Open { name, empty, .. } if name == "t" => in_text = !empty,
            Token::Close(name) if name == "t" => in_text = false,
            Token::Close(name) if name == "si" => out.push(std::mem::take(&mut item)),
            Token::Text(t) if in_text => item.push_str(&unescape(t)),
            _ => {}
        }
    }
    out
}

fn sheet_rows(xml: &str, strings: &[String]) -> Vec<Vec<String>> {
    let (mut rows, mut row): (Vec<Vec<String>>, Vec<String>) = (Vec::new(), Vec::new());
    let (mut column, mut kind, mut value, mut in_value) = (0, String::new(), String::new(), false);
    for token in tokens(xml) {
        match token {
            Token::Open { name, attrs, empty } => match name.as_str() {
                "c" => {
                    column = attr(attrs, "r").and_then(|r| column_of(&r)).unwrap_or(row.len());
                    kind = attr(attrs, "t").unwrap_or_default();
                }
                "v" | "t" => in_value = !empty,
                _ => {}
            },
            Token::Close(name) => match name.as_str() {
                "v" | "t" => in_value = false,
                "c" => {
                    let text = std::mem::take(&mut value);
                    let text = match kind.as_str() {
                        "s" => text.parse::<usize>().ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default(),
                        "b" => if text == "1" { "TRUE" } else { "FALSE" }.to_string(),
                        _ => text,
                    };
                    if column < COLS && !text.is_empty() {
                        row.resize(row.len().max(column + 1), String::new());
                        row[column] = text;
                    }
                }
                "row" if !row.is_empty() => {
                    rows.push(std::mem::take(&mut row));
                    if rows.len() == ROWS {
                        break;
                    }
                }
                _ => {}
            },
            Token::Text(t) if in_value => value.push_str(&unescape(t)),
            Token::Text(_) => {}
        }
    }
    rows
}

/// Primeira planilha do XLSX.
fn sheet(path: &Path) -> Option<Preview> {
    let strings = member(path, "xl/sharedStrings.xml").map(|x| shared_strings(&x)).unwrap_or_default();
    let rows = sheet_rows(&member(path, "xl/worksheets/sheet1.xml")?, &strings);
    table(rows, 0, false)
}

/// Texto de cada slide do PPTX, na ordem.
fn slides(path: &Path) -> Option<String> {
    let names = zip_peek::names(path, 10_000)?;
    let mut numbers: Vec<u32> =
        names.iter().filter_map(|n| n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok()).collect();
    numbers.sort_unstable();
    let mut w = Writer::default();
    for n in numbers.into_iter().take(200) {
        let xml = member(path, &format!("ppt/slides/slide{n}.xml"))?;
        w.block();
        w.out.push_str(&format!("## Slide {n}"));
        let (mut paragraph, mut in_text) = (String::new(), false);
        for token in tokens(&xml) {
            match token {
                Token::Open { name, empty, .. } if name == "a:t" => in_text = !empty,
                Token::Close(name) if name == "a:t" => in_text = false,
                Token::Close(name) if name == "a:p" => {
                    if !paragraph.trim().is_empty() {
                        w.block();
                        w.out.push_str(&escape(paragraph.trim()));
                    }
                    paragraph.clear();
                }
                Token::Text(t) if in_text => paragraph.push_str(&unescape(t)),
                _ => {}
            }
        }
    }
    Some(w.out)
}

// ---------- livros e notebooks ----------

/// Capítulos do EPUB na ordem de leitura, até encher a prévia.
fn book(path: &Path) -> Option<String> {
    let container = member(path, "META-INF/container.xml")?;
    let opf_path = tokens(&container).find_map(|t| match t {
        Token::Open { name, attrs, .. } if name == "rootfile" => attr(attrs, "full-path"),
        _ => None,
    })?;
    let base = opf_path.rsplit_once('/').map_or(String::new(), |(dir, _)| format!("{dir}/"));
    let opf = member(path, &opf_path)?;
    let (mut items, mut spine) = (std::collections::HashMap::new(), Vec::new());
    for token in tokens(&opf) {
        if let Token::Open { name, attrs, .. } = token {
            match name.as_str() {
                "item" => {
                    if let (Some(id), Some(href)) = (attr(attrs, "id"), attr(attrs, "href")) {
                        items.insert(id, href);
                    }
                }
                "itemref" => spine.extend(attr(attrs, "idref")),
                _ => {}
            }
        }
    }
    let mut out = String::new();
    for href in spine.iter().filter_map(|id| items.get(id)) {
        if out.len() > super::textual::limit() {
            break;
        }
        if let Some(chapter) = member(path, &format!("{base}{href}")) {
            let md = html_to_markdown(&chapter);
            if !md.is_empty() {
                out.push_str(&md);
                out.push_str("\n\n");
            }
        }
    }
    Some(out)
}

/// FictionBook: XML com nomes próprios para os mesmos blocos do HTML.
fn fiction_book(xml: &str) -> String {
    let body = xml.find("<body").map_or(xml, |i| &xml[i..]);
    let body = body.find("<binary").map_or(body, |i| &body[..i]);
    html_to_markdown(
        &body.replace("<title>", "<h2>").replace("</title>", "</h2>").replace("<emphasis>", "<em>").replace("</emphasis>", "</em>"),
    )
}

/// Células de um notebook: texto como está, código em blocos e a saída de texto de cada um.
fn notebook(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let join = |v: &serde_json::Value| match v {
        serde_json::Value::Array(lines) => lines.iter().filter_map(|l| l.as_str()).collect::<String>(),
        other => other.as_str().unwrap_or_default().to_string(),
    };
    let language = v["metadata"]["language_info"]["name"].as_str().unwrap_or("python");
    // cerca maior que qualquer uma dentro da célula
    let fenced = |lang: &str, code: &str| format!("~~~~~{lang}\n{}\n~~~~~\n\n", code.trim_end());
    let mut out = String::new();
    for cell in v["cells"].as_array()? {
        let source = join(&cell["source"]);
        match cell["cell_type"].as_str() {
            Some("markdown") => {
                out.push_str(source.trim_end());
                out.push_str("\n\n");
            }
            Some("code") if !source.trim().is_empty() => {
                out.push_str(&fenced(language, &source));
                for output in cell["outputs"].as_array().into_iter().flatten() {
                    let text = join(if output["text"].is_null() { &output["data"]["text/plain"] } else { &output["text"] });
                    if !text.trim().is_empty() {
                        out.push_str(&fenced("", &text.chars().take(2000).collect::<String>()));
                    }
                }
            }
            _ => {}
        }
        if out.len() > super::textual::limit() {
            break;
        }
    }
    Some(out)
}

// ---------- e-mail, legendas, agenda, contatos, RTF ----------

fn base64(text: &str) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(text.len() * 3 / 4), 0u32, 0);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// Quoted-printable (RFC 2045); com `word`, o "_" das palavras codificadas de cabeçalho vira espaço.
fn quoted_printable(text: &str, word: bool) -> Vec<u8> {
    let bytes = text.replace("=\n", "").into_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'=', Some(b)) => {
                out.push(b);
                i += 2;
            }
            (b'_', _) if word => out.push(b' '),
            (b, _) => out.push(b),
        }
        i += 1;
    }
    out
}

fn charset(bytes: Vec<u8>, name: &str) -> String {
    if name.to_ascii_lowercase().contains("8859") || name.to_ascii_lowercase().contains("1252") {
        return bytes.into_iter().map(|b| b as char).collect();
    }
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `=?utf-8?B?...?=` e `?Q?` em assuntos e nomes.
fn header_words(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find("=?") {
        let mut parts = rest[start + 2..].splitn(3, '?');
        let (Some(set), Some(kind), Some(tail)) = (parts.next(), parts.next(), parts.next()) else { break };
        let Some((data, after)) = tail.split_once("?=") else { break };
        let bytes = if kind.eq_ignore_ascii_case("b") { base64(data) } else { quoted_printable(data, true) };
        // espaço entre duas palavras codificadas não conta
        if !rest[..start].trim().is_empty() {
            out.push_str(&rest[..start]);
        }
        out.push_str(&charset(bytes, set));
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Cabeçalhos (com continuação) e o resto.
fn split_headers(part: &str) -> (Vec<(String, String)>, &str) {
    let (head, body) = part.split_once("\n\n").unwrap_or((part, ""));
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some((_, v)) = headers.last_mut() {
                v.push(' ');
                v.push_str(line.trim());
            }
        } else if let Some((k, v)) = line.split_once(':') {
            headers.push((k.to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    (headers, body)
}

fn param(value: &str, key: &str) -> Option<String> {
    value
        .split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim_matches('"').to_string())
}

/// O melhor corpo de uma parte MIME como Markdown: texto simples antes de HTML.
fn mime_body(part: &str, depth: usize) -> Option<(bool, String)> {
    let (headers, body) = split_headers(part);
    let get = |k: &str| headers.iter().find(|(h, _)| h == k).map(|(_, v)| v.as_str()).unwrap_or_default();
    let kind = get("content-type").to_ascii_lowercase();
    if kind.starts_with("multipart/") {
        let boundary = param(get("content-type"), "boundary").filter(|_| depth < 5)?;
        let parts: Vec<_> =
            body.split(&format!("--{boundary}")).skip(1).filter_map(|p| mime_body(p.trim_start_matches('\n'), depth + 1)).collect();
        return parts.iter().find(|(html, _)| !html).or_else(|| parts.first()).cloned();
    }
    let html = kind.starts_with("text/html");
    if !(kind.is_empty() || html || kind.starts_with("text/plain")) || get("content-disposition").starts_with("attachment") {
        return None;
    }
    let set = param(get("content-type"), "charset").unwrap_or_default();
    let text = match get("content-transfer-encoding").to_ascii_lowercase().as_str() {
        "base64" => charset(base64(body), &set),
        "quoted-printable" => charset(quoted_printable(body, false), &set),
        _ => body.to_string(),
    }
    .replace('\r', "");
    // texto simples: uma quebra no original continua sendo uma quebra
    let text = if html { html_to_markdown(&text) } else { text.lines().map(escape).collect::<Vec<_>>().join("  \n") };
    Some((html, text))
}

fn mail(source: &str) -> String {
    let (headers, _) = split_headers(source);
    let mut out = String::new();
    for (key, label) in [("subject", "Subject"), ("from", "From"), ("to", "To"), ("cc", "Cc"), ("date", "Date")] {
        if let Some((_, v)) = headers.iter().find(|(k, _)| k == key) {
            out.push_str(&format!("**{label}:** {}  \n", escape(&header_words(v))));
        }
    }
    if out.is_empty() {
        return out;
    }
    if let Some((_, body)) = mime_body(source, 0) {
        out.push_str("\n---\n\n");
        out.push_str(&body);
    }
    out
}

/// SRT e WebVTT: início, fim e a fala de cada bloco.
fn subtitles(source: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec!["Início".to_string(), "Fim".to_string(), "Texto".to_string()]];
    for block in source.split("\n\n") {
        let mut lines = block.lines();
        let Some((start, end)) = lines.by_ref().find_map(|l| l.split_once("-->")) else { continue };
        let end = end.split_whitespace().next().unwrap_or_default();
        let speech = lines.collect::<Vec<_>>().join(" ");
        rows.push(vec![start.trim().to_string(), end.to_string(), html_text(&speech)]);
    }
    if rows.len() == 1 {
        rows.clear();
    }
    rows
}

/// Tira marcas como `<i>` de uma legenda.
fn html_text(line: &str) -> String {
    tokens(line).filter_map(|t| if let Token::Text(t) = t { Some(unescape(t)) } else { None }).collect()
}

/// Blocos `BEGIN:kind` de iCalendar e vCard como linhas de uma tabela.
fn records(source: &str, kind: &str, fields: &[(&str, &str)]) -> Vec<Vec<String>> {
    // linhas começadas por espaço continuam a anterior (RFC 5545 e 6350)
    let unfolded = source.replace("\n ", "").replace("\n\t", "");
    let mut rows = vec![fields.iter().map(|(_, label)| label.to_string()).collect::<Vec<_>>()];
    let mut current: Option<Vec<String>> = None;
    for line in unfolded.lines() {
        if line.eq_ignore_ascii_case(&format!("BEGIN:{kind}")) {
            current = Some(vec![String::new(); fields.len()]);
        } else if line.eq_ignore_ascii_case(&format!("END:{kind}")) {
            rows.extend(current.take());
        } else if let (Some(row), Some((key, value))) = (current.as_mut(), line.split_once(':')) {
            let name = key.split(';').next().unwrap_or_default();
            if let Some(i) = fields.iter().position(|(f, _)| name.eq_ignore_ascii_case(f)) {
                let value = value.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ");
                if !row[i].is_empty() {
                    row[i].push_str(", ");
                }
                row[i].push_str(value.trim_matches(';'));
            }
        }
    }
    if rows.len() == 1 {
        rows.clear();
    }
    rows
}

/// O texto de um RTF, sem os grupos de fontes, cores e figuras.
fn rtf(source: &str) -> String {
    let (mut out, mut skip, mut depth) = (String::new(), None::<usize>, 0usize);
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => depth += 1,
            '}' => {
                if skip == Some(depth) {
                    skip = None;
                }
                depth = depth.saturating_sub(1);
            }
            '\\' => {
                let Some(&next) = chars.peek() else { break };
                if !next.is_ascii_alphabetic() {
                    chars.next();
                    match next {
                        '*' => skip = skip.or(Some(depth)),
                        '\'' => {
                            let hex: String = [chars.next(), chars.next()].into_iter().flatten().collect();
                            if let (None, Ok(b)) = (skip, u8::from_str_radix(&hex, 16)) {
                                out.push(b as char);
                            }
                        }
                        '\\' | '{' | '}' if skip.is_none() => out.push(next),
                        _ => {}
                    }
                    continue;
                }
                let mut word = String::new();
                while let Some(&l) = chars.peek().filter(|l| l.is_ascii_alphabetic()) {
                    word.push(l);
                    chars.next();
                }
                let mut number = String::new();
                while let Some(&d) = chars.peek().filter(|d| d.is_ascii_digit() || **d == '-') {
                    number.push(d);
                    chars.next();
                }
                chars.next_if_eq(&' ');
                match word.as_str() {
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" => skip = skip.or(Some(depth)),
                    "par" | "line" if skip.is_none() => out.push('\n'),
                    "tab" if skip.is_none() => out.push(' '),
                    "u" if skip.is_none() => {
                        out.extend(number.parse::<i32>().ok().and_then(|n| char::from_u32(if n < 0 { n + 65536 } else { n } as u32)));
                        // o caractere seguinte é o substituto para leitores sem Unicode
                        chars.next_if(|&c| c != '\\' && c != '{' && c != '}');
                    }
                    _ => {}
                }
            }
            '\r' | '\n' => {}
            c if skip.is_none() => out.push(c),
            _ => {}
        }
    }
    out.lines().map(str::trim).filter(|l| !l.is_empty()).map(escape).collect::<Vec<_>>().join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(dir: &Path, name: &str, members: &[(&str, &str)]) -> std::path::PathBuf {
        let p = dir.join(name);
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (member, body) in members {
            z.start_file(*member, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        p
    }

    fn source(p: Option<Preview>) -> String {
        match p {
            Some(Preview::Markdown { source, .. }) => source,
            other => panic!("esperava Markdown, veio {other:?}"),
        }
    }

    fn grid(p: Option<Preview>) -> Vec<Vec<String>> {
        match p {
            Some(Preview::Table { header, rows, .. }) => std::iter::once(header).chain(rows).collect(),
            other => panic!("esperava tabela, veio {other:?}"),
        }
    }

    #[test]
    fn word_com_titulo_lista_e_tabela() {
        let xml = "<w:document><w:body><w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Título</w:t></w:r></w:p>\
                   <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t xml:space=\"preserve\">um </w:t><w:t>*dois*</w:t></w:r></w:p>\
                   <w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>\
                   </w:body></w:document>";
        assert_eq!(word(xml).trim(), "# Título\n\n- um \\*dois\\*\n\n| a | b |\n|---|---|");
        let d = tempfile::tempdir().unwrap();
        let p = zip(d.path(), "a.docx", &[("word/document.xml", xml)]);
        assert!(source(package(&p)).starts_with("# Título"));
    }

    #[test]
    fn planilhas_xlsx_e_ods() {
        let d = tempfile::tempdir().unwrap();
        let x = zip(
            d.path(),
            "a.xlsx",
            &[
                ("xl/sharedStrings.xml", "<sst><si><t>nome</t></si><si><r><t>A</t></r><r><t>na</t></r></si></sst>"),
                (
                    "xl/worksheets/sheet1.xml",
                    "<worksheet><sheetData><row><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\" t=\"inlineStr\"><is><t>n</t></is></c></row>\
                     <row><c r=\"A2\" t=\"s\"><v>1</v></c><c r=\"B2\"><v>9.5</v></c></row></sheetData></worksheet>",
                ),
            ],
        );
        assert_eq!(grid(package(&x)), [["nome", "n"], ["Ana", "9.5"]]);
        let content = "<table:table><table:table-row><table:table-cell><text:p>a</text:p></table:table-cell>\
                       <table:table-cell table:number-columns-repeated=\"1000\"/></table:table-row></table:table>";
        let o = zip(d.path(), "a.ods", &[("content.xml", content)]);
        assert_eq!(grid(package(&o)), [["a"]]);
    }

    #[test]
    fn odt_pptx_e_epub() {
        let d = tempfile::tempdir().unwrap();
        let o = zip(d.path(), "a.odt", &[("content.xml", "<text:h text:outline-level=\"2\">T</text:h><text:p>corpo</text:p>")]);
        assert_eq!(source(package(&o)), "## T\n\ncorpo");
        let p = zip(
            d.path(),
            "a.pptx",
            &[("ppt/slides/slide2.xml", "<a:p><a:t>dois</a:t></a:p>"), ("ppt/slides/slide1.xml", "<a:p><a:t>um</a:t></a:p>")],
        );
        assert_eq!(source(package(&p)), "## Slide 1\n\num\n\n## Slide 2\n\ndois");
        let e = zip(
            d.path(),
            "a.epub",
            &[
                ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"OPS/c.opf\"/></rootfiles></container>"),
                (
                    "OPS/c.opf",
                    "<package><manifest><item id=\"c1\" href=\"um.xhtml\"/></manifest><spine><itemref idref=\"c1\"/></spine></package>",
                ),
                ("OPS/um.xhtml", "<html><body><h1>Capítulo</h1><p>Era uma vez</p></body></html>"),
            ],
        );
        assert_eq!(source(package(&e)).trim(), "# Capítulo\n\nEra uma vez");
        assert!(package(&zip(d.path(), "vazio.docx", &[("outro", "x")])).is_none(), "sem o membro, fica a prévia antiga");
    }

    #[test]
    fn notebook_com_codigo_e_saida() {
        let json = r##"{"cells":[{"cell_type":"markdown","source":["# A"]},
            {"cell_type":"code","source":"print(1)","outputs":[{"text":["1\n"]}]}]}"##;
        assert_eq!(notebook(json).unwrap(), "# A\n\n~~~~~python\nprint(1)\n~~~~~\n\n~~~~~\n1\n~~~~~\n\n");
    }

    #[test]
    fn email_multipart_codificado() {
        let eml = "Subject: =?utf-8?B?T2zDoQ==?=\nFrom: A <a@b.c>\nContent-Type: multipart/alternative; boundary=\"x\"\n\n\
                   --x\nContent-Type: text/html\n\n<p>html</p>\n--x\nContent-Type: text/plain; charset=utf-8\n\
                   Content-Transfer-Encoding: quoted-printable\n\nol=C3=A1\n--x--\n";
        let md = source(text("eml", eml, false));
        assert!(md.contains("**Subject:** Olá") && md.contains("a@b.c"), "{md}");
        assert!(md.ends_with("olá") && !md.contains("html"), "{md}");
    }

    #[test]
    fn legendas_agenda_contatos_e_rtf() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\n<i>Oi</i>\ntudo bem?\n";
        assert_eq!(grid(text("srt", srt, false))[1], ["00:00:01,000", "00:00:02,500", "Oi tudo bem?"]);
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Reunião\\, geral\nDTSTART;TZID=x:20260101T100000\nEND:VEVENT\nEND:VCALENDAR\n";
        assert_eq!(grid(text("ics", ics, false))[1], ["Reunião, geral", "20260101T100000", "", ""]);
        let vcf = "BEGIN:VCARD\nFN:Ana\nTEL;TYPE=CELL:1\nTEL:2\nEND:VCARD\n";
        assert_eq!(grid(text("vcf", vcf, false))[1], ["Ana", "1, 2", "", ""]);
        assert_eq!(rtf(r"{\rtf1{\fonttbl{\f0 Arial;}}\f0 Ol\'e1\par {\b mundo}\u8230?}"), "Olá\n\nmundo…");
        assert!(text("srt", "nada", false).is_none());
    }
}
