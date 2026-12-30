// Port of sabre/xml 4.1.3 (BSD-3-Clause). See NOTICE.
use super::{
    parse::{Node, Part, document},
    *,
};
use std::borrow::Cow;

enum Tree<'a> {
    Root(Box<Node>),
    Child(&'a Node),
}
/// A reader scoped to one validated XML element.
pub struct Reader<'a> {
    tree: Tree<'a>,
    source: Cow<'a, str>,
    context: Arc<Context>,
    stack: Vec<Arc<Context>>,
    active: bool,
}
impl Reader<'static> {
    pub(crate) fn new(data: &[u8], context: Context) -> Result<Self> {
        let (root, source) = document(data, context.limits)?;
        Ok(Self {
            tree: Tree::Root(Box::new(root)),
            source: Cow::Owned(source),
            context: Arc::new(context),
            stack: vec![],
            active: false,
        })
    }
}
impl Reader<'_> {
    fn node(&self) -> &Node {
        match &self.tree {
            Tree::Root(n) => n,
            Tree::Child(n) => n,
        }
    }
    fn child<'b>(&'b self, n: &'b Node) -> Reader<'b> {
        Reader {
            tree: Tree::Child(n),
            source: Cow::Borrowed(&self.source),
            context: self.context.clone(),
            stack: vec![],
            active: false,
        }
    }
    /// Active element map and URI.
    pub fn context(&self) -> &Context {
        &self.context
    }
    /// Change this scope's settings.
    pub fn context_mut(&mut self) -> &mut Context {
        Arc::make_mut(&mut self.context)
    }
    /// Save settings for a local override.
    pub fn push_context(&mut self) {
        self.stack.push(self.context.clone())
    }
    /// Restore the previous settings.
    pub fn pop_context(&mut self) -> Result<()> {
        self.context = self.stack.pop().ok_or(Error::Argument("empty context stack"))?;
        Ok(())
    }
    /// Get the Clark name.
    pub fn get_clark(&self) -> &str {
        &self.node().name
    }
    /// Return attributes in document order without namespace declarations.
    pub fn parse_attributes(&self) -> &[(String, String)] {
        &self.node().attrs
    }
    /// Find an exact or plain mapping, falling back to Element Base.
    pub fn get_deserializer_for_element_name(&self, n: &str) -> Deserializer {
        self.context
            .element_map
            .get(n)
            .or_else(|| self.context.element_map.get(n.strip_prefix("{}")?))
            .cloned()
            .unwrap_or_else(|| Arc::new(|r| r.parse_inner_tree()))
    }
    /// Return the root with its attributes.
    pub fn parse(&mut self) -> Result<Element> {
        self.parse_current_element()
    }
    /// Dispatch a callback once for this element.
    pub fn parse_current_element(&mut self) -> Result<Element> {
        if self.active {
            return Err(Error::Argument("recursive deserializer"));
        }
        self.active = true;
        let value = self.get_deserializer_for_element_name(self.get_clark())(self);
        self.active = false;
        Ok(Element {
            name: self.get_clark().into(),
            attributes: self.node().attrs.clone(),
            value: value?,
        })
    }
    /// Parse only child elements.
    pub fn parse_get_elements(&self) -> Result<Vec<Element>> {
        self.node()
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Child(n) => Some(self.child(n).parse()),
                _ => None,
            })
            .collect()
    }
    /// Parse with a temporary replacement element map.
    pub fn with_map<T>(&mut self, map: ElementMap, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let saved = self.context.clone();
        self.context_mut().element_map = map;
        let v = f(self);
        self.context = saved;
        v
    }
    /// Element Base returns children, text or null.
    pub fn parse_inner_tree(&self) -> Result<Value> {
        let children = self.parse_get_elements()?;
        if !children.is_empty() {
            return Ok(Value::List(children.into_iter().map(Value::from).collect()));
        }
        let mut text = None;
        for p in &self.node().parts {
            if let Part::Text(s, cd) = p
                && (*cd || !s.trim_matches([' ', '\t', '\n', '\r']).is_empty())
            {
                text.get_or_insert_with(String::new).push_str(s)
            }
        }
        Ok(text.map_or(Value::Null, Value::Text))
    }
    /// Read descendant text and CDATA.
    pub fn read_text(&self) -> String {
        fn walk(n: &Node, out: &mut String) {
            for p in &n.parts {
                match p {
                    Part::Child(c) => walk(c, out),
                    Part::Text(s, cd) if *cd || !s.trim_matches([' ', '\t', '\n', '\r']).is_empty() => {
                        out.push_str(s)
                    }
                    _ => {}
                }
            }
        }
        let mut out = String::new();
        walk(self.node(), &mut out);
        out
    }
    /// Preserve intervening text and whitespace.
    pub fn mixed_content(&self) -> Result<Value> {
        self.node()
            .parts
            .iter()
            .map(|p| match p {
                Part::Child(n) => Ok(self.child(n).parse()?.into()),
                Part::Text(s, _) => Ok(Value::Text(s.clone())),
            })
            .collect::<Result<Vec<_>>>()
            .map(Value::List)
    }
    /// Element Elements and the enum helper.
    pub fn enumeration(&self, ns: Option<&str>) -> Value {
        Value::Elements(
            self.node()
                .parts
                .iter()
                .filter_map(|p| match p {
                    Part::Child(n) => Some(short(&n.name, ns).to_owned()),
                    _ => None,
                })
                .collect(),
        )
    }
    /// Element KeyValue. Later occurrences overwrite earlier values.
    pub fn key_value(&self, ns: Option<&str>) -> Result<Value> {
        let mut out: Vec<(String, Value)> = vec![];
        let mut index = HashMap::<String, usize>::new();
        for el in self.parse_get_elements()? {
            let k = short(&el.name, ns);
            if let Some(&i) = index.get(k) {
                out[i].1 = el.value
            } else {
                index.insert(k.into(), out.len());
                out.push((k.into(), el.value))
            }
        }
        Ok(Value::Fields(out))
    }
    /// Return values of children matching a name.
    pub fn repeating_elements(&self, name: &str) -> Result<Value> {
        let name = clark(name);
        Ok(Value::List(
            self.parse_get_elements()?
                .into_iter()
                .filter(|e| e.name == name)
                .map(|e| e.value)
                .collect(),
        ))
    }
    /// Resolve element text against contextUri.
    pub fn uri(&self) -> Result<Value> {
        Ok(Value::Uri(resolve(&self.context.context_uri, &self.read_text())?))
    }
    /// Capture inner markup.
    pub fn xml_fragment(&self) -> Value {
        Value::XmlFragment(crate::fragment::markup(self.node(), &self.source))
    }
    /// Dispatch a function in parameter order, using null for absent arguments.
    pub fn function_caller(
        &self,
        ns: &str,
        params: &[&str],
        f: impl FnOnce(Vec<Value>) -> Result<Value>,
    ) -> Result<Value> {
        if self.node().empty {
            return Ok(Value::Null);
        }
        let index: HashMap<_, _> = params
            .iter()
            .enumerate()
            .map(|(i, n)| (format!("{{{ns}}}{n}"), i))
            .collect();
        let mut args = vec![Value::Null; params.len()];
        for p in &self.node().parts {
            if let Part::Child(n) = p
                && let Some(&i) = index.get(&n.name)
            {
                args[i] = self.child(n).parse()?.value
            }
        }
        f(args)
    }
}
fn short<'a>(name: &'a str, ns: Option<&str>) -> &'a str {
    if let Ok((u, n)) = parse_clark_notation(name)
        && Some(u) == ns
    {
        n
    } else {
        name
    }
}
/// Value-object properties. Lists represent repeated fields.
pub type Properties = HashMap<String, Value>;
impl Service {
    /// Map typed constructors and ordered getters in both directions.
    pub fn map_value_object<T: Send + Sync + 'static>(
        &mut self,
        name: &str,
        fields: &[(&str, bool)],
        build: impl Fn(Properties) -> Result<T> + Send + Sync + 'static,
        values: impl Fn(&T) -> Properties + Send + Sync + 'static,
    ) -> Result<()> {
        let (ns, _) = parse_clark_notation(name)?;
        let ordered: Vec<_> = fields
            .iter()
            .map(|(k, repeated)| (format!("{{{ns}}}{k}"), k.to_string(), *repeated))
            .collect();
        let by_name: HashMap<_, _> = ordered
            .iter()
            .map(|(n, k, many)| (n.clone(), (k.clone(), *many)))
            .collect();
        self.context.roots.insert(TypeId::of::<T>(), name.into());
        self.context.element_map.insert(
            name.into(),
            Arc::new(move |r| {
                let mut props = Properties::new();
                for p in &r.node().parts {
                    if let Part::Child(n) = p
                        && let Some((key, many)) = by_name.get(&n.name)
                    {
                        let value = r.child(n).parse()?.value;
                        if *many {
                            if let Value::List(items) =
                                props.entry(key.clone()).or_insert_with(|| Value::List(vec![]))
                            {
                                items.push(value)
                            }
                        } else {
                            props.insert(key.clone(), value);
                        }
                    }
                }
                Ok(Value::Object(Arc::new(build(props)?)))
            }),
        );
        self.context.register(move |w, v: &T| {
            let mut m = values(v);
            for (n, k, _) in &ordered {
                match m.remove(k) {
                    None | Some(Value::Null) => {}
                    Some(Value::List(items)) => w.repeating_elements(n, items)?,
                    Some(value) => w.write_element(n, value)?,
                }
            }
            Ok(())
        });
        Ok(())
    }
}
