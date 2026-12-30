// Port of sabre/xml 4.1.3 (BSD-3-Clause). See NOTICE.
use super::{
    parse::{Node, Part, XML_NS, document, valid},
    *,
};
use std::collections::HashSet;
use std::fmt::Write as _;
#[derive(Default)]
struct Tag {
    name: String,
    pending: Attributes,
    seen: HashSet<String>,
    open: bool,
    child: bool,
}
fn name_ok(s: &str) -> bool {
    let mut count = 0;
    s.split(':').all(|part| {
        count += 1;
        let mut c = part.chars();
        count <= 2
            && c.next().is_some_and(|x| x == '_' || x.is_alphabetic())
            && c.all(|x| x.is_alphanumeric() || matches!(x, '_' | '-' | '.' | '\u{300}'..='\u{36f}'))
    })
}
fn escape(out: &mut String, s: &str, attr: bool) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' if attr => out.push_str("&#10;"),
            '\t' if attr => out.push_str("&#9;"),
            c if attr && !c.is_ascii() => {
                let _ = write!(out, "&#x{:X};", c as u32);
            }
            _ => out.push(c),
        }
    }
}
fn attr(out: &mut String, k: &str, v: &str) {
    out.push(' ');
    out.push_str(k);
    out.push_str("=\"");
    escape(out, v, true);
    out.push('"')
}
fn seal(out: &mut String, t: &mut Tag, empty: bool) {
    if !t.open {
        return;
    }
    for (k, v) in t.pending.iter().rev() {
        attr(out, k, v)
    }
    if empty {
        out.push('/')
    }
    out.push('>');
    t.open = false;
}
/// In-memory XMLWriter with ordered namespace declarations.
#[derive(Default)]
pub struct Writer {
    context: Context,
    stack: Vec<Context>,
    out: String,
    tags: Vec<Tag>,
    known: HashMap<String, String>,
    generated: HashMap<String, String>,
    used: HashSet<String>,
    next: usize,
    started: bool,
    reset: bool,
    level: usize,
    /// One space per nesting level.
    pub indent: bool,
}
impl Writer {
    pub(crate) fn new(context: Context) -> Self {
        let mut w = Self {
            context,
            ..Self::default()
        };
        w.index();
        w
    }
    fn index(&mut self) {
        self.known = self.context.namespace_map.iter().cloned().collect();
        self.used.extend(self.known.values().cloned())
    }
    /// Inspect active mappings.
    pub fn context(&self) -> &Context {
        &self.context
    }
    /// Apply local context overrides.
    pub fn configure(&mut self, f: impl FnOnce(&mut Context)) {
        f(&mut self.context);
        self.index()
    }
    /// Save maps and URI.
    pub fn push_context(&mut self) {
        self.stack.push(self.context.clone())
    }
    /// Restore maps and URI.
    pub fn pop_context(&mut self) -> Result<()> {
        self.context = self.stack.pop().ok_or(Error::Argument("empty context stack"))?;
        self.index();
        Ok(())
    }
    /// Begin a Service-style XML document.
    pub fn start_document(&mut self) {
        self.indent = true;
        self.out.push_str("<?xml version=\"1.0\"?>\n")
    }
    /// Return the output once all elements are closed.
    pub fn finish(self) -> Result<String> {
        if self.tags.is_empty() {
            Ok(self.out)
        } else {
            Err(Error::Argument("unclosed element"))
        }
    }
    fn prefix(&mut self, ns: &str) -> String {
        if let Some(p) = self.generated.get(ns) {
            return p.clone();
        }
        loop {
            self.next += 1;
            let p = format!("x{}", self.next);
            if !self.used.contains(&p) {
                self.generated.insert(ns.into(), p.clone());
                return p;
            }
        }
    }
    /// Open an element, assigning a prefix if required.
    pub fn start_element(&mut self, n: &str) -> Result<()> {
        if self.tags.len() >= self.context.limits.max_depth.min(128) {
            return Err(Error::Limit("depth"));
        }
        let mut t = Tag {
            open: true,
            ..Tag::default()
        };
        let mut reset = false;
        t.name = if n.starts_with('{') {
            let (u, k) = parse_clark_notation(n)?;
            if !u.chars().all(valid) {
                return Err(Error::Argument("namespace"));
            }
            if let Some(p) = self.known.get(u) {
                if p.is_empty() {
                    if self.reset {
                        t.pending.push(("xmlns".into(), u.into()))
                    }
                    k.into()
                } else {
                    format!("{p}:{k}")
                }
            } else if u.is_empty() {
                reset = true;
                self.reset = true;
                k.into()
            } else {
                let p = self.prefix(u);
                t.pending.push((format!("xmlns:{p}"), u.into()));
                format!("{p}:{k}")
            }
        } else {
            n.into()
        };
        if !name_ok(&t.name) {
            return Err(Error::Argument("element name"));
        }
        if let Some(parent) = self.tags.last_mut() {
            if parent.open {
                seal(&mut self.out, parent, false);
                if self.indent {
                    self.out.push('\n')
                }
            }
            parent.child = true
        }
        if self.indent {
            self.out.extend(std::iter::repeat_n(' ', self.tags.len()))
        }
        self.out.push('<');
        self.out.push_str(&t.name);
        self.tags.push(t);
        if !self.started {
            self.started = true;
            for (u, p) in self.context.namespace_map.clone() {
                if !p.is_empty() {
                    self.write_attribute(&format!("xmlns:{p}"), &u)?
                } else if !self.reset {
                    self.write_attribute("xmlns", &u)?
                }
            }
        }
        if reset {
            self.write_attribute("xmlns", "")?
        }
        Ok(())
    }
    /// Write an attribute while the start tag is open.
    pub fn write_attribute(&mut self, n: &str, v: &str) -> Result<()> {
        let mut key = n.to_owned();
        let mut pending = None;
        if n.starts_with('{') {
            let (u, k) = parse_clark_notation(n)?;
            if !u.chars().all(valid) {
                return Err(Error::Argument("namespace"));
            }
            key = if u.is_empty() {
                k.into()
            } else if u == XML_NS {
                format!("xml:{k}")
            } else if let Some(p) = self.known.get(u).filter(|p| !p.is_empty()) {
                format!("{p}:{k}")
            } else {
                let p = self.prefix(u);
                pending = Some((p.clone(), u));
                format!("{p}:{k}")
            }
        }
        let t = self.tags.last_mut().ok_or(Error::Argument("no element"))?;
        if !t.open || !name_ok(&key) || !v.chars().all(valid) || !t.seen.insert(key.clone()) {
            return Err(Error::Argument("attribute"));
        }
        if let Some((p, u)) = pending {
            let decl = format!("xmlns:{p}");
            if !t.name.starts_with(&format!("{p}:")) && t.seen.insert(decl.clone()) {
                t.pending.push((decl, u.into()))
            }
        }
        attr(&mut self.out, &key, v);
        Ok(())
    }
    /// Write attributes in order.
    pub fn write_attributes(&mut self, attrs: &[(String, String)]) -> Result<()> {
        for (k, v) in attrs {
            self.write_attribute(k, v)?
        }
        Ok(())
    }
    /// Close the current element.
    pub fn end_element(&mut self) -> Result<()> {
        let mut t = self.tags.pop().ok_or(Error::Argument("no element"))?;
        if t.open {
            seal(&mut self.out, &mut t, true)
        } else {
            if t.child && self.indent {
                self.out.extend(std::iter::repeat_n(' ', self.tags.len()))
            }
            self.out.push_str("</");
            self.out.push_str(&t.name);
            self.out.push('>')
        }
        if self.indent {
            self.out.push('\n')
        }
        Ok(())
    }
    /// Write an element with arbitrary content.
    pub fn write_element(&mut self, n: &str, v: impl Into<Value>) -> Result<()> {
        self.start_element(n)?;
        self.write(v)?;
        self.end_element()
    }
    /// Write repeated children.
    pub fn repeating_elements(&mut self, n: &str, items: Vec<Value>) -> Result<()> {
        for item in items {
            self.write_element(n, item)?
        }
        Ok(())
    }
    fn text(&mut self, s: &str, cd: bool) -> Result<()> {
        if !s.chars().all(valid) {
            return Err(Error::Argument("XML character"));
        }
        if let Some(t) = self.tags.last_mut() {
            seal(&mut self.out, t, false);
            t.child = false
        }
        if cd {
            self.out.push_str("<![CDATA[");
            self.out.push_str(&s.replace("]]>", "]]]]><![CDATA[>"));
            self.out.push_str("]]>")
        } else {
            escape(&mut self.out, s, false)
        }
        Ok(())
    }
    fn replay(&mut self, n: &Node) -> Result<()> {
        for part in &n.parts {
            match part {
                Part::Child(c) => {
                    self.start_element(&c.name)?;
                    self.write_attributes(&c.attrs)?;
                    self.replay(c)?;
                    self.end_element()?
                }
                Part::Text(s, _) => self.text(s, false)?,
            }
        }
        Ok(())
    }
    /// Dispatch standardSerializer, class callbacks and XmlSerializable.
    pub fn write(&mut self, v: impl Into<Value>) -> Result<()> {
        if self.level >= 128 {
            return Err(Error::Limit("writer recursion"));
        }
        self.level += 1;
        let result = self.serialize(v.into());
        self.level -= 1;
        result
    }
    fn serialize(&mut self, v: Value) -> Result<()> {
        match v {
            Value::Null => {}
            Value::Text(s) => self.text(&s, false)?,
            Value::Cdata(s) => self.text(&s, true)?,
            Value::Uri(s) => self.text(&resolve(&self.context.context_uri, &s)?, false)?,
            Value::XmlFragment(s) => {
                let xml = format!("<xml-fragment xmlns=\"http://sabre.io/ns\">{s}</xml-fragment>");
                let (root, _) = document(xml.as_bytes(), self.context.limits)?;
                self.replay(&root)?
            }
            Value::Element(e) => {
                self.start_element(&e.name)?;
                self.write_attributes(&e.attributes)?;
                self.write(e.value)?;
                self.end_element()?
            }
            Value::Fields(fields) => {
                for (k, v) in fields {
                    self.write_element(&k, v)?
                }
            }
            Value::Elements(names) => {
                for n in names {
                    self.write_element(&n, Value::Null)?
                }
            }
            Value::List(items) => {
                for item in items {
                    self.write(item)?
                }
            }
            Value::Custom(x) => x.xml_serialize(self)?,
            Value::Object(x) => {
                let f = self
                    .context
                    .classes
                    .get(&x.as_ref().type_id())
                    .cloned()
                    .ok_or(Error::Argument("unregistered class"))?;
                f(self, x.as_ref())?
            }
        }
        Ok(())
    }
}
