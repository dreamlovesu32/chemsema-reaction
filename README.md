# ChemSema Reaction

**English** · [中文](README.zh-CN.md) · [ChemSema](https://github.com/dreamlovesu32/chemsema) · [MIT](LICENSE)

**Experimental importer.** Turn an editable reaction scheme into a set of JSON drafts for review. The Rust parser reads molecular structures, arrows, text and tables, then uses their positions to propose reaction roles and associate conditions with products.

| Input | What the parser reads |
| --- | --- |
| CDX, CDXML, CCJS | Document objects and page layout |
| PPTX | Embedded ChemDraw objects in OLE containers |

A slide containing only a screenshot has no embedded structure to extract. Convert legacy PPT files separately and check that the objects remain editable.

## Parse an example

Install Rust and Cargo. Clone both repositories into the same parent directory because [Cargo.toml](Cargo.toml) links the ChemSema engine by relative path.

```sh
git clone https://github.com/dreamlovesu32/chemsema.git
git clone https://github.com/dreamlovesu32/chemsema-reaction.git
cd chemsema-reaction
cargo test
cargo run -- parse ../chemsema/figure1.cdxml --out reaction.json --pretty
```

With ChemSema `8e6f995e`, this example produced one page, 14 molecules, five record drafts and four page warnings. Use it to inspect the response shape. The counts do not establish the correct number of reactions in the figure.

## Review before importing

- Check `schema` for `chemsema.reaction-batch.v1`. Keep `sha256` for provenance and remove sensitive `sourcePath` values before sharing.
- Compare each page’s `molecules`, `texts`, `arrows` and `tables` with the original. Inspect both batch and page `warnings`.
- Review `records` against the drawing, especially where adjacent schemes share labels, conditions span pages or a table has multiple products. A successful parse can still contain incorrect assignments.

The [Rust API](src/lib.rs) exposes `parse_batch_path`. The [data model](src/model.rs) defines document and record fields. The consuming application handles identity resolution and database writes.

## Optional Linux plugin

For standalone use, `cargo run -- parse notebook.pptx --pretty` writes JSON to stdout. To package the plugin on Linux or WSL, first check the CLI requirement in [plugin.json](plugin.json).

```sh
cargo build --release
scripts/package-linux-plugin.sh --version 0.1.0
```

Extract the archive and run `install.sh`. Set `CHEMSEMA_HOME` or pass `--chemsema-prefix` if the installer cannot find the CLI. The plugin lives under `plugins/chemsema-reaction/` in that prefix.

For a parsing issue, include a minimal shareable file, the expected roles and the relevant warnings.
