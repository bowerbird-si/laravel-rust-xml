//! XML service integration checks.
#![allow(
    clippy::unwrap_used,
    reason = "Malformed fixture data should fail the test immediately"
)]
use base64::Engine;
use laravel_rust_xml_core::*;
use serde_json::{Value as Json, json};
use std::sync::Arc;
fn value(raw: &Json) -> Value {
    match raw {
        Json::Null => Value::Null,
        Json::Bool(b) => (*b).into(),
        Json::String(s) => s.clone().into(),
        Json::Number(n) => n.to_string().into(),
        Json::Array(a) => Value::List(a.iter().map(value).collect()),
        Json::Object(m) if m.contains_key("name") => element(raw["name"].as_str().unwrap(), raw),
        Json::Object(m) => Value::List(
            m.iter()
                .map(|(k, v)| {
                    if v.get("attributes").is_some() {
                        element(k, v)
                    } else {
                        Element::new(k, value(v)).into()
                    }
                })
                .collect(),
        ),
    }
}
fn element(n: &str, v: &Json) -> Value {
    let mut el = Element::new(n, value(&v["value"]));
    if let Some(attrs) = v["attributes"].as_object() {
        for (k, v) in attrs {
            el = el.attribute(k, v.as_str().unwrap())
        }
    }
    el.into()
}
fn normalized(v: Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Text(s) => json!(s),
        Value::List(a) => Json::Array(a.into_iter().map(normalized).collect()),
        Value::Fields(a) => Json::Object(a.into_iter().map(|(k, v)| (k, normalized(v))).collect()),
        Value::Elements(a) => json!(a),
        Value::Element(el) => {
            let attrs = if el.attributes.is_empty() {
                json!([])
            } else {
                Json::Object(el.attributes.into_iter().map(|(k, v)| (k, json!(v))).collect())
            };
            json!({"name":el.name,"attributes":attrs,"value":normalized(el.value)})
        }
        _ => panic!("unexpected oracle value"),
    }
}
fn run(i: &Json) -> Result<Json> {
    let mut s = Service::new();
    let kind = i["kind"].as_str().unwrap_or_default();
    if let Some(n) = i["root"].as_str() {
        if let Some(map) = i["map"].as_object() {
            for (k, v) in map {
                s.context
                    .namespace_map
                    .push((k.clone(), v.as_str().unwrap().into()))
            }
        }
        s.context.context_uri = i["context"].as_str().unwrap_or_default().into();
        let raw = &i["value"];
        let string = || raw.as_str().unwrap().to_owned();
        let v = match kind {
            "enum" => Value::Elements(serde_json::from_value(raw.clone()).unwrap()),
            "cdata" => Value::Cdata(string()),
            "fragment" => Value::XmlFragment(string()),
            "uri" => Value::Uri(string()),
            _ => value(raw),
        };
        return Ok(json!(s.write(n, v)?));
    }
    let kind = kind.to_owned();
    s.context.element_map.insert(
        "r".into(),
        Arc::new(move |r| match kind.as_str() {
            "mixed" => r.mixed_content(),
            "keys" => r.key_value(None),
            "enum" => Ok(r.enumeration(None)),
            "repeat" => r.repeating_elements("a"),
            "text" => Ok(r.read_text().into()),
            _ => r.parse_inner_tree(),
        }),
    );
    let b = if let Some(s) = i["bytes"].as_str() {
        base64::engine::general_purpose::STANDARD.decode(s).unwrap()
    } else {
        i["xml"].as_str().unwrap().as_bytes().to_vec()
    };
    Ok(normalized(s.get_reader(b)?.parse()?.into()))
}
fn check(c: &Json) {
    let got = run(&c["input"]).unwrap_or_else(|_| json!({"error":true}));
    assert_eq!(got, c["out"], "{}", c["input"])
}
#[test]
fn php() {
    let fixture: Json = serde_json::from_str(include_str!("../../../conformance/fixtures/xml.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 22);
    for case in cases {
        check(case)
    }
}
#[test]
fn generated() {
    if let Ok(path) = std::env::var("XML_CORPUS") {
        let data = std::fs::read_to_string(path).unwrap();
        assert_eq!(data.lines().count(), 24000);
        for line in data.lines() {
            check(&serde_json::from_str(line).unwrap())
        }
    }
}
