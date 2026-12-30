# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
sabre/xml and writes the results to `fixtures/`. The Rust tests compare the package's
output with those fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins sabre/xml 4.1.3
├── fixtures/    PHP's output, generated and committed, with provenance
└── generate.sh  the regeneration command named in parity.toml
```

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The php-parity skill describes cases, diffs and differences from PHP.

## Generated comparisons

After installing the locked Composer dependencies, run `php conformance/php/corpus.php` and redirect stdout to a temporary file. Set `XML_CORPUS` to its absolute path for `cargo test -p laravel-rust-xml-core` or the Go module's `go test ./...`. Both readers require 24,000 entries. The corpus contains 12,000 read cases and 12,000 byte comparisons. It covers namespace bindings, attribute order, mixed content, CDATA, comments, processing instructions, encodings and malformed input. Application callback behavior is tested separately.
