//! Leitor tolerante de HTML e XML (abre, fecha, texto) e a conversão de HTML para Markdown. Basta para mostrar
//! o conteúdo de um documento; não é um parser de navegador.

pub enum Token<'a> {
    /// Nome em minúsculas e o miolo da tag (atributos).
    Open {
        name: String,
        attrs: &'a str,
        empty: bool,
    },
    Close(String),
    Text(&'a str),
}

pub struct Tokens<'a> {
    rest: &'a str,
}

pub fn tokens(source: &str) -> Tokens<'_> {
    Tokens { rest: source }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            if let Some(body) = self.rest.strip_prefix("<!--") {
                self.rest = body.split_once("-->").map_or("", |(_, r)| r);
                continue;
            }
            if let Some(body) = self.rest.strip_prefix("<![CDATA[") {
                let (text, rest) = body.split_once("]]>").unwrap_or((body, ""));
                self.rest = rest;
                return Some(Token::Text(text));
            }
            let tag = self.rest.strip_prefix('<').filter(|r| r.starts_with(|c: char| c.is_alphabetic() || "/!?".contains(c)));
            let Some(body) = tag else {
                // texto até a próxima tag; um "<" solto faz parte dele
                let end = self.rest.char_indices().skip(1).find(|&(_, c)| c == '<').map_or(self.rest.len(), |(i, _)| i);
                let (text, rest) = self.rest.split_at(end);
                self.rest = rest;
                return Some(Token::Text(text));
            };
            // o ">" que fecha a tag é o primeiro fora de aspas
            let mut quote = None;
            let end = body.char_indices().find_map(|(i, c)| match (quote, c) {
                (None, '>') => Some(i),
                (None, '"' | '\'') => {
                    quote = Some(c);
                    None
                }
                (Some(q), c) if c == q => {
                    quote = None;
                    None
                }
                _ => None,
            })?;
            let inner = &body[..end];
            self.rest = &body[end + 1..];
            if inner.starts_with(['!', '?']) {
                continue;
            }
            if let Some(name) = inner.strip_prefix('/') {
                return Some(Token::Close(name.trim().to_ascii_lowercase()));
            }
            let (inner, empty) = inner.strip_suffix('/').map_or((inner, false), |i| (i, true));
            let (name, attrs) = inner.split_once(|c: char| c.is_whitespace()).unwrap_or((inner, ""));
            return Some(Token::Open { name: name.to_ascii_lowercase(), attrs, empty });
        }
    }
}

/// Valor do atributo `key` dentro do miolo de uma tag.
pub fn attr(attrs: &str, key: &str) -> Option<String> {
    let mut rest = attrs;
    while let Some((name, after)) = rest.split_once('=') {
        let after = after.trim_start();
        let quote = after.chars().next()?;
        let (value, tail) = match quote {
            '"' | '\'' => after[1..].split_once(quote)?,
            _ => after.split_once(char::is_whitespace).unwrap_or((after, "")),
        };
        if name.split_whitespace().last().is_some_and(|n| n.eq_ignore_ascii_case(key)) {
            return Some(unescape(value));
        }
        rest = tail;
    }
    None
}

/// Entidades numéricas e as nomeadas mais comuns.
pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once('&') {
        out.push_str(head);
        let entity = tail.split_once(';').filter(|(name, _)| name.len() <= 8);
        let decoded = entity.and_then(|(name, after)| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "copy" => '©',
                "mdash" => '—',
                "ndash" => '–',
                "hellip" => '…',
                _ => {
                    let code = name.strip_prefix('#')?;
                    let n = match code.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => code.parse().ok()?,
                    };
                    char::from_u32(n)?
                }
            };
            Some((c, after))
        });
        match decoded {
            Some((c, after)) => {
                out.push(c);
                rest = after;
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Texto de um documento como Markdown literal: nada dele vira marcação.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.chars().enumerate() {
        // "#", "-", "+" e ">" só marcam no começo da linha
        if "\\`*_[]<|~".contains(c) || (i == 0 && "#>-+=".contains(c)) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Montagem do Markdown: blocos separados por linha em branco e marcas inline sem espaços nas bordas.
#[derive(Default)]
pub struct Writer {
    pub out: String,
    marks: Vec<usize>,
}

impl Writer {
    pub fn block(&mut self) {
        let end = self.out.trim_end_matches([' ', '\n']).len();
        self.out.truncate(end);
        if !self.out.is_empty() {
            self.out.push_str("\n\n");
        }
    }

    pub fn line(&mut self) {
        // a linha em branco de um bloco fica
        if self.out.ends_with("\n\n") {
            return;
        }
        let end = self.out.trim_end_matches([' ', '\n']).len();
        self.out.truncate(end);
        if !self.out.is_empty() {
            self.out.push('\n');
        }
    }

    pub fn text(&mut self, text: &str) {
        let space = |c: char| c.is_whitespace();
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.starts_with(space) && !self.out.is_empty() && !self.out.ends_with(space) {
            self.out.push(' ');
        }
        if words.is_empty() {
            return;
        }
        let start = self.out.is_empty() || self.out.ends_with('\n');
        let escaped = escape(&words);
        self.out.push_str(if start || !escaped.starts_with('\\') { &escaped } else { escaped.strip_prefix('\\').unwrap_or(&escaped) });
        if text.ends_with(space) {
            self.out.push(' ');
        }
    }

    pub fn open(&mut self) {
        self.marks.push(self.out.len());
    }

    /// Envolve o que veio desde o `open` com `before` e `after`.
    pub fn close(&mut self, before: &str, after: &str) {
        let Some(at) = self.marks.pop().filter(|&at| at <= self.out.len() && self.out.is_char_boundary(at)) else { return };
        let inner = self.out.split_off(at);
        let body = inner.trim();
        if body.is_empty() {
            self.out.push_str(&inner);
            return;
        }
        if inner.starts_with(char::is_whitespace) {
            self.out.push(' ');
        }
        self.out.push_str(before);
        self.out.push_str(body);
        self.out.push_str(after);
        if inner.ends_with(char::is_whitespace) {
            self.out.push(' ');
        }
    }
}

fn heading_level(name: &str) -> Option<usize> {
    name.strip_prefix('h')?.parse().ok().filter(|n| (1..=6).contains(n))
}

/// O conteúdo legível de uma página, como Markdown. Scripts, estilos e o `head` ficam de fora.
pub fn html_to_markdown(html: &str) -> String {
    let mut w = Writer::default();
    let (mut hidden, mut pre) = (0usize, false);
    // `Some(n)` é lista numerada no item n
    let mut lists: Vec<Option<u32>> = Vec::new();
    let mut links: Vec<String> = Vec::new();
    for token in tokens(html) {
        match token {
            Token::Open { name, attrs, empty } => {
                if matches!(name.as_str(), "script" | "style" | "head" | "svg" | "template") {
                    hidden += usize::from(!empty);
                    continue;
                }
                if hidden > 0 {
                    continue;
                }
                if let Some(level) = heading_level(&name) {
                    w.block();
                    w.out.push_str(&"#".repeat(level));
                    w.out.push(' ');
                    continue;
                }
                match name.as_str() {
                    "p" | "div" | "section" | "article" | "table" | "header" | "footer" | "nav" | "blockquote" => w.block(),
                    "br" => w.line(),
                    "hr" => {
                        w.block();
                        w.out.push_str("---");
                        w.block();
                    }
                    "ul" | "ol" => {
                        if lists.is_empty() {
                            w.block();
                        }
                        lists.push((name == "ol").then_some(0));
                    }
                    "li" => {
                        w.line();
                        w.out.push_str(&"   ".repeat(lists.len().saturating_sub(1)));
                        match lists.last_mut() {
                            Some(Some(n)) => {
                                *n += 1;
                                w.out.push_str(&format!("{n}. "));
                            }
                            _ => w.out.push_str("- "),
                        }
                    }
                    "tr" => w.line(),
                    "td" | "th" => {
                        if !w.out.ends_with('\n') && !w.out.is_empty() {
                            w.out.push_str(" · ");
                        }
                    }
                    "pre" => {
                        w.block();
                        w.out.push_str("```\n");
                        pre = true;
                    }
                    "img" => {
                        if let Some(alt) = attr(attrs, "alt").filter(|a| !a.trim().is_empty()) {
                            w.text(&format!(" ({alt}) "));
                        }
                    }
                    "b" | "strong" | "i" | "em" | "code" if !pre && !empty => w.open(),
                    "a" if !pre && !empty => {
                        links.push(attr(attrs, "href").unwrap_or_default());
                        w.open();
                    }
                    _ => {}
                }
            }
            Token::Close(name) => {
                if matches!(name.as_str(), "script" | "style" | "head" | "svg" | "template") {
                    hidden = hidden.saturating_sub(1);
                    continue;
                }
                if hidden > 0 {
                    continue;
                }
                match name.as_str() {
                    "pre" if pre => {
                        pre = false;
                        w.line();
                        w.out.push_str("```");
                        w.block();
                    }
                    "b" | "strong" if !pre => w.close("**", "**"),
                    "i" | "em" if !pre => w.close("*", "*"),
                    "code" if !pre => w.close("`", "`"),
                    "a" if !pre => match links.pop() {
                        Some(url) if url.starts_with("http") && !url.contains([' ', ')', '(']) => w.close("[", &format!("]({url})")),
                        _ => w.close("", ""),
                    },
                    "ul" | "ol" => {
                        lists.pop();
                        if lists.is_empty() {
                            w.block();
                        }
                    }
                    "p" | "div" | "blockquote" | "table" => w.block(),
                    _ if heading_level(&name).is_some() => w.block(),
                    _ => {}
                }
            }
            Token::Text(_) if hidden > 0 => {}
            Token::Text(t) if pre => w.out.push_str(&unescape(t)),
            Token::Text(t) => w.text(&unescape(t)),
        }
    }
    if pre {
        w.out.push_str("\n```");
    }
    w.out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_vira_markdown() {
        let md = html_to_markdown(
            "<html><head><title>x</title><style>a{}</style></head><body><h2>Olá &amp; tchau</h2>\
             <p>um <b>negrito </b>e <a href=\"https://a.dev\">link</a><br>fim</p><ul><li>a</li><li>b</li></ul>\
             <pre>if a < b {}</pre><script>alert(1)</script></body></html>",
        );
        assert_eq!(md, "## Olá & tchau\n\num **negrito** e [link](https://a.dev)\nfim\n\n- a\n- b\n\n```\nif a < b {}\n```");
    }

    #[test]
    fn links_que_nao_sao_de_rede_perdem_o_endereco() {
        assert_eq!(html_to_markdown("<a href='file:///etc/passwd'>x</a> <a href='javascript:a()'>y</a>"), "x y");
    }

    #[test]
    fn atributos_e_entidades() {
        assert_eq!(attr(r#"w:val="Heading1" r:id='a&amp;b'"#, "r:id").as_deref(), Some("a&b"));
        assert_eq!(attr(r#"w:val="Heading1""#, "w:val").as_deref(), Some("Heading1"));
        assert_eq!(unescape("&#65;&#x42; & &zzz;"), "AB & &zzz;");
        assert_eq!(escape("# a*b"), "\\# a\\*b");
    }
}
