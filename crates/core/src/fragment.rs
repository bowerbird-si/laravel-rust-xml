// Port of sabre/xml 4.1.3 (BSD-3-Clause). See NOTICE.
use super::{
    parse::{Node, Part},
    *,
};
fn inherited(root: &Node) -> Attributes {
    fn walk<'a>(n: &'a Node, scope: &mut HashMap<&'a str, usize>, extra: &mut Attributes) {
        for (p, _) in &n.declarations {
            *scope.entry(p).or_default() += 1
        }
        let mut bind = |p: &'a str, name: &str| {
            if scope.get(p).copied().unwrap_or_default() == 0
                && let Ok((ns, _)) = parse_clark_notation(name)
                && !ns.is_empty()
            {
                extra.push((p.to_owned(), ns.to_owned()));
                scope.insert(p, 1);
            }
        };
        bind(&n.prefix, &n.name);
        for (p, (k, _)) in n.prefixes.iter().zip(&n.attrs) {
            if !p.is_empty() {
                bind(p, k)
            }
        }
        for part in &n.parts {
            if let Part::Child(c) = part {
                walk(c, scope, extra)
            }
        }
        for (p, _) in &n.declarations {
            if let Some(count) = scope.get_mut(p.as_str()) {
                *count -= 1
            }
        }
    }
    let mut extra = vec![];
    walk(root, &mut HashMap::from([("xml", 1)]), &mut extra);
    extra
}
fn qname(prefix: &str, name: &str) -> String {
    let local = parse_clark_notation(name).map_or(name, |(_, k)| k);
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}
fn attr(b: &mut String, k: &str, v: &str) {
    b.push(' ');
    b.push_str(k);
    b.push_str("=\"");
    for c in v.chars() {
        match c {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            '"' => b.push_str("&quot;"),
            '\t' => b.push_str("&#9;"),
            '\n' => b.push_str("&#10;"),
            '\r' => b.push_str("&#13;"),
            _ => b.push(c),
        }
    }
    b.push('"')
}
pub(crate) fn markup(n: &Node, source: &str) -> String {
    let mut b = String::new();
    let mut last = n.inner.start;
    for part in &n.parts {
        let Part::Child(c) = part else { continue };
        b.push_str(&source[last..c.start]);
        let name = qname(&c.prefix, &c.name);
        b.push('<');
        b.push_str(&name);
        for (p, u) in c.declarations.iter().chain(inherited(c).iter()) {
            let k = if p.is_empty() {
                "xmlns".into()
            } else {
                format!("xmlns:{p}")
            };
            attr(&mut b, &k, u)
        }
        for (p, (k, v)) in c.prefixes.iter().zip(&c.attrs) {
            attr(&mut b, &qname(p, k), v)
        }
        if c.inner.is_empty() {
            b.push_str("/>")
        } else {
            b.push('>');
            b.push_str(&source[c.inner.clone()]);
            b.push_str("</");
            b.push_str(&name);
            b.push('>')
        }
        last = c.end;
    }
    b.push_str(&source[last..n.inner.end]);
    b
}
