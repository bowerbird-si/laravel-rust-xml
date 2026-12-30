# Recipes

## Return a namespaced response

Use a namespace map when a consumer expects a stable prefix. This example writes a book title with an attribute. The response helper renders the document before returning HTTP 200.

```rust
//! Return a namespaced book document.
use laravel_rust_xml::{Element, Service, response};

fn main() -> laravel_rust_xml::Result<()> {
    let mut service = Service::new();
    service.context.namespace_map.push(("urn:book".into(), "b".into()));
    let title = Element::new("{urn:book}title", "Field notes").attribute("lang", "en");
    let result = response(&service, "{urn:book}book", title)?;
    assert_eq!(result.headers()["content-type"], "application/xml; charset=utf-8");
    Ok(())
}
```

## Read mixed content

For a paragraph like `<p>Hello <b>world</b>!</p>`, the default mapping returns the child element alone. Register `mixed_content` for `p` in `element_map` to retain the two strings around the child. Use `read_text` for a single string.

## Keep a repeated field

Use `repeating_elements` with the Clark name of the child. It returns matching values in order. A key-value mapping would keep only the last occurrence. For a typed object, mark the field as repeated when calling `map_value_object`.
