//! Read a namespaced document.
use laravel_rust_xml::{Service, Value};

fn main() -> laravel_rust_xml::Result<()> {
    let service = Service::new();
    let xml = r#"<title xmlns="urn:book">Field notes</title>"#;
    let title = service.expect(&["{urn:book}title"], xml)?;
    assert!(matches!(title, Value::Text(s) if s == "Field notes"));
    Ok(())
}
