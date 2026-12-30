//! Read and write XML using Sabre's Clark names and element maps.
//! Port of sabre/xml 4.1.3 (BSD-3-Clause). See NOTICE.
mod fragment;
mod parse;
mod reader;
mod writer;
pub use reader::*;
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    io::Read,
    sync::Arc,
};
pub use writer::*;

/// The pinned upstream version.
pub const UPSTREAM_VERSION: &str = "4.1.3";
/// Parser and serializer errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// XML syntax or namespace failure.
    #[error("XML parse error: {0}")]
    Parse(String),
    /// Configured resource bound.
    #[error("XML limit exceeded: {0}")]
    Limit(&'static str),
    /// Unexpected document root.
    #[error("unexpected root element {0}")]
    Root(String),
    /// Invalid Clark name, callback or writer state.
    #[error("invalid XML argument: {0}")]
    Argument(&'static str),
    /// Error from a caller's stream.
    #[error("read XML: {0}")]
    Io(#[from] std::io::Error),
}
/// Result of a Sabre XML operation.
pub type Result<T> = std::result::Result<T, Error>;
/// Ordered name/value pairs for attributes or namespace URI/prefix mappings.
pub type Attributes = Vec<(String, String)>;
/// XML processing limits. Depth has a hard ceiling of 128.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Source bytes.
    pub max_bytes: usize,
    /// Number of nested elements.
    pub max_depth: usize,
    /// Token count.
    pub max_nodes: usize,
    /// Attributes on one start tag.
    pub max_attributes: usize,
    /// Namespace bindings in scope.
    pub max_namespaces: usize,
    /// Total bytes of expanded names.
    pub max_expanded_bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 8 << 20,
            max_depth: 128,
            max_nodes: 100000,
            max_attributes: 1024,
            max_namespaces: 256,
            max_expanded_bytes: 32 << 20,
        }
    }
}
/// Split a Clark name into its namespace and local part.
pub fn parse_clark_notation(s: &str) -> Result<(&str, &str)> {
    s.strip_prefix('{')
        .and_then(|v| v.split_once('}'))
        .filter(|(_, local)| !local.contains('\n'))
        .ok_or(Error::Argument("expected {namespace}local"))
}
fn clark(n: &str) -> String {
    if n.starts_with('{') {
        n.into()
    } else {
        format!("{{}}{n}")
    }
}
/// An element with ordered attributes and a typed value.
#[derive(Clone)]
pub struct Element {
    /// Clark or plain name.
    pub name: String,
    /// Ordered attributes.
    pub attributes: Attributes,
    /// Deserialized or writable value.
    pub value: Value,
}
impl Element {
    /// Construct an element without attributes.
    pub fn new(name: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            name: name.into(),
            attributes: vec![],
            value: value.into(),
        }
    }
    /// Add an attribute in output order.
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }
}
/// User-defined XmlSerializable content.
pub trait XmlSerializable: Send + Sync {
    /// Write the content into the current element.
    fn xml_serialize(&self, w: &mut Writer) -> Result<()>;
}
impl<F: Fn(&mut Writer) -> Result<()> + Send + Sync> XmlSerializable for F {
    fn xml_serialize(&self, w: &mut Writer) -> Result<()> {
        self(w)
    }
}
/// XML content. Sequences preserve order and repeated keys.
#[derive(Clone, Default)]
#[non_exhaustive]
pub enum Value {
    /// Absent content produces a self-closing tag.
    #[default]
    Null,
    /// Escaped character data.
    Text(String),
    /// One named element.
    Element(Box<Element>),
    /// Ordered values, including mixed content.
    List(Vec<Value>),
    /// KeyValue properties in insertion order.
    Fields(Vec<(String, Value)>),
    /// CDATA with safe terminator splitting.
    Cdata(String),
    /// Element names to serialize as empty tags.
    Elements(Vec<String>),
    /// Relative or absolute URI.
    Uri(String),
    /// Inner XML, validated before replay.
    XmlFragment(String),
    /// XmlSerializable or a writer closure.
    Custom(Arc<dyn XmlSerializable>),
    /// Application object with a registered class serializer.
    Object(Arc<dyn Any + Send + Sync>),
}
impl From<Element> for Value {
    fn from(v: Element) -> Self {
        Self::Element(Box::new(v))
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Self {
        Self::List(v)
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Self::Text(v.into())
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::from(if v { "1" } else { "" })
    }
}
macro_rules! numbers{($($ty:ty),*)=>{$(impl From<$ty> for Value{fn from(v:$ty)->Self{Self::Text(v.to_string())}})*}}
numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
/// Deserialization callback selected by element name.
pub type Deserializer = Arc<dyn Fn(&mut Reader<'_>) -> Result<Value> + Send + Sync>;
/// Exact Clark names take precedence over plain names.
pub type ElementMap = HashMap<String, Deserializer>;
type Class = Arc<dyn Fn(&mut Writer, &dyn Any) -> Result<()> + Send + Sync>;
/// Settings copied onto readers and writers.
#[derive(Clone, Default)]
pub struct Context {
    /// URI used to resolve references.
    pub context_uri: String,
    /// Namespace URI and prefix pairs, in declaration order.
    pub namespace_map: Attributes,
    /// Reader callbacks.
    pub element_map: ElementMap,
    /// Resource bounds.
    pub limits: Limits,
    classes: HashMap<TypeId, Class>,
    roots: HashMap<TypeId, String>,
}
impl Context {
    /// Register a type-specific classMap entry.
    pub fn register<T: Any>(&mut self, f: impl Fn(&mut Writer, &T) -> Result<()> + Send + Sync + 'static) {
        self.classes.insert(
            TypeId::of::<T>(),
            Arc::new(move |w, v| f(w, v.downcast_ref().ok_or(Error::Argument("class mismatch"))?)),
        );
    }
}
/// High-level XML service. Each document starts with a fresh context.
#[derive(Clone, Default)]
pub struct Service {
    /// Reader and writer settings.
    pub context: Context,
}
impl Service {
    /// Create a service with default limits.
    pub fn new() -> Self {
        Self::default()
    }
    /// Parse bytes or a UTF-8 string and return the root value.
    pub fn parse(&self, input: impl AsRef<[u8]>) -> Result<Value> {
        Ok(self.get_reader(input)?.parse()?.value)
    }
    /// Read a bounded byte stream.
    pub fn parse_stream(&self, input: impl Read) -> Result<Value> {
        let mut b = vec![];
        input
            .take((self.context.limits.max_bytes as u64).saturating_add(1))
            .read_to_end(&mut b)?;
        self.parse(b)
    }
    /// Parse a document and check its root against one or more names.
    pub fn expect(&self, names: &[&str], input: impl AsRef<[u8]>) -> Result<Value> {
        let el = self.get_reader(input)?.parse()?;
        if names.iter().any(|n| clark(n) == el.name) {
            Ok(el.value)
        } else {
            Err(Error::Root(el.name))
        }
    }
    /// Validate an entire document before calling application code.
    pub fn get_reader(&self, input: impl AsRef<[u8]>) -> Result<Reader<'static>> {
        Reader::new(input.as_ref(), self.context.clone())
    }
    /// Create a compact writer without the XML declaration.
    pub fn get_writer(&self) -> Writer {
        Writer::new(self.context.clone())
    }
    /// Write an indented XML 1.0 document.
    pub fn write(&self, root: &str, value: impl Into<Value>) -> Result<String> {
        let mut w = self.get_writer();
        w.start_document();
        w.write_element(root, value)?;
        w.finish()
    }
    /// Write a mapped object using its registered root.
    pub fn write_value_object<T: Send + Sync + 'static>(&self, value: T) -> Result<String> {
        let root = self
            .context
            .roots
            .get(&TypeId::of::<T>())
            .ok_or(Error::Argument("register the value object first"))?;
        self.write(root, Value::Object(Arc::new(value)))
    }
}
fn resolve(base: &str, value: &str) -> Result<String> {
    if let Ok(u) = url::Url::parse(value) {
        return Ok(u.to_string());
    }
    let b = if base.is_empty() {
        "https://example.invalid/"
    } else {
        base
    };
    let u = url::Url::parse(b)
        .and_then(|u| u.join(value))
        .map_err(|_| Error::Argument("invalid URI"))?;
    Ok(if base.is_empty() {
        u.as_str()
            .trim_start_matches("https://example.invalid")
            .to_owned()
    } else {
        u.to_string()
    })
}

impl From<f32> for Value {
    fn from(n: f32) -> Self {
        Self::from(f64::from(n))
    }
}
impl From<f64> for Value {
    fn from(n: f64) -> Self {
        if !n.is_finite() {
            return Self::Text(n.to_string().to_ascii_uppercase());
        }
        let scientific = format!("{n:.13e}");
        let Some((mantissa, exponent)) = scientific.split_once('e') else {
            return Self::Text(scientific);
        };
        let exp = exponent.parse::<i32>().unwrap_or_default();
        let m = mantissa.trim_end_matches('0').trim_end_matches('.');
        if !(-4..14).contains(&exp) {
            let decimal = if m.contains('.') { "" } else { ".0" };
            return Self::Text(format!("{m}{decimal}E{exp:+}"));
        }
        let s = format!("{n:.precision$}", precision = (13 - exp) as usize);
        Self::Text(if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            s
        })
    }
}
