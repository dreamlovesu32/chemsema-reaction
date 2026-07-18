# ChemRecords Importer

Independent Rust import boundary for ChemRecords. It reads CDX or CCJS through
the ChemCore engine and emits a versioned `chemrecords.reaction-import.v1`
bundle for validation or later database persistence.

The current milestone extracts molecule resources, 2D molblocks, text, arrows,
and source diagnostics. Reaction-role matching and PostgreSQL persistence stay
behind the bundle boundary and will be added without coupling the parser to the
database schema.

```bash
cargo run -- parse input.cdx --out import.json --pretty
cargo run -- parse input.ccjs --pretty
```

During development the project links the ChemCore checkout at
`/mnt/d/Projects/chemcore`. Release builds will pin a published ChemCore crate or
Git revision.
