//! XML service integration checks.
use laravel_rust_xml_core::*;
use std::sync::Arc;
#[test]
fn limits() {
    for (l, x) in [
        (
            Limits {
                max_bytes: 3,
                ..Limits::default()
            },
            "<r/>",
        ),
        (
            Limits {
                max_depth: 1,
                ..Limits::default()
            },
            "<r><a/></r>",
        ),
        (
            Limits {
                max_nodes: 1,
                ..Limits::default()
            },
            "<r/>",
        ),
        (
            Limits {
                max_attributes: 1,
                ..Limits::default()
            },
            "<r a='1' b='2'/>",
        ),
        (
            Limits {
                max_namespaces: 1,
                ..Limits::default()
            },
            "<r xmlns:x='urn:x' xmlns:y='urn:y'/>",
        ),
        (
            Limits {
                max_expanded_bytes: 2,
                ..Limits::default()
            },
            "<r/>",
        ),
    ] {
        let mut s = Service::new();
        s.context.limits = l;
        assert!(matches!(s.parse(x), Err(Error::Limit(_))))
    }
    let mut s = Service::new();
    s.context.limits.max_bytes = usize::MAX;
    assert!(s.parse_stream("<r/>".as_bytes()).is_ok());
    for x in [
        "",
        "<!DOCTYPE r SYSTEM 'file:///nonexistent'><r/>",
        "<!DOCTYPE r [<!ENTITY x 'test'>]><r>&x;</r>",
        "<a>&x;</a>",
        "<r/><r/>",
        "<a xmlns:x='urn:y' xmlns:y='urn:y' x:a='1' y:a='2'/>",
        "<a>\0</a>",
    ] {
        assert!(s.parse(x).is_err(), "{x}")
    }
    let deep = "<a>".repeat(128) + &"</a>".repeat(128);
    assert!(s.parse(deep).is_ok())
}
#[test]
fn sizes() {
    use std::fmt::Write;
    for n in [50, 100, 200] {
        let mut xml = String::from("<r");
        for i in 0..n {
            write!(xml, " xmlns:n{i}='urn:{i}' n{i}:a='v'").unwrap()
        }
        xml.push_str("/>");
        let start = std::time::Instant::now();
        for _ in 0..100 {
            assert!(Service::new().parse(&xml).is_ok())
        }
        eprintln!("{n} {:?}", start.elapsed());
        assert!(start.elapsed().as_secs() < 10)
    }
}
#[test]
fn context() -> Result<()> {
    let mut s = Service::new();
    s.context.context_uri = "https://example.org/a/".into();
    let mut r = s.get_reader("<r><a>../b</a></r>")?;
    r.push_context();
    r.context_mut().context_uri.clear();
    r.pop_context()?;
    assert_eq!(r.get_clark(), "{}r");
    let mut m = ElementMap::new();
    m.insert("a".into(), Arc::new(|r| r.uri()));
    let els = r.with_map(m, |r| r.parse_get_elements())?;
    assert!(matches!(&els[0].value,Value::Uri(u) if u=="https://example.org/b"));
    s.context.element_map.insert(
        "r".into(),
        Arc::new(|r| r.function_caller("", &["a"], |mut v| Ok(v.remove(0)))),
    );
    assert!(matches!(s.parse("<r><a>value</a></r>")?,Value::Text(t) if t=="value"));
    assert!(matches!(s.expect(&["other"], "<r/>"), Err(Error::Root(_))));
    Ok(())
}
#[test]
fn objects() -> Result<()> {
    struct Record(Properties);
    let mut s = Service::new();
    s.context.namespace_map.push(("urn:x".into(), "p".into()));
    s.map_value_object("{urn:x}r", &[("v", true)], |m| Ok(Record(m)), |r| r.0.clone())?;
    let Value::Object(x) = s.expect(&["a", "{urn:x}r"], "<r xmlns='urn:x'><v>a</v><v>b</v><skip/></r>")?
    else {
        panic!()
    };
    let record = x.downcast_ref::<Record>().unwrap();
    assert_eq!(
        s.write_value_object(Record(record.0.clone()))?,
        "<?xml version=\"1.0\"?>\n<p:r xmlns:p=\"urn:x\">\n <p:v>a</p:v>\n <p:v>b</p:v>\n</p:r>\n"
    );
    Ok(())
}
#[test]
fn writer() -> Result<()> {
    let mut w = Service::new().get_writer();
    w.write(Value::Custom(Arc::new(|w: &mut Writer| {
        w.write(Element::new("a", "é").attribute("z", "é").attribute("a", "1"))
    })))?;
    assert_eq!(w.finish()?, r#"<a z="&#xE9;" a="1">é</a>"#);
    Ok(())
}
#[test]
fn fragment() -> Result<()> {
    let s = Service::new();
    let r = s.get_reader(r#"<r xmlns="urn:x" xmlns:p="urn:y">a<p:b><c/></p:b><d id='v'/></r>"#)?;
    assert!(
        matches!(r.xml_fragment(),Value::XmlFragment(v) if v==r#"a<p:b xmlns:p="urn:y" xmlns="urn:x"><c/></p:b><d xmlns="urn:x" id="v"/>"#)
    );
    Ok(())
}
#[test]
fn scalars() -> Result<()> {
    let xml = Service::new().write(
        "r",
        vec![
            Value::from(1e-5),
            "/".into(),
            Value::from(1e14),
            "/".into(),
            Value::from(1.234567890123456),
        ],
    )?;
    assert!(xml.contains("1.0E-5/1.0E+14/1.2345678901235"));
    Ok(())
}
#[test]
fn whitespace() -> Result<()> {
    let r = Service::new().get_reader("<r x='a\nb\t&#9;c'/>")?;
    assert_eq!(r.parse_attributes()[0].1, "a b \tc");
    Ok(())
}
#[test]
fn typed_callbacks() -> Result<()> {
    struct Note(String);
    let mut s = Service::new();
    s.context.element_map.insert(
        "r".into(),
        Arc::new(|r| Ok(Value::Object(Arc::new(Note(r.read_text()))))),
    );
    s.context
        .register(|w, v: &Note| w.write_element("a", v.0.as_str()));
    let value = s.parse("<r>text</r>")?;
    assert_eq!(
        s.write("r", value)?,
        "<?xml version=\"1.0\"?>\n<r>\n <a>text</a>\n</r>\n"
    );
    Ok(())
}

#[test]
fn deep_round_trip() -> Result<()> {
    let data = format!("<a xmlns=\"\">{}x{}", "<a>".repeat(127), "</a>".repeat(128));
    let root = Service::new().get_reader(&data)?.parse()?;
    let mut service = Service::new();
    service.context.namespace_map = vec![(String::new(), String::new())];
    let mut w = service.get_writer();
    w.write(root)?;
    assert_eq!(w.finish()?, data);
    Ok(())
}

#[test]
fn malformed_tags() -> Result<()> {
    let s = Service::new();
    for x in [
        "<a b=''c=''/>",
        "<:a/>",
        "<a :b=''/>",
        "<a></:a>",
        "<?xml vers='1.0'?><a/>",
        "<?xml version='1.0' encoding=''?><a/>",
    ] {
        assert!(matches!(s.parse(x), Err(Error::Parse(_))), "{x}");
    }
    s.parse("<?xml version = \"1.0\" encoding='UTF-8' standalone='yes' ?><a/>")?;
    s.parse(b"<?xml version='1.0'\tencoding='iso-8859-1'?><a>\xe9</a>")?;
    s.parse("<a b='>'\nc=''/>")?;
    Ok(())
}
