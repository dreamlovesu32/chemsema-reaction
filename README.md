# ChemRecords Importer

Independent Rust import boundary for ChemRecords. It reads PPTX ChemDraw OLE
embeddings, CDX, or CCJS through the ChemCore engine and emits a stable
`chemrecords.reaction-import-batch.v1` envelope containing per-object
`chemrecords.reaction-import.v1` bundles.

The importer extracts molecule graphs, ChemCore-generated 2D molblocks, text,
tables, arrows, source diagnostics, and geometry-derived reaction-role drafts.
ChemRecords consumes the molblocks and asks its PostgreSQL RDKit cartridge for
canonical database identities; the Python import path does not load RDKit,
pycdxml, or ChemDraw.

```bash
cargo run -- parse input.cdx --out import.json --pretty
cargo run -- parse input.ccjs --pretty
cargo run --release -- parse notebook.pptx --out import.json
```

The WSL installation lives at
`/home/jiajun/chemrecords-importer/bin/chemrecords-import`. Override it in the
application with `CHEMRECORDS_IMPORTER_BIN` when testing another build.

During development the project links the ChemCore checkout at
`/mnt/d/Projects/chemcore`. Release builds will pin a published ChemCore crate or
Git revision.
