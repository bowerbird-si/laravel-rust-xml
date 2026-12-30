# Getting started

Use Rust 1.99 or later and Laravel for Rust 0.7 for the route helper.

```sh
cargo add laravel-rust-xml
```

The document uses a default namespace. The expected root uses its URI in braces.

```rust
//! Read a namespaced document.
use laravel_rust_xml::{Service, Value};

fn main() -> laravel_rust_xml::Result<()> {
    let service = Service::new();
    let xml = r#"<title xmlns="urn:book">Field notes</title>"#;
    let title = service.expect(&["{urn:book}title"], xml)?;
    assert!(matches!(title, Value::Text(s) if s == "Field notes"));
    Ok(())
}
```

Call `laravel_rust_xml::response` in a route with the service, root name and value. No provider registration is needed.

## Next

[Write a response](cookbook.md) or [compare the PHP API](migrating-from-php.md).
