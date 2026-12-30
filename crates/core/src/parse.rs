// Port of sabre/xml 4.1.3 (BSD-3-Clause). See NOTICE.
use super::*;
use std::collections::HashSet;
use xmlparser::{ElementEnd, Token, Tokenizer};
pub(crate) const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
pub(crate) enum Part {
    Child(Node),
    Text(String, bool),
}
#[derive(Default)]
pub(crate) struct Node {
    pub name: String,
    pub prefix: String,
    pub prefixes: Vec<String>,
    pub declarations: Attributes,
    pub start: usize,
    pub end: usize,
    pub attrs: Attributes,
    pub parts: Vec<Part>,
    pub empty: bool,
    pub inner: std::ops::Range<usize>,
}
struct Frame<'a> {
    node: Node,
    raw: (&'a str, &'a str),
    before: Vec<(&'a str, Option<String>)>,
}
fn bad() -> Error {
    Error::Parse("invalid XML or undeclared prefix".into())
}
fn decode(b: &[u8]) -> Result<String> {
    let b = b.strip_prefix(&[239, 187, 191]).unwrap_or(b);
    for (bom, enc) in [
        ([255, 254], encoding_rs::UTF_16LE),
        ([254, 255], encoding_rs::UTF_16BE),
    ] {
        if let Some(data) = b.strip_prefix(&bom) {
            return enc
                .decode_without_bom_handling_and_without_replacement(data)
                .map(|s| s.into_owned())
                .ok_or_else(bad);
        }
    }
    if b.starts_with(b"<?xml") && b.get(5).is_some_and(u8::is_ascii_whitespace) {
        let end = b.iter().position(|&x| x == b'>').ok_or_else(bad)?;
        let d = std::str::from_utf8(&b[..end]).map_err(|_| bad())?;
        if let Some((_, tail)) = d.split_once("encoding") {
            let name = tail
                .trim_start_matches([' ', '\t', '\n', '\r', '='])
                .split(['\'', '"'])
                .nth(1)
                .ok_or_else(bad)?;
            match name.to_ascii_lowercase().as_str() {
                "iso-8859-1" => return Ok(b.iter().map(|&x| char::from(x)).collect()),
                "windows-1252" => return Ok(encoding_rs::WINDOWS_1252.decode(b).0.into_owned()),
                "utf-8" | "us-ascii" => {}
                _ => return Err(bad()),
            }
        }
    }
    std::str::from_utf8(b).map(str::to_owned).map_err(|_| bad())
}
pub(crate) fn valid(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || c >= ' ' && c != '\u{fffe}' && c != '\u{ffff}'
}
fn unescape(mut s: &str) -> Result<String> {
    let mut out = String::with_capacity(s.len());
    while let Some((pre, tail)) = s.split_once('&') {
        out.push_str(pre);
        let (name, rest) = tail.split_once(';').ok_or_else(bad)?;
        let c = match name {
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "amp" => '&',
            "apos" => '\'',
            _ => {
                let (num, base) = if let Some(n) = name.strip_prefix("#x") {
                    (n, 16)
                } else {
                    (name.strip_prefix('#').ok_or_else(bad)?, 10)
                };
                if num.starts_with('+') {
                    return Err(bad());
                }
                u32::from_str_radix(num, base)
                    .ok()
                    .and_then(char::from_u32)
                    .filter(|c| valid(*c))
                    .ok_or_else(bad)?
            }
        };
        out.push(c);
        s = rest;
    }
    out.push_str(s);
    Ok(out)
}
pub(crate) fn document(b: &[u8], l: Limits) -> Result<(Node, String)> {
    if b.len() > l.max_bytes {
        return Err(Error::Limit("bytes"));
    }
    let data = decode(b)?.replace("\r\n", "\n").replace('\r', "\n");
    let mut ns = HashMap::from([("xml", XML_NS.to_owned()), ("", String::new())]);
    let mut stack: Vec<Frame<'_>> = vec![];
    let mut root = None;
    let mut current = None;
    let mut attrs = vec![];
    let mut remaining = l.max_expanded_bytes;
    for (i, tok) in Tokenizer::from(data.as_str()).enumerate() {
        if i >= l.max_nodes {
            return Err(Error::Limit("tokens"));
        }
        match tok.map_err(|e| Error::Parse(e.to_string()))? {
            Token::Declaration { .. } | Token::Comment { .. } | Token::ProcessingInstruction { .. } => {}
            Token::ElementStart { prefix, local, span } => {
                if span.as_str().starts_with("<:") {
                    return Err(bad());
                }
                if stack.len() >= l.max_depth.min(128) {
                    return Err(Error::Limit("depth"));
                }
                current = Some(((prefix.as_str(), local.as_str()), span.start()));
            }
            Token::Attribute {
                prefix,
                local,
                value,
                span,
            } => {
                if span.as_str().starts_with(':') {
                    return Err(bad());
                }
                if attrs.len() >= l.max_attributes {
                    return Err(Error::Limit("attributes"));
                }
                attrs.push((
                    prefix.as_str(),
                    local.as_str(),
                    unescape(&value.as_str().replace(['\n', '\t'], " "))?,
                ));
            }
            Token::ElementEnd { end, span } => {
                let mut f = if let ElementEnd::Close(p, n) = end {
                    let mut f = stack.pop().ok_or_else(bad)?;
                    if f.raw != (p.as_str(), n.as_str()) || span.as_str().starts_with("</:") {
                        return Err(bad());
                    }
                    f.node.inner.end = span.start();
                    f.node.end = span.end();
                    f
                } else {
                    let (raw, start) = current.take().ok_or_else(bad)?;
                    let mut before = vec![];
                    let mut seen = HashSet::new();
                    for (prefix, local, val) in &attrs {
                        let key = match (*prefix, *local) {
                            ("", "xmlns") => "",
                            ("xmlns", k) => k,
                            _ => continue,
                        };
                        if !seen.insert(key)
                            || key == "xmlns"
                            || (key == "xml") != (val == XML_NS)
                            || val == "http://www.w3.org/2000/xmlns/"
                            || !key.is_empty() && val.is_empty()
                        {
                            return Err(bad());
                        }
                        if !ns.contains_key(key) && ns.len() - 2 >= l.max_namespaces {
                            return Err(Error::Limit("namespaces"));
                        }
                        before.push((key, ns.insert(key, val.clone())));
                    }
                    let mut expand = |p: &str, n: &str| -> Result<String> {
                        let uri = ns.get(p).ok_or_else(bad)?;
                        remaining = remaining
                            .checked_sub(uri.len() + n.len() + 2)
                            .ok_or(Error::Limit("expanded names"))?;
                        Ok(format!("{{{uri}}}{n}"))
                    };
                    let mut node = Node {
                        name: expand(raw.0, raw.1)?,
                        prefix: raw.0.into(),
                        start,
                        end: span.end(),
                        inner: span.end()..span.end(),
                        empty: end == ElementEnd::Empty,
                        ..Node::default()
                    };
                    let mut names = HashSet::new();
                    for (p, n, v) in attrs.drain(..) {
                        if p == "xmlns" || p.is_empty() && n == "xmlns" {
                            node.declarations.push((
                                if p.is_empty() {
                                    String::new()
                                } else {
                                    n.to_string()
                                },
                                v,
                            ));
                            continue;
                        }
                        let key = if p.is_empty() { n.to_owned() } else { expand(p, n)? };
                        if !names.insert(key.clone()) {
                            return Err(bad());
                        }
                        node.prefixes.push(p.to_string());
                        node.attrs.push((key, v))
                    }
                    let f = Frame { node, raw, before };
                    if end == ElementEnd::Open {
                        stack.push(f);
                        continue;
                    }
                    f
                };
                for (p, v) in f.before.drain(..) {
                    if let Some(v) = v {
                        ns.insert(p, v);
                    } else {
                        ns.remove(p);
                    }
                }
                if let Some(parent) = stack.last_mut() {
                    parent.node.parts.push(Part::Child(f.node))
                } else if root.replace(f.node).is_some() {
                    return Err(bad());
                }
            }
            Token::Text { text } => stack
                .last_mut()
                .ok_or_else(bad)?
                .node
                .parts
                .push(Part::Text(unescape(text.as_str())?, false)),
            Token::Cdata { text, .. } => stack
                .last_mut()
                .ok_or_else(bad)?
                .node
                .parts
                .push(Part::Text(text.as_str().into(), true)),
            _ => return Err(Error::Parse("declarations disabled".into())),
        }
    }
    if !stack.is_empty() || current.is_some() {
        return Err(bad());
    }
    Ok((root.ok_or_else(bad)?, data))
}
