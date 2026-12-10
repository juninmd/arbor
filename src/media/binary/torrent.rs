//! Torrents: nome, tamanho e a lista de arquivos (bencode).

use super::read_whole;
use crate::media::Preview;
use arbor_core::human_size;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

enum Value<'a> {
    Int(i64),
    Bytes(&'a [u8]),
    List(Vec<Value<'a>>),
    Dict(BTreeMap<&'a [u8], Value<'a>>),
}

impl<'a> Value<'a> {
    fn get(&self, key: &str) -> Option<&Value<'a>> {
        match self {
            Value::Dict(d) => d.get(key.as_bytes()),
            _ => None,
        }
    }

    fn text(&self) -> Option<String> {
        match self {
            Value::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
            _ => None,
        }
    }

    fn int(&self) -> u64 {
        match self {
            Value::Int(n) => u64::try_from(*n).unwrap_or(0),
            _ => 0,
        }
    }
}

fn parse<'a>(data: &'a [u8], at: &mut usize, depth: u8) -> Option<Value<'a>> {
    if depth > 24 {
        return None;
    }
    match *data.get(*at)? {
        b'i' => {
            let end = *at + 1 + data.get(*at + 1..)?.iter().position(|&b| b == b'e')?;
            let n = std::str::from_utf8(&data[*at + 1..end]).ok()?.parse().ok()?;
            *at = end + 1;
            Some(Value::Int(n))
        }
        b'l' => {
            *at += 1;
            let mut list = Vec::new();
            while *data.get(*at)? != b'e' {
                list.push(parse(data, at, depth + 1)?);
            }
            *at += 1;
            Some(Value::List(list))
        }
        b'd' => {
            *at += 1;
            let mut dict = BTreeMap::new();
            while *data.get(*at)? != b'e' {
                let Value::Bytes(key) = parse(data, at, depth + 1)? else { return None };
                dict.insert(key, parse(data, at, depth + 1)?);
            }
            *at += 1;
            Some(Value::Dict(dict))
        }
        b'0'..=b'9' => {
            let colon = *at + data.get(*at..)?.iter().position(|&b| b == b':')?;
            let len: usize = std::str::from_utf8(&data[*at..colon]).ok()?.parse().ok()?;
            let end = (colon + 1).checked_add(len)?;
            let bytes = data.get(colon + 1..end)?;
            *at = end;
            Some(Value::Bytes(bytes))
        }
        _ => None,
    }
}

fn describe(data: &[u8]) -> Option<String> {
    let root = parse(data, &mut 0, 0)?;
    let info = root.get("info")?;
    let files: Vec<(String, u64)> = match info.get("files") {
        Some(Value::List(list)) => list
            .iter()
            .filter_map(|f| {
                let Value::List(parts) = f.get("path")? else { return None };
                Some((parts.iter().filter_map(Value::text).collect::<Vec<_>>().join("/"), f.get("length")?.int()))
            })
            .collect(),
        _ => vec![(info.get("name")?.text()?, info.get("length").map_or(0, Value::int))],
    };
    let total = files.iter().fold(0u64, |t, f| t.saturating_add(f.1));
    let mut out = format!("{}\n{} · {}\n", info.get("name")?.text()?, arbor_core::human_count(files.len()), human_size(total));
    let extras = [
        (crate::i18n::tr("Rastreador"), "announce"),
        (crate::i18n::tr("Comentário"), "comment"),
        (crate::i18n::tr("Criado com"), "created by"),
    ];
    for (label, key) in extras {
        if let Some(v) = root.get(key).and_then(Value::text) {
            let _ = writeln!(out, "{label}: {v}");
        }
    }
    out.push('\n');
    let limit = crate::prefs::number("preview_list_limit");
    for (name, size) in files.iter().take(limit) {
        let _ = writeln!(out, "{:>10}  {name}", human_size(*size));
    }
    if files.len() > limit {
        let _ = writeln!(out, "… +{}", files.len() - limit);
    }
    Some(out)
}

pub fn preview(path: &Path) -> Option<Preview> {
    let content = describe(&read_whole(path, 8 * 1024 * 1024)?)?;
    Some(Preview::Text { content, truncated: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_os_arquivos() {
        let t = b"d8:announce11:http://x/an4:infod5:filesld6:lengthi5e4:pathl1:a5:b.txteee4:name5:pastaee";
        let out = describe(t).unwrap();
        assert!(out.starts_with("pasta\n1 · 5 B"), "{out}");
        assert!(out.contains("a/b.txt") && out.contains("http://x/an"), "{out}");
        assert!(describe(&b"l".repeat(10_000)).is_none(), "aninhamento forjado");
        assert!(describe(b"d4:infod4:name99999999999:x").is_none(), "tamanho mentiroso");
    }
}
