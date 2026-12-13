# Vendored Unicode identifier data

Nova D02 fixes identifier classification to Unicode **18.0.0** using
`unicode-ident` **1.0.26**. This dependency is excluded from the Nova workspace
tests and is included unchanged so frontend builds require no registry access.

- Official source: https://github.com/dtolnay/unicode-ident
- Official archive: https://static.crates.io/crates/unicode-ident/unicode-ident-1.0.26.crate
- Archive SHA-256: `d245f478577f809a851594d02313b640fb437e0bb33866753cff937863096954`
- License: `(MIT OR Apache-2.0) AND Unicode-3.0`; the upstream license files are retained.

Changing the Unicode data version is a language compatibility decision. Do not
silently update this directory or normalize identifier source spelling.

## Extended grapheme clusters

The runtime table in `crates/nova-cli/runtime/grapheme_data.rs` includes the Unicode
license. Regenerate it with `node tools/tests/generate-graphemes.mjs` from the repository
root after placing these [Unicode 18.0.0 UCD](https://www.unicode.org/Public/18.0.0/ucd/)
files in `target/` by basename. The generator checks their SHA-256 hashes.

- `auxiliary/GraphemeBreakProperty.txt`
- `emoji/emoji-data.txt`
- `DerivedCoreProperties.txt`

Save [the Unicode license](https://www.unicode.org/license.txt) as `target/unicode-license.txt`
before generation. The conformance fixture `crates/nova-cli/tests/GraphemeBreakTest.txt`
is unchanged from `auxiliary/GraphemeBreakTest.txt` in that UCD release
(SHA-256 `b0cf047ee94485bbdc846de2b902f5f8a815f6b674f9d04223cddadd91c9df31`).
No downloads are needed to build or test.

## Language server JSON

The language server uses `serde_json` 1.0.145. Cargo.lock records the registry checksums, and
`.cargo/config.toml` directs Cargo to the archived crates in `vendor/crates-io`.
Cargo checks the per-file checksums of the vendored sources. Each crate retains its
upstream license. The archived dependencies allow `cargo build --offline --locked`.
