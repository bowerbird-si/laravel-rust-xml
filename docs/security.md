# Security

The default limits are 8 MiB of input, 128 nested elements, 100,000 parser events, 1,024 attributes per tag, 256 additional prefixes in scope and 32 MiB of expanded names. The parser counts events according to its tokenizer. Configure `Limits` before parsing. Documents are validated in memory. Apply request deadlines and transport limits separately.

Only XML character references and the five predefined entities are available. DTDs are rejected. Parsing never fetches a URI. Check destinations before using links. Use trusted callbacks and configuration. Pass untrusted text as a string, since a fragment can introduce elements.

See the [security policy](../SECURITY.md) for private reports.
