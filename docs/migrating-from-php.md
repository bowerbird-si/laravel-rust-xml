# Migrating from PHP

In PHP, `$service->expect('{urn:book}title', $xml)` checks the root before returning its value. The [first example](getting-started.md) shows the equivalent in Rust.

| PHP | Rust |
| --- | --- |
| `new-Service` | `Service::new` |
| `parse` | `parse` |
| `expect` | `expect` |
| `getReader` | `get_reader` |
| `getWriter` | `get_writer` |
| `write` | `write` |
| `parseInnerTree` | `parse_inner_tree` |
| `parseGetElements` | `parse_get_elements` |
| `parseCurrentElement` | `parse_current_element` |
| `getClark` | `get_clark` |
| `parseAttributes` | `parse_attributes` |
| `mixedContent` | `mixed_content` |
| `readText` | `read_text` |
| `keyValue` | `key_value` |
| `enum` | `enumeration` |
| `repeatingElements` | `repeating_elements` |
| `functionCaller` | `function_caller` |
| `mapValueObject` | `map_value_object` |
| `writeValueObject` | `write_value_object` |
| `elementMap` | `element_map` |
| `namespaceMap` | `namespace_map` |
| `classMap` | `register` |
| `pushContext` | `push_context` |
| `popContext` | `pop_context` |
| `contextUri` | `context_uri` |
| `Uri` | `uri` |
| `XmlFragment` | `xml_fragment` |
| `Cdata` | `Value::Cdata` |
| `writeElement` | `write_element` |
| `writeAttributes` | `write_attributes` |
| `startElement` | `start_element` |
| `endElement` | `end_element` |
| `parseClarkNotation` | `parse_clark_notation` |

For a root name and attributes as well as a value, obtain a reader and call its parse method. A callback receives a reader scoped to one element. Returning from the callback finishes that element. Plain element names match only the empty namespace. Unqualified attribute names stay plain.

## Differences from PHP

- Use explicit limits and a fixed set of encodings. DTDs and arbitrary libxml flags are disabled.
- Native errors preserve stream failures and report limits instead of exposing libxml error arrays.
- Detached fragments restore inherited bindings. Nested markup keeps its original spelling instead of libxml normalization.
- Explicit field lists and typed constructors replace PHP property reflection.
- The caller supplies parameter names and order explicitly.
- URI resolution uses the native URL library, which can normalize escapes and host names differently.
- The whole document is checked before any callback runs. A namespace that is not a valid URI is accepted.
- An ampersand in a namespace stays `&`. PHP returns `&#38;`.
- A function caller skips children of other namespaces with everything in them. PHP can stop early there.
- The writer refuses characters that XML 1.0 does not allow.
