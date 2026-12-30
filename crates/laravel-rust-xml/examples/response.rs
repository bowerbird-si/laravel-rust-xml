//! Return a namespaced book document.
use laravel_rust_xml::{Element, Service, response};

fn main() -> laravel_rust_xml::Result<()> {
    let mut service = Service::new();
    service
        .context
        .namespace_map
        .push(("urn:book".into(), "b".into()));
    let title = Element::new("{urn:book}title", "Field notes").attribute("lang", "en");
    let result = response(&service, "{urn:book}book", title)?;
    assert_eq!(result.headers()["content-type"], "application/xml; charset=utf-8");
    Ok(())
}
