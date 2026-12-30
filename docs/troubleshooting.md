# Troubleshooting

## Unexpected root

Check the namespace URI in `get_clark`. A default namespace applies to child elements even without a prefix. Pass the full Clark name to `expect`.

## Rejected document

Handle `Error::Limit` separately from syntax errors. Check the input size and nesting before raising a limit. Use UTF-8, BOM-marked UTF-16, ISO-8859-1 or Windows-1252. Convert other encodings before parsing.

## Different output prefix

Add the URI and its preferred prefix to `namespace_map` before opening the root. Unmapped namespaces get generated prefixes. An empty prefix selects the default namespace.
